"""Read the public RY2023 Subpart HH submission from BD-000 for twin-cumulative."""
import argparse
from collections import Counter, defaultdict
import gzip
import hashlib
import io
import json
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import warcread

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


class Refusal(ValueError):
    def __init__(self, code, status, why, remedy):
        super().__init__(why)
        self.code, self.status, self.remedy = code, status, remedy


def verified(path, digest, limit):
    """Read once so the parser consumes the exact bytes whose digest matched."""
    with path.open("rb") as source:
        raw = source.read(limit + 1)
    if len(raw) > limit or hashlib.sha256(raw).hexdigest() != digest:
        raise Refusal(530, 8, f"unrecognized capture bytes for {path.name}",
                      "Restore the pinned artifact and check its SHA-256 before retrying.")
    return raw


def pages(responses):
    expected = {f"https://data.epa.gov/efservice/{table}/ROWS/{start}:{start + 9999}/JSON":
                (table, min(10000, count - start))
                for table, count in TOTALS.items() for start in range(0, count, 10000)}
    seen = set()
    for response in responses:
        url = response["url"]
        if url not in expected:
            continue
        if url in seen or response["status"] != 200 or not response["body"]:
            raise ValueError(f"repeated or failed Envirofacts page {url}")
        seen.add(url)
        table, count = expected[url]
        try:
            rows = json.loads(response["body"], parse_int=str, parse_float=str)
        except ValueError as exc:
            raise ValueError(f"invalid Envirofacts JSON at {url}") from exc
        if not isinstance(rows, list) or len(rows) != count:
            raise ValueError(f"expected {count} rows at {url}")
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


def compile_sites(source_pages, *, include_parents=False):
    """Preserve one total per *source row*. The union consumer decides how duplicates count."""
    info, locations = {}, {}
    totals = defaultdict(lambda: {"historic": [], "annual": []})
    blank = defaultdict(list)
    origins = defaultdict(dict)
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
    return sites


def read_sites(path=WARC, *, include_parents=False):
    raw = verified(path, DIGEST, 24 << 20)
    with gzip.GzipFile(fileobj=io.BytesIO(raw), mode="rb") as stream:
        return compile_sites(pages(warcread.responses(stream)), include_parents=include_parents)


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
        argv = ["fwaste-mirror", "twin-cumulative", "--site", f"site:ghgrp-{key}"]
        for tag, flag in (("historic", "--hist"), ("annual", "--annual")):
            path = out / (tag + ".json")
            with path.open("x", encoding="utf-8") as output:
                json.dump(result[tag], output, sort_keys=True)
            argv.extend([flag, str(path)])
        result["mirror_argv"] = argv
    return result


def run(action):
    try:
        result = action()
    except Refusal as exc:
        error = exc
    except FileNotFoundError:
        error = Refusal(253, 5, "missing frozen input or output parent",
                        "Restore the local source files and check the output parent directory.")
    except FileExistsError:
        print("Choose a new output directory. Existing files are never replaced.", file=sys.stderr)
        return 2
    except (ValueError, KeyError, OSError) as exc:
        error = Refusal(531, 8, str(exc), "Check the first differing record and replay from the pinned inputs.")
    else:
        print(json.dumps(result, sort_keys=True, allow_nan=False))
        return 0
    print(json.dumps(dict(refusals=[dict(code=f"FWASTE-REF-{error.code}", why=str(error))],
                          next_actions=[dict(kind="human", argv=[], why=error.remedy)])))
    return error.status


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--facility-id", required=True)
    parser.add_argument("--warc", type=Path, default=WARC, help="local copy of the pinned EPA rows WARC")
    parser.add_argument("--out", type=Path, help="new directory for the two fwaste-mirror input arrays")
    args = parser.parse_args()
    if not re.fullmatch("[0-9]+", args.facility_id):
        parser.error("expected an ASCII numeric facility ID")
    sys.exit(run(lambda: extract(read_sites(args.warc), args.facility_id, args.out)))
