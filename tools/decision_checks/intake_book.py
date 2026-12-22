"""Check the concrete day book separately from the scheduler. Recover loads and resource occupancy."""

from us_assets import require

ADD = ("trips", "partial", "new_kg", "delivered_kg", "drive_m", "vehicle_min", "gate_wait_min")
FIELDS = frozenset({"lane", "kg", "since", "truck", "loader", "bay", "start", "arrive", "unload", "return"})


def audit(day, days, opened, blocked, p, lanes, jobs, before, after):
    """A truck is busy up to its return. Endpoints can meet, never overlap."""
    end, size = p["hours"] * 60, p["payload_t"] * 1000
    load, unload = p["load_min"], p["unload_min"]
    totals = dict.fromkeys(ADD, 0)
    at_gate, trucks, loaders = set(), {}, {}
    moved = list(before)
    require(
        type(day) is int
        and type(days) is int
        and 1 <= day <= days
        and type(opened) is bool
        and (opened or not jobs)
        and len(lanes) == len(before) == len(after)
        and all(type(v) is int for v in after),
        "wrong schedule frame",
    )
    previous = 0
    for job in jobs:
        require(
            isinstance(job, dict) and job.keys() == FIELDS and all(type(x) is int for x in job.values()),
            "invalid shift entry",
        )
        j, amount, since = job["lane"], job["kg"], job["since"]
        require(0 <= j < len(lanes) and 1 <= since <= day, "unknown route or source day")
        lane = lanes[j]
        mass = lane["assigned_kg"]
        require(
            0 < amount <= size
            and mass * (since - 1) // days <= moved[j] < mass * since // days
            and (moved[j] + amount) * days <= mass * day,
            "truck took unreleased, empty or excess mass",
        )
        source, gate = lane["origin"], lane["receiver"]
        start, arrival, tip, finish = job["start"], job["arrive"], job["unload"], job["return"]
        truck, loader = (source, job["truck"]), (source, job["loader"])
        bay = (gate, job["bay"], tip)
        require(
            1 <= job["truck"] <= p["trucks"]
            and 1 <= job["loader"] <= p["loaders"]
            and 1 <= job["bay"] <= p["bays"]
            and start >= previous
            and trucks.get(truck, 0) <= start
            and loaders.get(loader, 0) <= start
            and bay not in at_gate,
            "unknown or overlapping resource in shift book",
        )
        road = lane["one_way_m"]
        travel = arrival - start - load
        speed = p["speed"] * 1000
        require(
            (road - 1) * 100 < lane["metres"] * p["detour"] <= road * 100
            and (travel - 1) * speed < 60 * road <= travel * speed
            and gate != blocked
            and tip % unload == 0
            and arrival <= tip
            and finish == tip + unload + travel
            and finish <= end,
            "impossible drive, appointment, closure or return",
        )
        previous = start
        moved[j] += amount
        at_gate.add(bay)
        trucks[truck], loaders[loader] = finish, start + load
        totals["trips"] += 1
        totals["partial"] += int(amount < size)
        totals["drive_m"] += road * 2
        totals["vehicle_min"] += finish - start
        totals["gate_wait_min"] += tip - arrival
        totals["delivered_kg"] += amount
    earlier = sum(r["assigned_kg"] * (day - 1) // days for r in lanes)
    now = sum(r["assigned_kg"] * day // days for r in lanes)
    require(
        moved == after
        and all(
            type(n) is int and 0 <= n <= r["assigned_kg"] * (day - 1) // days
            for n, r in zip(before, lanes, strict=True)
        ),
        "wrong opening or closing inventory",
    )
    totals["new_kg"] = now - earlier
    return {"day": day, "open": opened, "closed": blocked, "pending_kg": now - sum(moved), **totals}


def holding(lanes, days, fixed, count, daily):
    """Space pressure only. Unassigned mass enters separately. Measure before the first departure."""
    results = []
    for i in range(count):
        source = [j for j, r in enumerate(lanes) if r["origin"] == i]
        demand = fixed["demand_kg"][i]
        gap = demand - fixed["quota_kg"][i]
        rows = []
        previous = [0] * len(lanes)
        for d, moved in enumerate(daily, 1):
            released = sum(lanes[j]["assigned_kg"] * d // days for j in source)
            morning = released - sum(previous[j] for j in source)
            evening = released - sum(moved[j] for j in source)
            outside = gap * d // days
            # Find the day when kg number moved + 1 first became available, including small lanes.
            oldest = min(
                (
                    ((moved[j] + 1) * days - 1) // lanes[j]["assigned_kg"] + 1
                    for j in source
                    if moved[j] < lanes[j]["assigned_kg"] * d // days
                ),
                default=None,
            )
            rows.append(
                {
                    "day": d,
                    "before_kg": morning,
                    "after_kg": evening,
                    "oldest_day": oldest,
                    "unassigned_to_date_kg": outside,
                    "combined_before_kg": morning + outside,
                }
            )
            previous = moved

        caps = []
        for length in (1, 3, 7):
            limit = demand * length // days
            over = [r["day"] for r in rows if r["before_kg"] > limit]
            caps.append(
                {"days": length, "kg": limit, "first_over": over[0] if over else None, "days_over": len(over)}
            )
        results.append(
            {
                "peak": max(rows, key=lambda r: r["before_kg"]),
                "peak_with_unassigned": max(rows, key=lambda r: r["combined_before_kg"]),
                "kg_nights": sum(r["after_kg"] for r in rows[:-1]),
                "limits": caps,
                "days": rows,
            }
        )
    return results
