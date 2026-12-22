"""Run a fixed diversion plan through a hypothetical fleet, two loading yards and shared gate slots."""

from bisect import bisect_left
from collections import defaultdict
from heapq import heapreplace

import intake_book
import intake_flow
from us_assets import require

# A shift clock starts at minute zero. Every truck must return before the next shift.
CHOICES = {
    "trucks": (1, 2, 4, 8, 12, 16, 24, 32, 48, 64),
    "payload_t": (12, 18, 22, 26),
    "loaders": (1, 2, 4),
    "bays": (1, 2, 4, 8),
    "hours": (8, 10, 12),
    "load_min": (10, 15, 25, 40),
    "unload_min": (10, 15, 25, 40),
    "speed": (35, 55, 75),
    "detour": (100, 130, 160, 200),
    "week": (5, 6, 7),
    "weekday": ("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"),
    "strategy": ("oldest", "quick", "far"),
}
DEFAULT = {
    "trucks": 16,
    "payload_t": 22,
    "loaders": 2,
    "bays": 2,
    "hours": 10,
    "load_min": 15,
    "unload_min": 15,
    "speed": 55,
    "detour": 130,
    "week": 6,
    "weekday": "Mon",
    "strategy": "oldest",
}
CLAIMS = {
    "observed_trips": False,
    "optimal_schedule": False,
    "gate_acceptance": False,
    "dispatch_authorized": False,
}


def rules():
    return {"choices": CHOICES, "defaults": DEFAULT, **CLAIMS}


def settings(**changes):
    p = DEFAULT | changes
    require(
        p.keys() == CHOICES.keys() and all(type(p[k]) is type(v[0]) and p[k] in v for k, v in CHOICES.items()),
        "invalid truck, calendar or appointment assumption",
    )
    return p


def up(n, d):
    return (n + d - 1) // d


def routes(plan, p):
    """Keep the original two columns. Trucks never change origin or combine destinations."""
    dest = []
    limits = plan["tests"][plan["settings"]["mode"]]
    require(plan["allocation_kg"].keys() == plan["receivers"].keys(), "changed receiver list")
    cost = intake_flow.certify(limits["quota_kg"], plan["receivers"], plan["allocation_kg"])
    require(str(cost) == plan["kg_m"], "different original allocation cost")
    for k, pair in sorted(plan["allocation_kg"].items()):
        for i, kg in enumerate(pair):
            if not kg:
                continue
            m = plan["receivers"][k]["distance_m"][i]
            require(
                i < len(plan["origins"]) and type(m) is int and 0 <= m <= plan["settings"]["radius"] * 1000,
                "assigned receiver outside the screen",
            )
            road = up(m * p["detour"], 100)
            drive = up(60 * road, p["speed"] * 1000)
            dest.append(
                {
                    "origin": i,
                    "receiver": k,
                    "assigned_kg": kg,
                    "metres": m,
                    "one_way_m": road,
                    "drive_min": drive,
                    "minimum_trips": up(kg, 1000 * p["payload_t"]),
                }
            )
    return dest


def calendar(days, p):
    start = CHOICES["weekday"].index(p["weekday"])
    return [day for day in range(1, days + 1) if (day - 1 + start) % 7 < p["week"]]


def window(group, slots, active, days, p):
    """Every split at midnight bounds delivery, even if all earlier releases had already moved."""
    kg = sum(r["assigned_kg"] for r in group)
    upper = (kg, days, 0)
    remaining = 0
    for day in range(days, 0, -1):
        remaining += day in active
        already = sum(r["assigned_kg"] * (day - 1) // days for r in group)
        future = remaining * slots * p["bays"] * p["payload_t"] * 1000
        upper = min(upper, (already + future, day - 1, future))
    return {"upper_kg": upper[0], "after_day": upper[1], "later_slots_kg": upper[2]}


def bounds(lanes, count, days, p, closed, lost_day):
    """Upper bounds on delivery for any dispatch order with these routes and resources."""
    work = calendar(days, p)
    limit, payload, load, unload = p["hours"] * 60, p["payload_t"] * 1000, p["load_min"], p["unload_min"]
    origins, receivers = [], {}
    for i in range(count):
        group = [r for r in lanes if r["origin"] == i]
        if not group:
            origins.append({"at_least_trucks": 0, "at_least_loaders": 0, "upper_kg": 0, "work_min": 0})
            continue

        def minutes(r):
            return load + unload + 2 * r["drive_min"]

        available = limit * len(work)
        required = sum(r["minimum_trips"] * minutes(r) for r in group)
        load_work = sum(r["minimum_trips"] * load for r in group)
        # Pool minutes across trucks and days, ignore gate waiting and run the fastest journeys first.
        # Even a partly filled last truck is granted a full payload.
        remaining = available * p["trucks"]
        trips = 0
        for r in sorted(group, key=minutes):
            n = min(r["minimum_trips"], remaining // minutes(r))
            remaining -= n * minutes(r)
            trips += n
        slots = len(work) * p["loaders"] * (limit // load)
        origins.append(
            {
                "at_least_trucks": up(required, available),
                "at_least_loaders": up(load_work, available),
                "upper_kg": min(sum(r["assigned_kg"] for r in group), payload * min(slots, trips)),
                "work_min": required,
            }
        )
    by_origin = [0] * count
    for k in sorted({r["receiver"] for r in lanes}):
        group = [r for r in lanes if r["receiver"] == k]
        active = {d for d in work if k != closed or d != lost_day}
        possible, widest, assigned = [], 0, 0
        for r in group:
            drive = r["drive_min"]
            # All routes to one destination have nested appointment windows. The shortest has the widest.
            slots = max(0, (limit - drive) // unload - up(load + drive, unload))
            widest = max(widest, slots)
            part = window([r], slots, active, days, p)
            possible.append({"origin": r["origin"], "daily_slots": slots, **part})
            by_origin[r["origin"]] += part["upper_kg"]
            assigned += r["assigned_kg"]
        slots = widest * len(active)
        trips = sum(r["minimum_trips"] for r in group)
        shared = window(group, widest, active, days, p)
        receivers[k] = {
            "at_least_bays": up(trips, slots) if slots else None,
            "upper_kg": min(sum(lane["upper_kg"] for lane in possible), shared["upper_kg"]),
            "shared": shared,
            "separate": possible,
            "assigned_kg": assigned,
            "open_shifts": len(active),
            "slots_per_bay": slots,
        }
    fleet = sum(o["upper_kg"] for o in origins)
    gates = sum(r["upper_kg"] for r in receivers.values())
    # A tight fleet at one origin and tight receiving windows at the other can bind at the same time.
    mixed = sum(min(o["upper_kg"], room) for o, room in zip(origins, by_origin, strict=True))
    return {
        "origins": origins,
        "receivers": receivers,
        "fleet_kg": fleet,
        "gate_kg": gates,
        "separate_gates_kg": by_origin,
        "mixed_kg": mixed,
        "upper_kg": min(mixed, gates),
        "minimum_trips": sum(r["minimum_trips"] for r in lanes),
    }


def bookings(day, days, p, lanes, moved, available, count, blocked, *, hold=0, frozen=(), releases=None):
    """Reserve the earliest usable slot before releasing the loader. Arrival order can differ from booking order."""
    load, unload = p["load_min"], p["unload_min"]
    limit = p["hours"] * 60
    trucks = [[(0, i) for i in range(hold + 1, p["trucks"] + 1)] for _ in range(count)]
    loaders = [[(0, i) for i in range(1, p["loaders"] + 1)] for _ in range(count)]
    gates = defaultdict(int)
    reserved = defaultdict(list)
    for appointment in frozen:
        route = lanes[appointment["lane"]]
        gates[route["receiver"], appointment["unload"] // unload] += 1
        reserved[route["origin"], appointment["loader"]].append(appointment["start"])

    def order(i):
        ready = trucks[i][0][0]
        while True:
            last, loader = loaders[i][0]
            at = max(ready, last)
            # A free loader may have a protected start in the middle of the proposed interval.
            starts = reserved.get((i, loader), ())
            j = bisect_left(starts, at - load + 1)
            if j == len(starts) or starts[j] >= at + load:
                return at, (i + day - 1) % count
            heapreplace(loaders[i], (starts[j] + load, loader))

    indices = [
        [j for j, r in enumerate(lanes) if r["origin"] == i and r["receiver"] != blocked] for i in range(count)
    ]
    active = set(range(count))
    jobs = []
    while active:
        source = min(active, key=order)
        at = order(source)[0]
        best, chosen = None, None
        for j in indices[source]:
            pending = available[j] - moved[j]
            if not pending:
                continue
            lane = lanes[j]
            drive, k = lane["drive_min"], lane["receiver"]
            arrival = at + load + drive
            slot = up(arrival, unload)
            while gates[k, slot] >= p["bays"]:
                slot += 1
            back = (slot + 1) * unload + drive
            if back > limit:
                continue
            kg = min(p["payload_t"] * 1000, pending)
            oldest = (
                bisect_left(releases[j], moved[j] + 1) + 1
                if hold
                else up((moved[j] + 1) * days, lane["assigned_kg"])
            )
            first = oldest if p["strategy"] == "oldest" else -lane["one_way_m"] if p["strategy"] == "far" else 0
            key = (first, back, -kg, k)
            if best is None or key < best:
                best, chosen = key, (j, slot, arrival, back, kg, oldest)
        if chosen is None:
            # The next possible start cannot be earlier, and another booking can only consume a slot.
            active.remove(source)
            continue
        j, slot, arrival, back, kg, oldest = chosen
        k = lanes[j]["receiver"]
        truck, loader = trucks[source][0][1], loaders[source][0][1]
        gates[k, slot] += 1
        moved[j] += kg
        jobs.append(
            {
                "lane": j,
                "kg": kg,
                "since": oldest,
                "truck": truck,
                "loader": loader,
                "bay": gates[k, slot],
                "start": at,
                "arrive": arrival,
                "unload": slot * unload,
                "return": back,
            }
        )
        heapreplace(trucks[source], (back, truck))
        heapreplace(loaders[source], (at + load, loader))
    return jobs


def commitments(days, work, p, lanes, count, closed, lost_day):
    """Compute the extra kg that can be released today without consuming a later promise."""
    moved = [0] * len(lanes)
    everyday = []
    for d in range(1, days + 1):
        available = [r["assigned_kg"] * d // days for r in lanes]
        if d in work:
            bookings(d, days, p, lanes, moved, available, count, closed if d == lost_day else None)
        everyday.append(moved.copy())
    releases = []
    for j, lane in enumerate(lanes):
        amounts = [lane["assigned_kg"] * (d + 1) // days - v[j] for d, v in enumerate(everyday)]
        for d in range(days - 2, -1, -1):
            amounts[d] = min(amounts[d], amounts[d + 1])
        releases.append(amounts)
    return everyday, releases


def augment(d, days, p, lanes, count, blocked, hold, base, releases, moved, available):
    """Replay protected slots, then use only additional trucks. Preserve cumulative work on every lane."""
    prior = base[d - 2].copy() if d > 1 else [0] * len(lanes)
    extra = [m - old for m, old in zip(moved, prior, strict=True)]
    frozen = bookings(d, days, dict(p, trucks=hold), lanes, prior, available, count, blocked)
    require(prior == base[d - 1], "protected reservations changed")
    added = bookings(
        d,
        days,
        p,
        lanes,
        extra,
        [r[d - 1] for r in releases],
        count,
        blocked,
        hold=hold,
        frozen=frozen,
        releases=releases,
    )
    jobs = sorted(frozen + added, key=lambda job: job["start"])
    # Loads draw from the oldest physical inventory first. Only the resource and quantity promises are fixed.
    for job in jobs:
        j = job["lane"]
        job["since"] = up((moved[j] + 1) * days, lanes[j]["assigned_kg"])
        moved[j] += job["kg"]
    require(all(a + b == c for a, b, c in zip(prior, extra, moved, strict=True)), "lost a protected shipment")
    return jobs


def schedule(plan, *, day=1, closed=None, lost_day=None, hold=0, response="rebook", ledger=False, **changes):
    p = settings(**changes)
    days = plan["settings"]["days"]
    count = len(plan["origins"])
    require(
        type(days) is int
        and days in intake_flow.DAYS
        and count in (1, 2)
        and type(ledger) is bool
        and type(day) is int
        and 1 <= day <= days,
        "invalid shift or length of interruption",
    )
    lanes = routes(plan, p)
    work = calendar(days, p)
    require(
        type(hold) is int and hold in (0, *CHOICES["trucks"]) and hold < p["trucks"],
        "choose a smaller fleet to protect or zero for a fresh schedule",
    )
    require(
        (closed is None and lost_day is None)
        or (
            type(closed) is str
            and any(r["receiver"] == closed for r in lanes)
            and type(lost_day) is int
            and lost_day in work
        ),
        "choose one assigned receiver and one scheduled day for a closure",
    )
    require(
        response == "rebook" or (response == "cancel" and closed is not None),
        "choose a closure before cancelling its loads",
    )
    advertised = closed if response == "rebook" else None
    if hold:
        base, releases = commitments(days, work, dict(p, trucks=hold), lanes, count, advertised, lost_day)
    bound = bounds(lanes, count, days, p, closed, lost_day)
    planned = [0] * len(lanes)
    moved = planned if response == "rebook" else planned.copy()
    shifts, daily = [], []
    cancelled_kg = cancelled_trips = 0
    selected = None
    records = []
    for d in range(1, days + 1):
        opening = moved.copy()
        available = [r["assigned_kg"] * d // days for r in lanes]
        blocked = closed if d == lost_day else None
        known = advertised if d == lost_day else None
        jobs, cancellations = [], []
        if d in work:
            jobs = (
                augment(d, days, p, lanes, count, known, hold, base, releases, planned, available)
                if hold
                else bookings(d, days, p, lanes, planned, available, count, known)
            )
            if response == "cancel":
                # Keep every other appointment and all subsequent starts exactly as they were.
                kept = []
                for job in jobs:
                    j = job["lane"]
                    if lanes[j]["receiver"] == blocked:
                        cancellations.append(job)
                        cancelled_kg += job["kg"]
                        cancelled_trips += 1
                    else:
                        job["since"] = up((moved[j] + 1) * days, lanes[j]["assigned_kg"])
                        moved[j] += job["kg"]
                        kept.append(job)
                jobs = kept
        shifts.append(intake_book.audit(d, days, d in work, blocked, p, lanes, jobs, opening, moved))
        daily.append(moved.copy())
        if d == day or ledger:
            record = {
                "day": d,
                "trips": jobs,
                "cancelled": cancellations,
                "by_lane": [
                    {
                        "assigned_to_date_kg": available[j],
                        "delivered_before_kg": opening[j],
                        "delivered_today_kg": moved[j] - opening[j],
                        "pending_kg": available[j] - moved[j],
                    }
                    for j in range(len(lanes))
                ],
            }
            if ledger:
                records.append(record)
            if d == day:
                selected = record
    fixed = plan["tests"][plan["settings"]["mode"]]
    assigned = fixed["moved_kg"]
    delivered = sum(moved)
    total = sum(fixed["demand_kg"])
    summary = {field: sum(s[field] for s in shifts) for field in intake_book.ADD}
    require(
        summary["delivered_kg"] == delivered <= bound["upper_kg"] <= assigned == summary["new_kg"]
        and assigned - delivered == shifts[-1]["pending_kg"]
        and total - assigned == fixed["missed_kg"],
        "shift book does not reconcile with allocation or delivery bounds",
    )
    require(sum(planned) == delivered + cancelled_kg, "cancelled mass changed another booking")
    summary.update(
        {
            "demand_kg": total,
            "assigned_kg": assigned,
            "allocation_gap_kg": total - assigned,
            "cancelled_kg": cancelled_kg,
            "cancelled_trips": cancelled_trips,
            "pending_kg": assigned - delivered,
            "total_gap_kg": total - delivered,
            "unavoidable_kg": assigned - bound["upper_kg"],
            "open_days": len(work),
            "peak_pending_kg": max(s["pending_kg"] for s in shifts),
        }
    )
    return {
        "settings": p,
        "origins": plan["origins"],
        "interruption": plan["settings"],
        "withheld": sorted(k for k, r in plan["receivers"].items() if r["excluded"]),
        "closed": closed,
        "lost_day": lost_day,
        "hold": hold,
        "response": response,
        "holding": intake_book.holding(lanes, days, fixed, count, daily),
        "bounds": bound,
        "summary": summary,
        "detail": selected,
        **({"ledger": records} if ledger else {}),
        "lanes": [{**r, "delivered_kg": moved[j]} for j, r in enumerate(lanes)],
        "shifts": shifts,
        **CLAIMS,
    }
