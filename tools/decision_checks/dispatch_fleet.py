"""A common decision clock for three storm cells and one hypothetical receiving yard."""
from collections import Counter
from pathlib import Path

from dispatch import YEARS, assets, canonical, cell, eligible_pair, payload, require, rt

OPEN = 6
SPUR_M = 5000
LOADING_MIN = 30
POLICIES = ("pressure", "oldest", "nearest")
WAITS = ("closed", "shift", "quota", "protected", "bay", "busy")
OPTIONS = dict(policy=POLICIES, gauge=("nearest", "second", "common"), booking=("open", "reserve"),
               interruption=("none", "truck", "yard"), outage=("none", "outlet", "pump"),
               cover=tuple(cell.COVER))
BOUNDS = dict(fleet=(1, 4), loads=(1, 16), bays=(1, 3), shift=(8, 14), unload=(15, 90),
              speed=(25, 80), detour=(100, 200))
CELL_KEYS = ("divert", "cover", "thermal", "pump", "sump", "tank", "outlet", "trigger",
             "outage", "start", "days", "concentration", "load", "moisture")
DEFAULT = dict(policy="pressure", gauge="nearest", booking="open", interruption="none", fleet=1, loads=6, bays=1,
               shift=12, unload=30, speed=50, detour=130, **{k: cell.DEFAULT[k] for k in CELL_KEYS})


def rules():
    return dict(open=OPEN, spur_m=SPUR_M, loading_min=LOADING_MIN, options=OPTIONS, waits=WAITS,
                bounds={**BOUNDS, **{k: cell.LIMITS[k] for k in CELL_KEYS if k in cell.LIMITS}},
                defaults=DEFAULT, assumptions=cell.ASSUME, cover=cell.COVER)


def model_pin():
    sources = ("dispatch_fleet.py", "storm_case.py", "dispatch_model.js", "storm_model.js")
    return rt.digest(canonical(dict(rules=rules(),
                                    source={s: rt.digest(Path(__file__).with_name(s).read_bytes()) for s in sources})))


def settings(changes):
    if isinstance(changes, dict) and "recirculation" in changes:
        cell.options(changes)  # retain the coupled-law refusal
    require(isinstance(changes, dict) and changes.keys() <= DEFAULT.keys(), "unknown fleet assumption")
    p = dict(DEFAULT, **changes)
    require(all(p[k] in allowed for k, allowed in OPTIONS.items())
            and all(type(p[k]) is int and lo <= p[k] <= hi for k, (lo, hi) in BOUNDS.items()),
            "invalid dispatch controls")
    cell.options({k: p[k] for k in CELL_KEYS})
    return p


def drive(radial, p):
    """Whole minutes each way, rounded up. The common spur applies even at the anchor."""
    distance = SPUR_M + (radial*p["detour"]+99)//100
    speed = p["speed"]*1000
    return distance, (distance*60+speed-1)//speed


def inputs(data, key, year, p):
    if key not in data["groups"] or year not in YEARS:
        raise payload.Refusal(253, 5, "no complete group or year",
                              "Inspect the HH anchor and choose one with two eligible neighbours.")
    group = data["groups"][key]
    members = group["members"]
    require(len(set(members)) == len(members) == 3 and members[0] == key, "invalid dispatch members")
    sites, weather = [], []
    rows = [data["records"][k] for k in members]
    for i, (k, row, radius) in enumerate(zip(members, rows, group["radial_m"], strict=True)):
        require(k.startswith("hh:") and row["status"] in ("complete", "no_pair")
                and radius == assets.meters(rows[0]["point"], row["point"]) <= data["radius_m"]
                and all(eligible_pair(row, prior, assets.meters(row["point"], prior["point"]))
                        for prior in rows[:i]), "inconsistent dispatch group")
        choices = row["rain"][year]
        name = {"nearest": choices[0][0], "second": choices[1][0] if len(choices) > 1 else None,
                "common": row["common"]}[p["gauge"]]
        if not name:
            raise payload.Refusal(253, 5, "missing requested gauge for "+k,
                                  "Select the nearest gauges or a group with the requested coverage.")
        # The projection already withheld every incomplete terrain window.
        source = dict(records={k: dict(row, full=True)}, stations=data["stations"])
        station, rain, temp = cell.forcing(source, k, year, name, p["thermal"])
        weather.append((rain, temp))
        road, minutes = drive(radius, p)
        sites.append(dict(id=k, station=station, gauge_m=dict(choices)[station],
                          thermometer=row["temp"][year] if p["thermal"] else None,
                          cell=row["cell"], radial_m=radius, road_m=road, drive_min=minutes))
    length = len(weather[0][0])
    require(p["start"] < length and p["start"]+p["days"] <= length, "outage crosses the year boundary")
    daily = [sum(round(w[0][day]*10) for w in weather) for day in range(length)]
    wet = max(range(length-max(3, p["days"])+1), key=lambda day: sum(daily[day:day+3]))
    return sites, weather, wet


def appointment(now, minutes, bays, p):
    """Find the earliest gap in a bay calendar, including gaps before longer trips already booked."""
    closing = (OPEN+p["shift"])*60
    pickup = ((now+minutes+LOADING_MIN+59)//60)*60
    gate = pickup+minutes
    if gate+p["unload"] > closing:
        return "shift", None
    def free(calendar):
        at = gate
        for start, finish in calendar:
            if at+p["unload"] <= start:
                break
            at = max(at, finish)
        return at

    unload, bay = min((free(calendar), j) for j, calendar in enumerate(bays))
    finish = unload+p["unload"]
    if finish > closing:
        return "bay", None
    return None, dict(depart=pickup-LOADING_MIN-minutes, arrive=pickup-LOADING_MIN, pickup=pickup,
                      gate=gate, bay=bay, unload=unload, finish=finish)


def priority(policy, fill, pending, drive_min, key):
    # Compare litres. Floating point noise at a full tank cannot break a tie.
    pressure = -int(fill*1000+.5)
    if policy == "oldest":
        return pending, pressure, key
    if policy == "nearest":
        return drive_min, pressure, pending, key
    return pressure, pending, key


def yard(p, interrupted):
    lost = int(interrupted and p["interruption"] == "truck")
    return dict(trucks=[0]*(p["fleet"]-lost), calendars=[[] for _ in range(p["bays"])],
                closed=interrupted and p["interruption"] == "yard", used=0)


def reserve(pool, p, now, minutes):
    if pool["closed"] or not pool["trucks"]:
        return "closed", None
    reason, job = appointment(now, minutes, pool["calendars"], p)
    if reason == "shift":
        return reason, None
    if pool["used"] >= p["loads"]:
        return "quota", None
    if (p["booking"] == "reserve" and (now-OPEN*60)*3 < p["shift"]*120
            and pool["used"] >= p["loads"]-p["loads"]//3):
        return "protected", None
    if reason:
        return reason, None
    truck = next((i for i, at in enumerate(pool["trucks"]) if at <= now), None)
    if truck is None:
        return "busy", None
    pool["trucks"][truck] = job["finish"]
    calendar = pool["calendars"][job["bay"]]
    calendar.append((job["unload"], job["finish"]))
    calendar.sort()
    pool["used"] += 1
    return None, dict(job, truck=truck, booked=now)


def season(sites, weather, coefficients, p, *, trace=False, dedicated=False, hourly=None, hour_logs=None):
    """All three generators stop at the same hour. Decisions use only current stocks and reservations."""
    clocks = range(OPEN, OPEN+p["shift"])
    params = cell.options(dict(trucks=0, **{k: p[k] for k in CELL_KEYS}))
    require((hourly is None or len(hourly) == len(sites) and all(row is not None for row in hourly))
            and (hour_logs is None or len(hour_logs) == len(sites)), "incomplete hourly fleet")
    streams = [cell.sequence(rain, temp, site["cell"], coefficients, params, detail=trace, appointments=clocks,
                             hourly=hourly[i] if hourly is not None else None,
                             hour_log=hour_logs[i] if hour_logs is not None else None)
               for i, (site, (rain, temp)) in enumerate(zip(sites, weather, strict=True))]
    states = [next(stream) for stream in streams]
    count = len(sites)
    pending = [None]*count
    assigned = [None]*count
    waiting, ledger, delays, reasons = [0]*count, [], [], Counter()
    totals = dict(road_m=0, driving_min=0, duty_min=0, queue_min=0, conflicts=0, peak_requests=0,
                  partial=0, empty=0, eligible=0, trips=0, hauled=0., hauled_kg=0.)
    for day in range(len(weather[0][0])):
        down = p["start"] <= day < p["start"]+p["days"]
        pools = [yard(p, down) for _ in range(count if dedicated else 1)]
        for hour in clocks:
            now = hour*60
            requests = []
            for i, (stream, site) in enumerate(zip(streams, sites, strict=True)):
                tank, sump, density = states[i]
                job = assigned[i]
                collect = job is not None and job["pickup"] == now
                if collect:
                    size = cell.ASSUME["tanker"]
                    volume = min(tank, size)
                    tank -= volume
                    job.update(m3=volume, kg=density*volume)
                    totals["hauled"] += volume
                    totals["hauled_kg"] += density*volume
                    totals["partial"] += volume < size-1e-9
                    totals["empty"] += volume <= 1e-9
                    assigned[i] = None
                states[i] = stream.send(collect)
                if assigned[i] is not None:
                    continue
                if tank <= 1e-9 or tank+1e-9 < p["tank"]*p["trigger"]/100:
                    pending[i] = None
                    continue
                if pending[i] is None:
                    pending[i] = day*24+hour
                rank = priority(p["policy"], tank+sump, pending[i], site["drive_min"], site["id"])
                requests.append((rank, i, tank, sump))
            totals["eligible"] += len(requests)
            totals["conflicts"] += len(requests) > 1
            totals["peak_requests"] = max(totals["peak_requests"], len(requests))
            for _, i, tank, sump in sorted(requests):
                pool = i if dedicated else 0
                site = sites[i]
                reason, job = reserve(pools[pool], p, now, site["drive_min"])
                if reason:
                    reasons[reason] += 1
                    waiting[i] += 1
                    if trace:
                        delays.append(dict(day=day, at=now, site=i, reason=reason, tank=tank, sump=sump))
                    continue
                job.update(day=day, pool=pool, site=i, since=pending[i], tank=tank, sump=sump)
                assigned[i], pending[i] = job, None
                totals["trips"] += 1
                totals["road_m"] += 2*site["road_m"]
                totals["driving_min"] += 2*site["drive_min"]
                totals["duty_min"] += job["finish"]-job["depart"]
                totals["queue_min"] += job["unload"]-job["gate"]
                if trace:
                    ledger.append(job)
        require(not any(assigned), "uncompleted booking at shift close")
    require(all(isinstance(r, dict) for r in states) and totals["trips"] == sum(r["trips"] for r in states)
            and all(abs(totals[k]-sum(r[k] for r in states)) < 1e-7 for k in ("hauled", "hauled_kg"))
            and totals["eligible"] == totals["trips"] + sum(reasons.values()), "fleet ledger mismatch")
    sums = ("deficit", "uncontained_kg", "held", "residual_kg", "treated", "treated_kg", "service_usd", "input",
            "input_kg", "excluded", "surface")
    return dict(totals, **{k: sum(r[k] for r in states) for k in sums},
                delayed={k: reasons[k] for k in WAITS}, waiting=waiting, sites=states, tickets=ledger, delays=delays)


def variants(p):
    for name in POLICIES:
        if p["policy"] != name:
            yield name, dict(p, policy=name), False
    yield "dedicated", p, True
    yield "no_haul", dict(p, fleet=0, interruption="none"), False
    for name, field in (("extra_truck", "fleet"), ("extra_bay", "bays"), ("extra_slot", "loads")):
        if p[field] < BOUNDS[field][1]:
            yield name, dict(p, **{field: p[field]+1}), False
    if p["bays"] < BOUNDS["bays"][1] and p["loads"] < BOUNDS["loads"][1]:
        yield "both", dict(p, bays=p["bays"]+1, loads=p["loads"]+1), False
    if p["loads"] >= 3:
        if p["booking"] == "open":
            yield "reserve", dict(p, booking="reserve"), False
            if p["fleet"] < BOUNDS["fleet"][1]:
                yield "protected_truck", dict(p, fleet=p["fleet"]+1, booking="reserve"), False
        else:
            yield "open", dict(p, booking="open"), False
    yield "no_outage", dict(p, interruption="none", outage="none"), False


def run(data, key, year, changes, *, trace=False, compare=False):
    p = settings(changes)
    sites, weather, wet = inputs(data, key, year, p)
    if p["start"] < 0:
        p["start"] = wet
    coeff = data["response"]["coefficients"]
    operation = season(sites, weather, coeff, p, trace=trace)
    comparisons = {}
    if compare:
        for label, trial, dedicated in variants(p):
            r = season(sites, weather, coeff, trial, dedicated=dedicated)
            comparisons[label] = {k: v for k, v in r.items() if k not in ("sites", "tickets", "delays")}
            comparisons[label]["by_site"] = [s["deficit"] for s in r["sites"]]
    return dict(anchor=key, year=year, inputs=sites, settings=p, wettest=wet,
                operation=operation, comparisons=comparisons)
