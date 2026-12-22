"""Check the recorded appointments and find simultaneous resource needs for those exact times."""
from collections import Counter, defaultdict
import math

from dispatch import cell, require
from dispatch_fleet import LOADING_MIN, OPEN, drive


def ceiling(p, sites, lost_service=False):
    """Bound any day's book by granting every trip the shortest leg, zero queue and unlimited demand."""
    cut = p["interruption"] if lost_service else "none"
    count = p["fleet"]-int(cut == "truck")
    travel = min(site["drive_min"] for site in sites)
    gate = ((travel+LOADING_MIN+59)//60)*60+travel
    finish = gate+p["unload"]
    limit = p["shift"]*60
    # The first trip may finish exactly at close. Every subsequent booking waits for the next clock.
    per_truck = 0 if finish > limit else 1+(limit-finish)//(((finish+59)//60)*60)
    slots = 0 if cut == "yard" else p["loads"]
    truck = count*per_truck
    bay = p["bays"]*(max(0, limit-gate)//p["unload"])
    return dict(trucks=count, first_gate=OPEN*60+gate, by_truck=truck, by_bay=bay,
                slots=slots, upper=min(truck, bay, slots))


def assignment(jobs, start, end, name):
    """Check the proposed colouring, then recolour in start order to find the exact interval width."""
    occupied, free = {}, []
    bound = None
    for job in sorted(jobs, key=lambda j: (j[start], j[name])):
        first, last = job[start], job[end]
        resource = job[name]
        require(first < last and occupied.get(resource, 0) <= first, "overlapping "+name+" reservations")
        occupied[resource] = last
        slot = next((i for i, value in enumerate(free) if value <= first), None)
        if slot is None:
            free.append(last)
            bound = first
        else:
            free[slot] = last
    # Whenever a new slot opens, every earlier slot is still in use. That instant proves the lower bound.
    return len(free), bound


def check_day(jobs, day, p, sites):
    down = p["start"] <= day < p["start"]+p["days"]
    lost = int(down and p["interruption"] == "truck")
    require(not (down and p["interruption"] == "yard") and len(jobs) <= p["loads"],
            "closed or overbooked receiving yard")
    if p["booking"] == "reserve":
        release = OPEN+math.ceil(p["shift"]*2/3)
        require(sum(j["booked"] < release*60 for j in jobs) <= p["loads"]-p["loads"]//3,
                "used a protected slot before the release hour")
    times = ("booked", "depart", "arrive", "pickup", "gate", "unload", "finish", "since", "truck", "bay", "site")
    for j in jobs:
        require(all(type(j[k]) is int for k in times) and j["pool"] == 0 and 0 <= j["site"] < len(sites)
                and 0 <= j["truck"] < p["fleet"]-lost and 0 <= j["bay"] < p["bays"],
                "invalid booking resource")
        stop = sites[j["site"]]
        metres, minutes = drive(stop["radial_m"], p)
        require((metres, minutes) == (stop["road_m"], stop["drive_min"])
                and j["booked"]%60 == j["pickup"]%60 == 0 and 0 <= j["since"] <= day*24+j["booked"]//60
                and OPEN*60 <= j["booked"] <= j["depart"] < j["booked"]+60
                and j["arrive"]-j["depart"] == j["gate"]-j["pickup"] == minutes
                and j["pickup"]-j["arrive"] == LOADING_MIN and j["gate"] <= j["unload"]
                and j["finish"]-j["unload"] == p["unload"] and j["finish"] <= (OPEN+p["shift"])*60,
                "inconsistent trip clock")
        require(0 <= j["m3"] <= cell.ASSUME["tanker"] and 0 <= j["kg"] <= j["m3"]*.35+1e-9
                and j["tank"] > 1e-9 and j["tank"]+1e-9 >= p["tank"]*p["trigger"]/100,
                "invalid load or dispatch trigger")
    assignment(jobs, "booked", "pickup", "site")
    trucks, at_trucks = assignment(jobs, "booked", "finish", "truck")
    bays, at_bays = assignment(jobs, "unload", "finish", "bay")
    loads, at = len(jobs), max(j["booked"] for j in jobs)
    if p["booking"] == "reserve":
        early = [j["booked"] for j in jobs if j["booked"] < release*60]
        limit = 0
        while limit-limit//3 < len(early):
            limit += 1
        if limit >= loads:
            loads = limit
            at = max(early)
    return dict(fleet=(trucks+lost, at_trucks), bays=(bays, at_bays), loads=(loads, at))


def close(x, y):
    return math.isclose(x, y, rel_tol=1e-10, abs_tol=1e-7)


def check(run):
    """A schedule witness for the fixed book only. No claim of optimality for a different book."""
    o, p, sites = run["operation"], run["settings"], run["inputs"]
    duration = o["sites"][0]["days"]
    dates, weights = defaultdict(list), defaultdict(list)
    for job in o["tickets"]:
        day = job["day"]
        require(type(day) is int and 0 <= day < duration, "invalid booking date")
        dates[day].append(job)
        weights[job["site"], day].append(job["m3"])
    require(len(o["tickets"]) == o["trips"] and len(o["delays"])+o["trips"] == o["eligible"]
            and Counter(j["reason"] for j in o["delays"]) == Counter(o["delayed"]),
            "incomplete request ledger")
    bounds = {name: dict(required=0, day=None, minute=None) for name in ("fleet", "bays", "loads")}
    capacity = dict(normal=ceiling(p, sites), interrupted=ceiling(p, sites, True))
    for day, jobs in sorted(dates.items()):
        inside = p["start"] <= day < p["start"]+p["days"]
        require(len(jobs) <= capacity["interrupted" if inside else "normal"]["upper"],
                "book exceeds the physical upper bound")
        for name, (count, minute) in check_day(jobs, day, p, sites).items():
            require(count <= p[name], "insufficient "+name+" for recorded appointments")
            if count > bounds[name]["required"]:
                bounds[name] = dict(required=count, day=day, minute=minute)
    for i, state in enumerate(o["sites"]):
        jobs = [j for j in o["tickets"] if j["site"] == i]
        require(len(state["rows"]) == duration and len(jobs) == state["trips"]
                and all(row["day"] == d and close(row["hauled"], math.fsum(weights.get((i, d), [])))
                        for d, row in enumerate(state["rows"]))
                and close(math.fsum(j["m3"] for j in jobs), state["hauled"])
                and close(math.fsum(j["kg"] for j in jobs), state["hauled_kg"]),
                "daily book disagrees with cell transfers")
    for qty, sinks in (("input", ("surface", "excluded", "held", "treated", "hauled", "deficit")),
                       ("input_kg", ("treated_kg", "hauled_kg", "residual_kg", "uncontained_kg"))):
        require(close(o[qty], math.fsum(o[k] for k in sinks))
                and all(close(o[k], math.fsum(s[k] for s in o["sites"])) for k in (qty, *sinks)),
                "portfolio balance mismatch")
    return dict(bounds=bounds, ceiling=capacity, days_with_loads=len(dates), trips=o["trips"])
