"""Build, verify and run the private within-day rainfall study against the shared-haulage projection."""
import argparse
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch
from dispatch import YEARS, assets, canonical, payload, require, rt, src
import hpd

FORMAT = "fwaste-rainfall-timing-v1"
CLAIMS = dict(dispatch.CLAIMS, onsite_weather=False, measured_leachate=False)


def selected(links):
    return {(choices["eligible"][0][0], year) for r in links.values() for year, choices in r.items()
            if choices["eligible"]}


def project(parent, parent_pin, catalog, sources, stamp, receipt):
    links, support, summary = hpd.match(parent["records"], parent["groups"], catalog)
    records = {k: {f: parent["records"][k][f] for f in ("name", "city", "state", "point", "cell")} for k in links}
    keep = selected(links)
    for key, station in catalog.items():
        for year, observation in station["years"].items():
            if (key, year) not in keep:
                observation.pop("wet", None)
    return dict(format=FORMAT, dispatch_pin=parent_pin, receipt=receipt, sources=sources,
                known_from=max(stamp, parent["known_from"]), received_at=stamp, limit_m=hpd.LIMIT_M,
                groups=parent["groups"], records=records, response=parent["response"], catalog=catalog,
                links=links, support=support, summary=summary, **CLAIMS)


def build(parent, parent_pin, folder, receipt, cut):
    catalog, sources, stamp = hpd.observations(folder, receipt, cut)
    data = project(parent, parent_pin, catalog, sources, stamp, receipt)
    validate(data, cut)
    return data


def verify_calendar(info, year, keep):
    status = info["status"]
    require(status in (*hpd.REASONS, "complete") and ("wet" in info) == keep, "wrong HPD status or series")
    if status != "complete":
        return
    days = len(hpd.DATES[year])
    require(info["rows"] == days == info["last_row"]-info["first_row"]+1 and info["first_row"] >= 2
            and len(info["point"]) == 2 and -180 <= info["point"][0] <= 180 and -90 <= info["point"][1] <= 90,
            "invalid HPD year or location")
    if keep:
        previous, total = -1, 0
        for i, n in info["wet"]:
            require(type(i) is type(n) is int and previous < i < 24*days and 0 < n < 9999, "invalid HPD series")
            previous, total = i, total+n
        require(type(info["total"]) is int and total == info["total"], "changed annual HPD total")


def validate(data, cut):
    def digest(value):
        return isinstance(value, str) and re.fullmatch("[a-f0-9]{64}", value)

    require(data["format"] == FORMAT and all(data[k] is v for k, v in CLAIMS.items())
            and data["limit_m"] == hpd.LIMIT_M and digest(data["dispatch_pin"]) and digest(data["receipt"])
            and data["response"]["solver"] == dispatch.storm.landfill.SIM
            and data["sources"].keys() == hpd.archive.HOURLY.release.keys(), "wrong hourly scope or parent")
    dispatch.storm.facilities.available(data["received_at"], data["known_from"])
    if data["known_from"] > cut:
        raise payload.Refusal(253, 5, "hourly study unavailable", "Retry at "+data["known_from"]+" or later.")
    dispatch.storm.facilities.available(data["known_from"], cut)
    last = ""
    for key, (path, sha) in hpd.archive.HOURLY.release.items():
        page = data["sources"][key]
        require(page["url"] == hpd.archive.HOURLY.root+path and page["sha256"] == sha
                and last <= page["captured_at"] <= data["received_at"], "changed HPD source")
        last = page["captured_at"]
    catalog = data["catalog"]
    require(len(catalog) == hpd.MEMBERS and data["groups"] and data["records"].keys() == data["links"].keys(),
            "incomplete hourly population")
    keep = selected(data["links"])
    for key, station in catalog.items():
        require(re.fullmatch("[A-Z]{3}[0-9]{8}", key) and digest(station["sha256"])
                and type(station["offset"]) is int and -12 <= station["offset"] <= 14
                and set(station["years"]) == set(YEARS), "invalid HPD station")
        for year, info in station["years"].items():
            verify_calendar(info, year, (key, year) in keep)
    for key, group in data["groups"].items():
        ids = group["members"]
        require(len(ids) == len(set(ids)) == 3 and key == ids[0]
                and group["radial_m"] == [assets.meters(data["records"][key]["point"], data["records"][i]["point"])
                                         for i in ids], "changed dispatch group")
    links, support, summary = hpd.match(data["records"], data["groups"], catalog)
    require(canonical([links, support, summary]) == canonical([data["links"], data["support"], data["summary"]]),
            "inconsistent hourly matches")


def load(path, pin, cut):
    raw = payload.verified(path, pin, assets.LIMIT)
    data = src.debris.decode_json(raw, "hourly study")
    require(canonical(data) == raw, "noncanonical hourly study")
    validate(data, cut)
    return data


def inspect(data, key, year):
    if key not in data["groups"]:
        raise payload.Refusal(253, 5, "unknown group", "Select a shared-haulage anchor.")
    return dict(anchor=key, year=year, status=data["support"][year][key],
                points=[dict(id=i, **data["records"][i], **data["links"][i][year])
                        for i in data["groups"][key]["members"]])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    for name in ("build", "audit", "inspect", "compare", "population"):
        cmd = sub.add_parser(name)
        cmd.add_argument("--as-of", required=True)
        if name in ("build", "audit"):
            cmd.add_argument("--dispatch", type=Path, required=True)
            cmd.add_argument("--dispatch-pin", required=True)
            cmd.add_argument("--archive", type=Path, required=True)
            cmd.add_argument("--receipt", required=True)
        if name in ("build", "population"):
            cmd.add_argument("--out", type=Path, required=True)
        if name != "build":
            cmd.add_argument("--study", type=Path, required=True)
            cmd.add_argument("--pin", required=True)
        if name in ("inspect", "compare"):
            cmd.add_argument("--id", required=name == "compare")
            cmd.add_argument("--year", choices=YEARS, default="2025")
        if name in ("compare", "population"):
            cmd.add_argument("--expect-model")
        if name == "compare":
            cmd.add_argument("--fleet", choices=(1, 2), type=int, default=1)
            cmd.add_argument("--outage", choices=("none", "outlet"), default="outlet")
            cmd.add_argument("--trace", action="store_true", help="Include every clock, appointment and daily ledger")
            cmd.add_argument("--require-feasible", action="store_true", help="Require storage under the measured hours")
    args = parser.parse_args()
    if args.action != "build":
        data = load(args.study, args.pin, args.as_of)
    if args.action in ("build", "audit"):
        parent = dispatch.load(args.dispatch, args.dispatch_pin, args.as_of)
        replay = build(parent, args.dispatch_pin, args.archive, args.receipt, args.as_of)
        if args.action == "build":
            data = replay
            raw = canonical(data)
            require(len(raw) <= assets.LIMIT, "oversized hourly study")
            args.pin = rt.digest(raw)
            assets.private(args.out, raw)
        else:
            require(canonical(data) == canonical(replay), "hourly study differs from source replay")
    result = dict(pin=args.pin, known_from=data["known_from"], receipt=data["receipt"],
                  dispatch_pin=data["dispatch_pin"], summary=data["summary"], **CLAIMS)
    if args.action == "audit":
        result["parents_replayed"] = True
    if args.action == "inspect" and args.id:
        result.update(inspect(data, args.id, args.year))
    if args.action in ("compare", "population"):
        import hourly_model as model
        result["model"] = model.pin()
        if args.expect_model and result["model"] != args.expect_model:
            raise payload.Refusal(530, 8, "changed hourly model", "Reopen the edition for the saved comparison.")
        if args.action == "compare":
            pair = model.compare(data, args.id, args.year, args.fleet, args.outage, trace=args.trace)
            if args.require_feasible and not pair["measured"]["feasible"]:
                raise payload.Refusal(818, 6, "measured timing exceeds storage in this simulation",
                                      "Review the paired shortfalls and trips without --require-feasible.")
            result.update(pair)
        else:
            rows, counts = model.population(data)
            require(result["model"] == model.pin(), "model changed during hourly comparison")
            result["counts"] = counts
            raw = canonical(dict(result, rows=rows))
            assets.private(args.out, raw)
            result["report_pin"] = rt.digest(raw)
    return result


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
