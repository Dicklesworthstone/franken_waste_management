"""Cross New Year without resetting stocks, mass or outstanding calls. Compare the identical second-year forcing."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch_book as book
import dispatch_fleet as fleet
from dispatch import YEARS, assets, canonical, load, payload, require, rt, src


SPLIT = 366
MONTHS = (31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31)
WATER = ("surface", "excluded", "treated", "hauled", "deficit")
TRACER = ("treated_kg", "hauled_kg", "uncontained_kg")
STOCK = ("snow_m3", "fast", "slow", "sump", "tank", "held", "residual_kg")
FLOWS = ("input", "input_kg", *WATER, *TRACER, "trips", "duty_min", "queue_min", "road_m")


def method():
    # The model pin already covers both water and dispatch solvers.
    return rt.digest(canonical({name: rt.digest(Path(__file__).with_name(name).read_bytes())
                                for name in ("dispatch_continuity.py", "dispatch_book.py")}))


def supported(data, key):
    if key not in data["groups"]:
        return ()
    members = [data["records"][k] for k in data["groups"][key]["members"]]
    if not all(m["common"] for m in members):
        return ()
    if all(all(y in m["temp"] for y in YEARS) and m["temp"]["2024"][0] == m["temp"]["2025"][0]
           for m in members):
        return ("liquid", "snow")
    return ("liquid",)


def litres(x):
    return int(x*1000+.5)


def schedule(trucks, thermal, interrupted):
    """One date specified in advance. The first and second calendars see their own parts of the same event."""
    require(type(trucks) is int and trucks in (1, 2)
            and type(thermal) is bool and type(interrupted) is bool, "unknown New Year scenario")
    def controls(start, length):
        return fleet.settings(dict(fleet=trucks, thermal=thermal, gauge="common", start=start,
                                   days=length if interrupted else 0, outage="outlet" if interrupted else "none"))
    return controls(SPLIT-1, 1), controls(0, 3), controls(SPLIT-1, 4)


def forcing(data, key, mode):
    if mode not in supported(data, key):
        raise payload.Refusal(253, 5, "incomplete fixed stations for the two calendars",
                              "Choose an anchor with common rain gauges and, for snow, the same thermometers.")
    first, second, _ = schedule(1, mode == "snow", False)
    sites, a, _ = fleet.inputs(data, key, "2024", first)
    other, b, _ = fleet.inputs(data, key, "2025", second)
    require(sites == other, "different source, station or geometry after New Year")
    joined = []
    for (r, t), (s, u) in zip(a, b, strict=True):
        require(len(r) == SPLIT and len(s) == sum(MONTHS) and
                (t is None and u is None if mode == "liquid" else len(t) == SPLIT and len(u) == sum(MONTHS)),
                "incomplete paired weather series")
        joined.append((r+s, None if t is None else t+u))
    return sites, (a, b, joined)


def same_history(before, both):
    """Future weather must not change a single earlier request, stock observation or trip."""
    for field in ("tickets", "delays"):
        require(before[field] == [r for r in both[field] if r["day"] < SPLIT],
                "service history changed on extension")
    for a, b in zip(before["sites"], both["sites"], strict=True):
        require(len(a["rows"]) == SPLIT and len(b["rows"]) == SPLIT+sum(MONTHS)
                and a["rows"] == b["rows"][:SPLIT], "calendar prefix mismatch")


def second_year(operation, prefix=None):
    """Subtract flows through December 31. The stocks on that date are opening inventory, never a new inflow."""
    start = SPLIT if prefix else 0
    out = {k: operation[k]-(prefix[k] if prefix else 0) for k in FLOWS}
    days = [s["rows"][start:] for s in operation["sites"]]
    require(len(days) == 3 and all(len(r) == sum(MONTHS) for r in days), "incomplete second year")
    for name, outputs, stock in [("input", WATER, "held"), ("input_kg", TRACER, "residual_kg")]:
        out[stock] = operation[stock]
        opening = prefix[stock] if prefix else 0.
        require(book.close(opening+out[name], out[stock]+sum(out[k] for k in outputs)),
                "second-year stocks and flows do not reconcile")
        for i, ending in enumerate(operation["sites"]):
            prior = prefix["sites"][i] if prefix else {}
            require(book.close(prior.get(stock, 0)+ending[name]-prior.get(name, 0),
                               ending[stock]+sum(ending[k]-prior.get(k, 0) for k in outputs)),
                    "second-year point balance failed")
    tickets = [t for t in operation["tickets"] if t["day"] >= start]
    require(len(tickets) == out["trips"] and book.close(sum(t["m3"] for t in tickets), out["hauled"])
            and book.close(sum(t["kg"] for t in tickets), out["hauled_kg"]), "second-year trip totals disagree")
    out["prior_calls"] = sum(t["since"] < start*24 for t in tickets)
    out["deficit_l"] = litres(out["deficit"])
    out["point_l"] = [litres(sum(d["deficit"] for d in rows)) for rows in days]
    daily = [sum(r["deficit"] for r in day) for day in zip(*days, strict=True)]
    require(book.close(sum(daily), out["deficit"]), "daily shortfalls do not reproduce the second year")
    at, monthly = 0, []
    for n in MONTHS:
        monthly.append(litres(sum(daily[at:at+n])))
        at += n
    out["month_l"] = monthly
    out["later_l"] = litres(sum(daily[MONTHS[0]:]))
    return out


def difference(first, second):
    """Count dates with a point-level change in unmet volume or in the pickup book, at litre precision."""
    def records(op, start):
        result = [[] for _ in range(sum(MONTHS))]
        for job in op["tickets"]:
            if job["day"] >= start:
                result[job["day"]-start].append((job["site"], job["pickup"], litres(job["m3"])))
        return result
    empty, carry = records(first, 0), records(second, SPLIT)
    service, volume = [], []
    for i in range(sum(MONTHS)):
        if empty[i] != carry[i]:
            service.append(i)
        if any(litres(a["rows"][i]["deficit"]) != litres(b["rows"][i+SPLIT]["deficit"])
               for a, b in zip(first["sites"], second["sites"], strict=True)):
            volume.append(i)
    def changed(days):
        return dict(count=len(days), first=days[0] if days else None, last=days[-1] if days else None)
    return dict(pickups=changed(service), unmet=changed(volume))


def pair(sites, weather, coefficients, settings):
    """Run a prefix, an empty restart and an uninterrupted sequence with identical controls on common days."""
    runs = []
    for series, p in zip(weather, settings, strict=True):
        require(0 <= p["start"] and p["start"]+p["days"] <= len(series[0][0]),
                "event outside the joined calendar")
        result = fleet.season(sites, series, coefficients, p, trace=True)
        book.check(dict(operation=result, inputs=sites, settings=p))
        runs.append(result)
    before, after, both = runs
    same_history(before, both)
    require(all(a["outage"] == b["outage"] for s, t in zip(after["sites"], both["sites"], strict=True)
                for a, b in zip(s["rows"], t["rows"][SPLIT:], strict=True)), "mismatched second-year outage")
    opening = [{k: site[k] for k in STOCK} for site in before["sites"]]
    return dict(opening=opening, reset=second_year(after), continued=second_year(both, before),
                changes=difference(after, both))


def group(data, key, mode):
    sites, series = forcing(data, key, mode)
    result = dict(gauges=[s["station"] for s in sites],
                  thermometers=[s["thermometer"][0] for s in sites] if mode == "snow" else None)
    for event in ("normal", "interrupted"):
        result[event] = {label: pair(sites, series, data["response"]["coefficients"],
                                    schedule(n, mode == "snow", event == "interrupted"))
                         for n, label in enumerate(("one", "two"), 1)}
    return result


def report(data, selected=None, mode=None):
    if selected and not supported(data, selected):
        raise payload.Refusal(253, 5, "anchor lacks a fixed rain series for every point",
                              "Select a group with common precipitation stations for both years.")
    rows = {}
    counts = Counter()
    for key in [selected] if selected is not None else sorted(data["groups"]):
        modes = supported(data, key)
        if mode is not None:
            if mode not in modes and selected is None:
                continue
            modes = (mode,)
        if modes:
            rows[key] = {m: group(data, key, m) for m in modes}
            counts.update(modes)
    require(rows and (selected is not None or mode == "snow" or counts["liquid"] == data["summary"]["common"]),
            "empty or incomplete continuity study")
    return dict(results=rows, groups=dict(counts), calendars=sum(counts.values())*12,
                dates=["2024-01-01", "2025-12-31"], cut=["2024-12-31", "2025-01-03"],
                fixed_fleet=True, fixed_stations=True, measured_opening=False)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--study", type=Path, required=True)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    parser.add_argument("--expect-model", required=True)
    parser.add_argument("--expect-method")
    parser.add_argument("--id", help="one HH anchor instead of all eligible groups")
    parser.add_argument("--mode", choices=("liquid", "snow"), help="one fixed-station comparison only")
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    data = load(args.study, args.pin, args.as_of)
    model, check = fleet.model_pin(), method()
    if args.expect_model != model or args.expect_method is not None and args.expect_method != check:
        raise payload.Refusal(530, 8, "different continuity model or implementation",
                              "Use the method and model printed by the selected atlas.")
    result = report(data, args.id, args.mode)
    require(fleet.model_pin() == model and method() == check, "method changed during New Year replay")
    info = dict(study=args.pin, model=model, method=check, calibrated=False, decision_grade=False,
                export_authorized=False)
    raw = canonical(dict(result, **info))
    assets.private(args.out, raw)
    return dict(info, sha256=rt.digest(raw), groups=result["groups"], calendars=result["calendars"])


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
