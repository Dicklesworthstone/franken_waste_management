"""Private CalRecycle SWIS observations. Separate from the public federal stage and catalog."""
import argparse
from datetime import datetime
from fractions import Fraction
import hashlib
import io
import os
from pathlib import Path
import re
import sys
import tomllib

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "decision_checks")]
import admission
import california
import california_owners
import payload
import refresh
import warcread

SCOPE = "swis-isolated"
SOURCE = "ca.swis"
NAME = SOURCE + "-fetch"
MEASURES = ("rem_cap", "rem_cap_date", "max_permit_cap", "cap_uom", "act_status")


def urls():
    raw = payload.verified(HERE / "inventory.toml", refresh.INVENTORY, 64 << 10)
    item, = (f for f in tomllib.loads(raw.decode())["family"] if f["id"] == SOURCE)
    if item["tier"] != "T3" or item["kind"] != "urls":
        refresh.drift("SWIS inventory classification changed")
    return item["urls"]


def capture(root):
    endpoints = urls()
    root.mkdir(mode=0o700)
    refresh.fetch(root, NAME, endpoints)
    receipt = refresh.finish(root, SCOPE, [NAME])
    checked(root, receipt["capture_sha256"])
    return receipt


def baseline():
    # This explicit source is outside payload.archive's public allowlist.
    path, item = payload.inventory()[NAME]
    if item["tier"] != "T3" or item["id"] != SOURCE:
        refresh.drift("wrong SWIS baseline")
    return payload.retained_pair(path, os.environ.get("FWASTE_SWIS_SOURCE"))


def dispositions(records):
    result = {}
    for record in records:
        key = record["swis"], record["activity"]
        if not all(key) or key in result:
            refresh.drift("missing or repeated SWIS disposal activity key")
        result[key] = {field: record[field] for field in MEASURES}
    if not result:
        refresh.incomplete("no SWIS disposal activities")
    return result


def native_activity(row, snapshot):
    """Project one pinned SWIS disposal row without floating point or unit assumptions."""
    item = {k: v.strip() for k, v in row.items()}
    record = dict(swis_number=item["SWIS Number"], site_name=item["Site Name"], activity=item["Activity"],
                  status=item["Activity Operational Status"], county=item["County"], header_shift_repaired=True,
                  valid_from=snapshot["valid_from"], known_from=snapshot["known_from"], source_snapshot=snapshot["id"])
    for key, name in (("frs_id", "EPA Federal RegistryID"), ("closure_basis", "Cease Operation Type")):
        if item[name]:
            record[key] = item[name]
    if item["Latitude"] and item["Longitude"]:
        record["location"] = {k: round(Fraction(item[v]) * 1_000_000)
                              for k, v in (("lat_e6", "Latitude"), ("lon_e6", "Longitude"))}
    if item["Remaining Capacity Date"]:
        record["measured_on"] = california.measurement_date(item["Remaining Capacity Date"])[0]
    if item["Cease Operation"]:
        year = datetime.strptime(item["Cease Operation"], "%m/%d/%Y").year
        if year > 2200:
            record["closure_missing"] = (f"refused: FWASTE-REF-905: closure year {year} exceeds 2200 "
                                         "(extrapolation sentinel, never a calendar closure date)")
        elif year < 1900:
            record["closure_missing"] = f"usage: closure year {year} precedes 1900"
        else:
            record["closure_year"] = year

    unit, remaining = item["Capacity UoM"], item["Remaining Capacity"]
    if unit == "Cubic Yards":
        for key, name in (("remaining_capacity_cy", "Remaining Capacity"),
                          ("permitted_capacity_cy", "Max Permit Capacity")):
            value = item[name]
            if value:
                if not re.fullmatch(r"(0|[1-9][0-9]*)(\.[0-9]{1,18})?", value):
                    refresh.drift("noncanonical SWIS cubic-yard amount")
                record[key] = value
    if not remaining:
        record["capacity_missing"] = "the state gives no remaining capacity"
    elif not unit:
        record["capacity_missing"] = f"the state gives {remaining} without a unit"
    elif unit != "Cubic Yards":
        record["capacity_missing"] = f'the state gives {remaining} in "{unit}"'
    return record


def compare_native(records, snapshot, result):
    """Compare all fields in source order. Let only aggregate counts leave this function."""
    try:
        expected = [native_activity(row, snapshot) for _, row in records]
    except payload.Refusal:
        raise
    except (ArithmeticError, KeyError, ValueError):
        refresh.drift("unrecognized SWIS disposal field")
    keys = {(r["swis_number"], r["activity"]) for r in expected}
    if not keys or len(keys) != len(expected) or any(not all(k) for k in keys):
        refresh.drift("missing or repeated SWIS disposal activity key")
    volumes = sum("remaining_capacity_cy" in r for r in expected)
    report = dict(adapter="ca.calrecycle_swis_rdrs", swis_count=len(expected),
                  with_capacity=volumes, swis_records=expected, rdrs_years=None)
    admission.require(admission.canonical(result) == admission.canonical(report),
                      "installed SWIS adapter disagrees with the isolated activity export")
    return dict(activities=len(expected), with_capacity_cy=volumes,
                with_measurement_date=sum("measured_on" in r for r in expected),
                excluded_closure_years=sum("closure_missing" in r for r in expected))


def differences(before, after):
    both = before.keys() & after.keys()
    changed = [k for k in both if before[k] != after[k]]
    return dict(added=len(after.keys() - before.keys()), removed=len(before.keys() - after.keys()),
                common=len(both), changed=len(changed),
                changed_fields={f: sum(before[k][f] != after[k][f] for k in changed) for f in MEASURES})


def exact_support(records, pairs):
    """Count distinct eligible SWIS sites internally. Return only federal IDs and support classes."""
    sites, registry = {}, {}
    for row in records:
        if row["act_status"] not in ("Active", "Inactive", "Closing"):
            continue
        site, frs = row["swis"], row["frs_id"]
        if not site or sites.setdefault(site, frs) != frs:
            refresh.drift("inconsistent registry IDs for one SWIS site")
        if frs:
            registry.setdefault(frs, set()).add(site)

    def support(key):
        if not key:
            return "missing_id"
        count = len(registry.get(key, ()))
        return ("no_exact_match", "one_site", "multiple_sites")[min(count, 2)]

    return {key: dict(prior_id=support(before), later_id=support(after))
            for key, (before, after) in pairs.items()}


def exports(rows, headers):
    counts, shapes = {}, {}
    landing = urls()[0]
    activities = None
    for row in rows:
        if row["url"] == landing:
            refresh.check_download(row)
            continue
        kind = row["url"].split("/")[-1].split("?")[0]
        try:
            lines = row["body"].decode("utf-16-le").splitlines()
            if len(lines) < 2:
                refresh.incomplete(f"empty {kind}")
            shapes[kind] = hashlib.sha256(lines[0].encode()).hexdigest()
            if headers is not None and shapes[kind] != headers[kind]:
                refresh.drift(f"{kind} header changed")
            counts[kind] = len(lines) - 1
            if row["url"] == california.URL:
                activities, _ = california.parse_activity(row["body"])
            elif kind in ("SiteOperatorsExports", "SiteOwnersExports"):
                role = "owner" if kind == "SiteOwnersExports" else "operator"
                california_owners.read_roles(row["body"], role, set())
            else:
                width = len(lines[0].split(",")) - 2
                if any(not line.startswith('"') or not line.endswith('",') or line.count('","') != width
                       for line in lines[1:]):
                    refresh.drift(f"{kind} invalid row layout")
        except payload.Refusal:
            raise
        except (KeyError, ValueError, ArithmeticError):
            refresh.drift(f"unrecognized SWIS {kind} export")
    if not activities:
        refresh.incomplete("missing SWIS activity export")
    return shapes, counts, activities


def responses(paths, *, baseline):
    """Decode one complete SWIS inventory. A short transfer needs a new capture."""
    warc, digest, cdx, cdx_pin = paths
    raw = payload.verified(warc, digest, 16 << 20)
    index = payload.entries(payload.verified(cdx, cdx_pin, 128 << 10), NAME)
    if [r.url for r in index.values()] != urls():
        refresh.incomplete("unexpected SWIS response inventory")
    try:
        rows = list(payload.record_members(io.BytesIO(raw), index, index, digest, NAME))
    except warcread.TruncatedResponse as exc:
        if baseline:
            raise
        refresh.incomplete(f"{NAME} response: {exc}")
    if any(r["status"] != 200 or not r["body"] for r in rows):
        refresh.incomplete("empty or failed SWIS response")
    return rows


def inspect(paths, previous, received, pin, headers, pairs):
    rows = responses(paths, baseline=pin is None)
    times = [r["date"] for r in rows]
    if (times != sorted(times) or times[0] <= previous or (received and times[-1] > received)
            or (pin is None and times[0][:10] != times[-1][:10])):
        raise payload.Refusal(208, 3, "overlapping SWIS observations", "Supply disjoint captures in order.")
    cut = received or times[-1]
    snapshots = [admission.snapshot(NAME, SOURCE, row, cut, refresh_pin=pin) for row in rows]
    shapes, counts, records = exports(rows, headers)
    activities = dispositions(records)
    summary = dict(tier="T3", known_from=cut, responses=len(rows), records=counts,
                   disposal_activities=len(activities), attribution="CalRecycle SWIS public facility registry",
                   export_authorized=False)
    if pairs is not None:
        summary["exact_support"] = exact_support(records, pairs)
    return summary, snapshots, shapes, activities


def checked(root, pin):
    """Check one isolated download. Comparing schemas with the original still requires series()."""
    received, paths = refresh.pinned_files(root, SCOPE, pin, [NAME])
    summary, _, _, _ = inspect(paths[NAME], admission.LAST_CAPTURE, received, pin, None, None)
    return dict(summary, scope=SCOPE, capture_sha256=pin)


def series(observations, *, pairs=None):
    if not observations:
        refresh.incomplete("missing SWIS observation")
    base = baseline()
    report, rows, headers, prior = inspect(base, "", None, None, None, pairs)
    report["report_sha256"] = payload.REPORT
    releases = [({NAME: base}, {NAME: rows}, report)]
    for root, pin in observations:
        received, paths = refresh.pinned_files(root, SCOPE, pin, [NAME])
        summary, batch, _, current = inspect(paths[NAME], report["known_from"], received, pin, headers, pairs)
        summary.update(capture_sha256=pin, body_changes={NAME: refresh.compare(rows, batch)},
                       disposal_changes=differences(prior, current))
        releases.append((paths, {NAME: batch}, summary))
        report, rows, prior = summary, batch, current
    return releases


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scope", choices=[SCOPE])
    parser.add_argument("directory", type=Path, help="new private directory")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--fetch", action="store_true")
    mode.add_argument("--check-pin", help="verify a retained SWIS observation offline against its SHA-256")
    args = parser.parse_args()
    sys.exit(payload.run(lambda: capture(args.directory) if args.fetch else checked(args.directory, args.check_pin)))
