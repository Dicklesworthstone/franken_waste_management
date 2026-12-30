"""Read the public RY2023 Subpart HH submission from BD-000 for twin-cumulative."""
import argparse
from collections import Counter, defaultdict
import hashlib
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from payload import Refusal, run, selected, verified

ROOT = Path(__file__).resolve().parents[2]
WARC = ROOT / "data/week1/week1-20261201/warc/epa.ghgrp_hh_tt-rows.warc.gz"
# BD-000 WARC.sha256 and report.json, T1 only. A different capture needs a different inventory.
DIGEST = "2db3b0bb1020899b66d26aa50caeb31397c1cbb69f07cba3b225170289c7ae89"
INFO, HIST, ANNUAL, DIM = ("hh_landfill_info", "hh_hist_yr_waste_qty",
                           "hh_ann_waste_disposal_qty", "pub_dim_facility")
TOTALS = {INFO: 16444, HIST: 689312, ANNUAL: 116619, DIM: 136005}
VINTAGE = {INFO: 1125, HIST: 32877, ANNUAL: 13146}
FIELDS = {
    HIST: ("historic", "hist_waste_disposal_year", "histyr_ann_wste_disposal_qty",
           "histyr_ann_wste_qty_mthd_used"),
    ANNUAL: ("annual", "waste_disp_reporting_year", "total_waste_disposal_qty_ry",
             "method_used_to_find_qty"),
}


def page_inventory():
    return {f"https://data.epa.gov/efservice/{table}/ROWS/{start}:{start + 9999}/JSON":
            (table, min(10000, count - start))
            for table, count in TOTALS.items() for start in range(0, count, 10000)}


def page_rows(url, body):
    """Decode one cited page without renumbering rows or rounding decimal tokens."""
    table, count = page_inventory()[url]
    try:
        rows = json.loads(body, parse_int=str, parse_float=str)
    except ValueError as exc:
        raise ValueError(f"invalid Envirofacts JSON at {url}") from exc
    if not isinstance(rows, list) or len(rows) != count:
        raise ValueError(f"expected {count} rows at {url}")
    return table, rows


def pages(responses):
    expected = page_inventory()
    seen = set()
    for response in responses:
        url = response["url"]
        if url not in expected:
            continue
        if url in seen or response["status"] != 200 or not response["body"]:
            raise ValueError(f"repeated or failed Envirofacts page {url}")
        seen.add(url)
        table, rows = page_rows(url, response["body"])
        yield table, rows, dict(url=url, sha256=response["sha256"], captured_at=response["date"])
    if seen != expected.keys():
        raise ValueError(f"missing Envirofacts page {min(expected.keys() - seen)}")


def decimal(text):
    # EPA sometimes writes a fraction without a leading zero. Preserve the
    # source scale and every digit when converting to fwaste_wire::Decimal.
    # One landfill capacity has trailing line and tab padding in the capture.
    text = text.strip(" \r\n\t") if isinstance(text, str) else ""
    if not re.fullmatch(r"(?:0|[1-9][0-9]*)(?:\.[0-9]{1,18})?|\.[0-9]{1,18}", text):
        raise ValueError("invalid nonnegative metric tons")
    if len(text) > 40 or int(text.replace(".", "")) >= 2**127:
        raise ValueError("metric tons exceed the wire precision")
    return "0" + text if text.startswith(".") else text


def disposal(table, row):
    tag, year, tons, method = FIELDS[table]
    if row[year] is None and row[tons] is None:
        return None  # the source's empty-table marker, never a zero-ton year
    if (not re.fullmatch(r"[0-9]{4}", row[year] or "") or not 1900 <= int(row[year]) <= 2023
            or not isinstance(row[method], str) or not row[method].strip()):
        raise ValueError("invalid disposal year or method")
    return dict(facility_id=row["facility_id"], year=int(row[year]), tons=decimal(row[tons]),
                method=row[method], table=tag, reporting_vintage=2023, t3_isolated=False)


def quantity_sources(pages, records):
    """Cite the original page and JSON array position, before vintage filtering or method sorting."""
    numbers = {page["url"]: i for i, page in enumerate(pages, 1)}
    years = defaultdict(list)
    blanks = []
    capacity = None
    for url, ordinal, table, total in records:
        ref = dict(page=numbers[url], row=ordinal)
        if table == INFO:
            capacity = ref
        elif total is None:
            blanks.append(dict(ref, table=FIELDS[table][0]))
        else:
            years[total["year"]].append(dict(ref, table=total["table"], method=total["method"],
                                             reported_t=total["tons"]))
    if capacity is None:
        raise ValueError("missing capacity citation")
    for rows in [blanks, *years.values()]:
        rows.sort(key=lambda r: (r["page"], r["row"]))
    return dict(capacity_source=capacity, empty_tables=blanks, years=dict(years))


def compile_sites(source_pages, *, include_parents=False, history=False):
    """Preserve one total per *source row*. The union consumer decides how duplicates count."""
    info, locations = {}, {}
    totals = defaultdict(lambda: {"historic": [], "annual": []})
    blank = defaultdict(list)
    origins = defaultdict(dict)
    sources = defaultdict(list)
    counts = Counter()
    for table, rows, page in source_pages:
        for ordinal, row in enumerate(rows, 1):
            if row["year" if table == DIM else "reporting_year"] != "2023":
                continue
            key = row["facility_id"]
            if not isinstance(key, str) or not re.fullmatch("[0-9]+", key):
                raise ValueError("missing facility ID in 2023 submission")
            origins[key][page["url"]] = page
            if table == DIM:
                if key in locations:
                    raise ValueError(f"repeated facility dimension {key}")
                locations[key] = {k: row[k] for k in ("state", "county", "latitude", "longitude",
                                                       "frs_id", "facility_name")}
                if include_parents:
                    locations[key].update(parent_company=row["parent_company"],
                                          parent_source=dict(page, row=ordinal))
                continue
            counts[table] += 1
            total = None
            if table == INFO:
                if key in info or row["is_landfill_open"] not in ("Y", "N"):
                    raise ValueError(f"ambiguous landfill identity {key}")
                info[key] = dict(capacity_t=decimal(row["landfill_capacity"]), is_open=row["is_landfill_open"])
            else:
                total = disposal(table, row)
                if total is None:
                    blank[key].append(FIELDS[table][0])
                else:
                    totals[key][total["table"]].append(total)
            if history:
                sources[key].append((page["url"], ordinal, table, total))
    if (counts != VINTAGE or not info.keys() <= locations.keys()
            or (totals.keys() | blank.keys()) != info.keys()):
        raise ValueError("incomplete 2023 inventory or unmatched disposal rows")
    sites = {}
    for key in sorted(info):
        tables = totals[key]
        for tag, rows in tables.items():
            if bool(rows) == (tag in blank[key]):
                raise ValueError(f"ambiguous {tag} support at {key}")
            rows.sort(key=lambda item: (item["year"], item["method"], item["tons"]))
        sites[key] = dict(info[key], **locations[key], **tables, empty_tables=sorted(blank[key]),
                          pages=[origins[key][url] for url in sorted(origins[key])])
        if history:
            # Keep citations out of the two FacilityYearTotal arrays consumed by fwaste-mirror.
            sites[key]["quantity_sources"] = quantity_sources(sites[key]["pages"], sources[key])
    return sites


def read_release(path=WARC, *, include_parents=False, stage=None, history=False):
    """Include the last page needed to establish coverage, even if it contributes no 2023 rows."""
    dates = []

    def source():
        rows = selected("epa.ghgrp_hh_tt-rows", page_inventory(), path=path, standalone_limit=24 << 20,
                        stage=stage)
        for table, records, page in pages(rows):
            dates.append(page["captured_at"])
            yield table, records, page

    sites = compile_sites(source(), include_parents=include_parents, history=history)
    return sites, max(dates)


def read_sites(path=WARC, *, include_parents=False):
    return read_release(path, include_parents=include_parents)[0]


def extract(sites, key, out=None):
    if key not in sites:
        raise Refusal(253, 5, f"no RY2023 HH record for {key}", "Check the facility ID and reporting vintage.")
    site = sites[key]
    if not site["annual"]:
        raise Refusal(260, 3, f"no annual totals for {key} in RY2023",
                      "Supply annual evidence or separately establish closure before the annual era.")
    result = dict(site, facility_id=key, reporting_vintage=2023, warc_sha256=DIGEST,
                  unit="metric_tons", tier="T1", source_only=True)
    if out is not None:
        out.mkdir(mode=0o700)
        argv = ["fwaste-mirror", "twin-cumulative", "--site", f"site:ghgrp-{key}", "--require-through", "2023"]
        pair = hashlib.sha256()
        for tag, flag in (("historic", "--hist"), ("annual", "--annual")):
            path = out / (tag + ".json")
            raw = json.dumps(result[tag], sort_keys=True).encode("utf-8")
            with path.open("xb") as output:
                output.write(raw)
            if tag == "annual":
                pair.update(b"\0")
            pair.update(raw)
            argv.extend([flag, str(path)])
        result["rows_sha256"] = pair.hexdigest()
        result["mirror_argv"] = argv + ["--rows-sha256", result["rows_sha256"]]
    return result


def source_args(parser):
    """Both native twin adapters can recover the frozen HH and LMOP release."""
    parser.add_argument("--from-mirror", type=Path, help="use an admitted BD-001 store instead of local archives")
    parser.add_argument("--pages", type=Path, help="new private directory or complete recovered release")
    parser.add_argument("--mirror-binary", help="fwaste-mirror executable for the restored release")
    parser.add_argument("--as-known-at", help="UTC observation cut for all native reads")
    args = parser.parse_args()
    if args.from_mirror is None:
        if any(v is not None for v in (args.pages, args.as_known_at, args.mirror_binary)):
            parser.error("--pages, --mirror-binary and --as-known-at require --from-mirror")
    elif args.warc or getattr(args, "lmop_warc", None):
        parser.error("--from-mirror cannot be combined with archive paths")
    elif args.pages is None or not args.as_known_at:
        parser.error("use --from-mirror STORE --pages DIR --as-known-at UTC together")
    return args


def from_mirror(args, build):
    # Keep the WARC adapters usable without the decision tools. The native
    # path shares the inventory check, read permissions and page verification
    # with site_index. Only the original twin row schemas reach the compiler.
    sys.path.insert(0, str(ROOT / "tools/decision_checks"))
    from federal_mirror import check_destination, read_mirror
    if args.out is not None:
        check_destination(args.from_mirror, args.pages, args.out, reuse=True)
    binary = args.mirror_binary or "fwaste-mirror"
    receipt, records = read_mirror(args.from_mirror, binary, args.as_known_at, args.pages,
                                   reuse=True, history=False, catalogue=False)
    report = build(*records, known_from=receipt["known_from"])
    report.update(mirror=receipt, export_authorized=False)
    if "mirror_argv" in report:
        report["mirror_argv"][0] = binary
    return report


def query(args):
    if args.from_mirror is None:
        return extract(read_sites(args.warc or WARC), args.facility_id, args.out)
    return from_mirror(args, lambda sites, *_, known_from: extract(sites, args.facility_id, args.out))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--facility-id", required=True)
    parser.add_argument("--warc", type=Path, help="local copy of the pinned EPA rows WARC")
    parser.add_argument("--out", type=Path, help="new directory for the two fwaste-mirror input arrays")
    args = source_args(parser)
    if not re.fullmatch("[0-9]+", args.facility_id):
        parser.error("expected an ASCII numeric facility ID")
    sys.exit(run(lambda: query(args)))
