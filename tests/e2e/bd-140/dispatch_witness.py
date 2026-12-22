"""Reconstruct hourly stocks and test each dispatch decision by searching individual bay minutes."""
import argparse
from collections import Counter
from itertools import product
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import dispatch
import dispatch_book
import dispatch_fleet
from dispatch import payload, require, src


def near(a, b, what):
    require(math.isclose(a, b, abs_tol=2e-7, rel_tol=1e-10), "different "+what)


def water(series, cell, coeff, p, tickets, check, *, measured=None, clocks=None):
    """Separate scalar recurrence. Inputs are precipitation and temperature. Only actual pickups are imposed."""
    rain, temp = series
    snow = column = sump = tank = sump_mass = tank_mass = 0.
    totals = Counter()
    a, b = coeff[1]
    capture = cell["cell_m2"]+cell["upslope_m2"]*(100-p["divert"])*.0025
    portion = {"mixed": .169, "covered": .05, "active": .30, "capped": .02}[p["cover"]]
    for d, mm in enumerate(rain):
        cut = p["outage"] if p["start"] <= d < p["start"]+p["days"] else "none"
        prior = snow
        if temp is not None:
            frozen = max(0., min(mm, mm*(2-temp[d])/3))
            snow = max(0., prior+frozen-3*max(temp[d], 0.))
        depth = mm+prior-snow
        q = (depth/24000)*capture*portion
        incoming = deficit = removed = mass = collected = 0.
        for h in range(1, 25):
            index = d*24+h-1
            if measured is not None:
                q = measured[index]*capture*portion/1000
            flow = column*(1-a)+(1-b)*q
            column = q*b+a*column
            resident = p["moisture"]/24
            incoming += flow+resident
            sump += flow+resident
            sump_mass += .02*flow+.35*resident
            concentration = sump_mass/sump if sump else 0.
            pumped = 0. if cut == "pump" else max(0., min(sump, p["pump"]/24, p["tank"]-tank))
            tank += pumped
            tank_mass += pumped*concentration
            loss = max(0., sump-pumped-p["sump"])
            deficit += loss
            totals["uncontained_kg"] += loss*concentration
            sump = min(p["sump"], sump-pumped)
            sump_mass = concentration*sump
            density = tank_mass/tank if tank else 0.
            allowed = size = 0.
            if cut != "outlet" and density <= p["concentration"]*.001+1e-13:
                allowed = min(p["outlet"]/24, tank)
                if density:
                    allowed = min(allowed, max(p["load"]-mass, 0.)/density)
                tank -= allowed
                mass += density*allowed
                removed += allowed
            if (d,h) in tickets:
                load = tickets[d,h]
                size = min(20., tank)
                near(load["m3"], size, "pickup volume")
                near(load["kg"], density*size, "pickup mass")
                tank -= size
                collected += size
                totals["hauled_kg"] += density*size
            tank_mass = tank*density
            if clocks is not None:
                observation = clocks[index]
                for field, value in (("tank", tank), ("sump", sump), ("inlet", flow+resident),
                                     ("deficit", loss), ("treated", allowed), ("hauled", size), ("pumped", pumped)):
                    near(observation[field], value, "hourly "+field)
            if 6 <= h < 6+p["shift"]:
                yield tank, sump
        row = check["rows"][d]
        for name, expected in dict(tank=tank, sump=sump, deficit=deficit, inlet=incoming, rain=mm, snow=snow,
                                   treated=removed, hauled=collected, load=mass).items():
            near(row[name], expected, name+" on day "+str(d))
        totals.update(deficit=deficit, treated=removed, treated_kg=mass, hauled=collected)
    for k, total in totals.items():
        near(check[k], total, k)


def minute_search(p, day, now, held, site):
    """Enumerate every allowed finish and every bay, independent of the sorted-gap scheduler."""
    outages = p["start"] <= day < p["start"]+p["days"]
    interrupted = p["interruption"] if outages else "none"
    available = p["fleet"]-int(interrupted == "truck")
    if interrupted == "yard" or available == 0:
        return "closed"
    drive = math.ceil(math.ceil(5000+site["radial_m"]*p["detour"]/100)*.06/p["speed"]-1e-10)
    close = 360+p["shift"]*60
    pickup = next((t for t in range(now, close, 60) if t >= now+drive+30), close)
    gate = pickup+drive
    if gate+p["unload"] > close:
        return "shift"
    if len(held) == p["loads"]:
        return "quota"
    if (p["booking"] == "reserve" and now < 360+p["shift"]*40
            and len(held) >= math.ceil(p["loads"]*2/3)):
        return "protected"
    slots = product(range(gate, close-p["unload"]+1), range(p["bays"]))
    opening = next(((t, b) for t, b in slots if all(j["bay"] != b or j["finish"] <= t or
                    j["unload"] >= t+p["unload"] for j in held)), None)
    if opening is None:
        return "bay"
    free = set(range(available)) - {j["truck"] for j in held if j["finish"] > now}
    if not free:
        return "busy"
    unload, bay = opening
    return min(free), pickup, bay, unload


def check(data, run, *, profiles=None):
    dispatch_book.check(run)
    p, sites, o = run["settings"], run["inputs"], run["operation"]
    tickets, delays = iter(o["tickets"]), iter(o["delays"])
    streams = []
    days = 366 if run["year"] == "2024" else 365
    for i, site in enumerate(sites):
        key = site["id"]
        if profiles is None:
            records = {key: dict(data["records"][key], full=True)}
            _, rain, temp = dispatch.cell.forcing(dict(records=records, stations=data["stations"]), key, run["year"],
                                                  site["station"], p["thermal"])
            measured = clocks = None
        else:
            rain, measured = profiles[key]
            temp, clocks = None, run["hours"][i]
            require(len(clocks) == 24*days and not p["thermal"]
                    and (measured is None or len(measured) == len(clocks)), "wrong hourly witness coverage")
        require(len(rain) == days, "missing calendar day")
        loads = {(j["day"], j["pickup"]//60): j for j in o["tickets"] if j["site"] == i}
        streams.append(water((rain, temp), site["cell"], data["response"]["coefficients"], p, loads, o["sites"][i],
                             measured=measured, clocks=clocks))
    age = {}
    for d in range(days):
        held = []
        for h in range(6, 6+p["shift"]):
            now, requests = h*60, []
            for i, stream in enumerate(streams):
                tank, sump = next(stream)
                if any(j["site"] == i and j["pickup"] > now for j in held):
                    continue
                if tank <= 1e-9 or tank+1e-9 < p["tank"]*p["trigger"]/100:
                    age.pop(i, None)
                    continue
                age.setdefault(i, d*24+h)
                demands = dict(fill=-math.floor((tank+sump)*1000+.5), oldest=age[i],
                               nearest=sites[i]["drive_min"], code=sites[i]["id"])
                fields = {"oldest": ("oldest", "fill", "code"), "pressure": ("fill", "oldest", "code"),
                          "nearest": ("nearest", "fill", "oldest", "code")}[p["policy"]]
                requests.append(([demands[k] for k in fields], i, tank, sump))
            for _, i, tank, sump in sorted(requests):
                desired = minute_search(p, d, now, held, sites[i])
                if isinstance(desired, str):
                    log = next(delays, None)
                    require(log and log["at"] == now and log["reason"] == desired, "missing or wrong refusal")
                else:
                    log = next(tickets, None)
                    require(log and log["booked"] == now and log["since"] == age.pop(i)
                            and desired == (log["truck"], log["pickup"], log["bay"], log["unload"]),
                            "incorrect booking")
                    held.append(log)
                require(log["site"] == i and log["day"] == d, "different dispatch order")
                near(tank, log["tank"], "request tank")
                near(sump, log["sump"], "request sump")
    require(all(next(stream, None) is None for stream in streams)
            and next(tickets, None) is next(delays, None) is None, "trailing or missing decisions")
    return Counter(cases=1, trips=o["trips"], delays=len(o["delays"]), decision_hours=days*p["shift"],
                   water_hours=3*days*24)


def sample(data, key, year, trial):
    rows = [data["records"][m] for m in data["groups"][key]["members"]]
    choices = [
        {},
        dict(fleet=2),
        dict(fleet=2, booking="reserve"),
        dict(fleet=3, unload=75, loads=8),
        dict(policy="oldest", outage="pump", speed=29, interruption="yard", shift=11, days=8),
        dict(policy="nearest", interruption="truck", shift=14, fleet=2, bays=2, detour=180, unload=85),
        dict(shift=8, unload=90, fleet=4, loads=16, trigger=10, tank=140, cover="active"),
        dict(shift=13, interruption="truck", booking="reserve", loads=5, days=30, tank=75, trigger=15),
        dict(speed=25, detour=200, bays=3, fleet=3, shift=14, cover="covered", concentration=55),
        dict(divert=0, outlet=32, moisture=3, pump=220, load=2, start=0, days=11),
    ]
    p = dict(choices[trial])
    if trial >= 4:
        if trial % 2 and all(len(r["rain"][year]) >= 2 for r in rows):
            p["gauge"] = "second"
        elif all(r["common"] for r in rows):
            p["gauge"] = "common"
        p["thermal"] = all(year in r["temp"] for r in rows)
    return dispatch_fleet.run(data, key, year, p, trace=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--study", type=Path, required=True)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    parser.add_argument("--stride", type=int, default=29, help="take every Nth anchor ordered by HH identifier")
    parser.add_argument("--out", type=Path, help="preserve the counts when the harness captures stdout")
    args = parser.parse_args()
    data = dispatch.load(args.study, args.pin, args.as_of)
    require(1 <= args.stride <= len(data["groups"]), "invalid sample stride")
    keys = sorted(data["groups"])[::args.stride]
    totals, delays, gauges = Counter(), Counter(), Counter()
    model = dispatch_fleet.model_pin()
    for key in keys:
        for year, trial in product(dispatch.YEARS, range(10)):
            run = sample(data, key, year, trial)
            totals.update(check(data, run))
            totals["thermal_cases"] += run["settings"]["thermal"]
            gauges[run["settings"]["gauge"]] += 1
            delays.update(run["operation"]["delayed"])
    require(model == dispatch_fleet.model_pin(), "model changed")
    require(all(delays[k] > 0 for k in dispatch_fleet.WAITS) and totals["thermal_cases"] > 0
            and all(gauges[k] > 0 for k in ("second", "nearest", "common")), "insufficient branch coverage")
    result = dict(study=args.pin, model=model, groups=len(keys), stride=args.stride, totals=totals,
                  delays=delays, gauges=gauges, calibrated=False, decision_grade=False)
    if args.out:
        dispatch.assets.private(args.out, dispatch.canonical(result))
    return result


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
