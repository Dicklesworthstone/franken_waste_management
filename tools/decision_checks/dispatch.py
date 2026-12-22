"""Project nearby HH points, preserved weather choices and cell geometry into a private dispatch study."""
import argparse
from collections import Counter
from itertools import combinations
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import storm
import storm_case as cell
from storm import assets, canonical, payload, require, rt, src

FORMAT = "fwaste-shared-haulage-v1"
YEARS = ("2024", "2025")
MIN_M = 3000
RADIUS_M = 60000
CLAIMS = dict(storm.CLAIMS, common_operator=False, known_road_routes=False, receiver_authorized=False)
FOOTPRINT = {k: cell.DEFAULT[k] for k in ("half", "east", "north")}


def eligible_pair(a, b, distance):
    return distance >= MIN_M and not set(a["links"]).intersection(b["links"])


def grouping(rows):
    """Keep the lexicographically first feasible neighbour pair by distance, then ID, for each anchor."""
    candidates = {k: [] for k, v in rows.items() if v["status"] == "complete"}
    for a, b in combinations(sorted(candidates), 2):
        first, second = rows[a], rows[b]
        distance = assets.meters(first["point"], second["point"])
        if distance <= RADIUS_M and eligible_pair(first, second, distance):
            candidates[a].append((distance, b))
            candidates[b].append((distance, a))
    groups = {}
    for key, options in candidates.items():
        rows[key]["neighbours"] = len(options)
        for (da, a), (db, b) in combinations(sorted(options), 2):
            separation = assets.meters(rows[a]["point"], rows[b]["point"])
            if eligible_pair(rows[a], rows[b], separation):
                groups[key] = dict(members=[key, a, b], radial_m=[0, da, db], separation_m=separation)
                break
        else:
            rows[key]["status"] = "no_pair"
    return groups


def common_gauge(row):
    """Minimize the larger distance, then total distance and station ID across both years."""
    a, b = (dict(row["rain"][y]) for y in YEARS)
    return min(a.keys() & b.keys(), key=lambda k: (max(a[k], b[k]), a[k]+b[k], k), default=None)


def coverage(rows, groups):
    counts = Counter(r["status"] for r in rows.values())
    members = {k for g in groups.values() for k in g["members"]}
    unique = {tuple(sorted(g["members"])) for g in groups.values()}
    def all_sites(test):
        return sum(all(test(rows[k]) for k in g["members"]) for g in groups.values())
    return dict(anchors=len(rows), groups=len(groups), members=len(members), distinct_sets=len(unique),
                missing_terrain=counts["missing_terrain"], missing_rain=counts["missing_rain"],
                no_pair=counts["no_pair"], common=all_sites(lambda r: bool(r["common"])),
                years={y: dict(temperature=all_sites(lambda r: y in r["temp"]),
                               alternate=all_sites(lambda r: len(r["rain"][y]) > 1),
                               shared=sum(len({rows[k]["rain"][y][0][0] for k in g["members"]}) < 3
                                          for g in groups.values())) for y in YEARS})


def project(water, base, storm_pin):
    """Read the already checked parent studies. The weather and response are copied without fitting."""
    require(water["format"] == storm.FORMAT and base["format"] == storm.relief.FORMAT
            and all(water[k] is v for k, v in storm.CLAIMS.items())
            and base["decision_grade"] is base["export_authorized"] is False,
            "wrong parent scope")
    rows, stations = {}, set()
    for k, row in water["records"].items():
        if row["source"] != "hh":
            continue
        original = base["records"][k]
        require(k.startswith("hh:") and all(row[x] == original[x] for x in ("source", "point", "grid")),
                "different HH point or relief grid")
        item = {x: row[x] for x in ("city", "name", "state", "point", "links", "grid", "rain", "temp")}
        rows[k] = item
        if not row["full"]:
            item["status"] = "missing_terrain"
        elif not all(row["rain"].get(y) for y in YEARS):
            item["status"] = "missing_rain"
        else:
            item.update(status="complete", common=common_gauge(row), cell=cell.terrain(water, base, k, FOOTPRINT))
            for y in YEARS:
                for name, _ in row["rain"][y]:
                    cell.forcing(water, k, y, name, y in row["temp"])
                    stations.add(name)
                if y in row["temp"]:
                    stations.add(row["temp"][y][0])
    groups = grouping(rows)
    require(groups, "no complete nearby HH groups")
    return dict(format=FORMAT, known_from=water["known_from"], storm_pin=storm_pin,
                relief_pin=water["pins"]["relief"], records=rows, groups=groups, radius_m=RADIUS_M,
                minimum_m=MIN_M, footprint=FOOTPRINT, response=water["response"], years=list(YEARS),
                stations={k: water["stations"][k] for k in sorted(stations)}, summary=coverage(rows, groups), **CLAIMS)


def load(path, pin, cut):
    raw = payload.verified(path, pin, assets.LIMIT)
    data = src.debris.decode_json(raw, "shared haulage")
    require(isinstance(data, dict) and canonical(data) == raw and data["format"] == FORMAT
            and data["years"] == list(YEARS) and data["footprint"] == FOOTPRINT
            and data["radius_m"] == RADIUS_M and data["minimum_m"] == MIN_M
            and data["response"]["solver"] == storm.landfill.SIM
            and all(re.fullmatch("[0-9a-f]{64}", data[k]) for k in ("storm_pin", "relief_pin"))
            and all(data[k] is v for k, v in CLAIMS.items()), "wrong dispatch scope or input")
    storm.facilities.available(data["known_from"], cut)
    require(data["groups"] and data["summary"] == coverage(data["records"], data["groups"])
            and sum(data["summary"][k] for k in ("groups", "no_pair", "missing_terrain", "missing_rain"))
            == len(data["records"]), "inconsistent dispatch coverage")
    return data


def inputs(args):
    water = storm.load(args.storm, args.storm_pin, args.as_of)
    raw = payload.verified(args.relief, water["pins"]["relief"], assets.LIMIT)
    base = src.debris.decode_json(raw, "US relief")
    require(canonical(base) == raw and base["known_from"] <= water["known_from"], "different terrain parent")
    return project(water, base, args.storm_pin)


def controls(text, year):
    """Retain strict capture parsing without giving a user editing controls a capture-repair instruction."""
    import dispatch_fleet
    try:
        changes = src.debris.decode_json(text.encode(), "dispatch settings")
    except ValueError as exc:
        raise payload.Refusal(531, 8, "ambiguous or malformed dispatch settings",
                              "Pass --settings one JSON object with unique fields and finite values.") from exc
    try:
        p = dispatch_fleet.settings(changes)
    except payload.Refusal as exc:
        if exc.code != 531:
            raise
        raise payload.Refusal(531, 8, str(exc),
                              "Check --settings against the controls in Shared haulage or retry with {}.") from exc
    length = cell.weather.DAYS[int(year)]
    if p["start"] >= length or p["start"]+p["days"] > length:
        raise payload.Refusal(531, 8, "outage crosses the year boundary",
                              f"Use start -1 or a zero-based start and duration that fit in {year}.")
    return changes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    for name in ("build", "audit", "inspect", "run"):
        cmd = sub.add_parser(name)
        cmd.add_argument("--as-of", required=True)
        if name in ("build", "audit"):
            cmd.add_argument("--storm", type=Path, required=True)
            cmd.add_argument("--storm-pin", required=True)
            cmd.add_argument("--relief", type=Path, required=True)
        if name == "build":
            cmd.add_argument("--out", type=Path, required=True)
        else:
            cmd.add_argument("--study", type=Path, required=True)
            cmd.add_argument("--pin", required=True)
        if name == "inspect":
            cmd.add_argument("--id")
        if name == "run":
            cmd.add_argument("--id", required=True)
            cmd.add_argument("--year", choices=YEARS, default="2025")
            cmd.add_argument("--settings", default="{}", help="JSON object of bounded assumptions")
            cmd.add_argument("--trace", action="store_true", help="Include every load, daily ledger and delay")
            cmd.add_argument("--compare", action="store_true", help="Hold the weather and outage dates fixed")
            cmd.add_argument("--require-feasible", action="store_true")
            cmd.add_argument("--expect-model", help="Refuse changed scheduling or hydraulic software")
    args = parser.parse_args()
    if args.action == "build":
        data = inputs(args)
        raw = canonical(data)
        require(len(raw) <= assets.LIMIT, "oversized dispatch projection")
        args.pin = rt.digest(raw)
        assets.private(args.out, raw)
    else:
        data = load(args.study, args.pin, args.as_of)
    result = dict(pin=args.pin, known_from=data["known_from"], storm_pin=data["storm_pin"],
                  relief_pin=data["relief_pin"], summary=data["summary"], **CLAIMS)
    if args.action == "audit":
        require(canonical(data) == canonical(inputs(args)), "dispatch observations differ from parents")
        result["parents_replayed"] = True
    if args.action == "inspect" and args.id:
        if args.id not in data["records"]:
            raise payload.Refusal(253, 5, "unknown HH point", "Select a listed HH anchor.")
        result.update(anchor=args.id, record=data["records"][args.id], group=data["groups"].get(args.id))
    if args.action == "run":
        import dispatch_fleet
        model = dispatch_fleet.model_pin()
        if args.expect_model is not None and args.expect_model != model:
            raise payload.Refusal(530, 8, "different dispatch model", "Reopen the study for the saved model.")
        changes = controls(args.settings, args.year)
        run = dispatch_fleet.run(data, args.id, args.year, changes, trace=args.trace, compare=args.compare)
        if args.trace:
            import dispatch_book
            result["book"] = dispatch_book.check(run)
        if args.require_feasible and run["operation"]["deficit"] > 1e-9:
            raise payload.Refusal(818, 6, "shared scenario exceeds storage",
                                  "Replay with --compare and review service, storage and outage limits.")
        result.update(model=model, **run)
    return result


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
