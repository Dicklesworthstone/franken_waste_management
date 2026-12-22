"""Audit the simulated day books without using scheduler helpers for clocks, inventory or utilization."""

import sys
from collections import Counter
from hashlib import sha256
from math import ceil
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import intake_flow
import intake_shifts
import intake_timing
from us_assets import canonical, meters, require

HOME = ("1000046", "1003918")
CO = ("1003911", "1006044")
TX = ("1004491", "1006817")
ISLAND = ("1000216",)
TESTS = (HOME, CO, TX, ISLAND, ("1007212", "1007725"), ("1000046",))
VARIANTS = [("base", 16, 0), ("fresh", 32, 0), ("protected", 32, 16)]


def mark(bits, key, start, end):
    """One bit per minute. This accepts a return and a departure at the same minute."""
    mask = ((1 << (end - start)) - 1) << start
    occupied = bits.get(key, 0)
    require(not mask & occupied, "two bookings for the same resource")
    bits[key] = occupied | mask


def promise(t):
    return tuple(t[k] for k in ("truck", "loader", "bay", "lane", "kg", "start", "arrive", "unload", "return"))


def audit(data, plan, book, counts, prior=None):
    p = book["settings"]
    origins = plan["origins"]
    lanes = book["lanes"]
    days = plan["settings"]["days"]
    scheduled = plan["tests"][plan["settings"]["mode"]]
    demand = scheduled["cuts_kg"]["demand"]
    size, load, unload, end = p["payload_t"] * 1000, p["load_min"], p["unload_min"], p["hours"] * 60
    lead = ("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun").index(p["weekday"])
    expected = {(i, k): q for k, pair in plan["allocation_kg"].items() for i, q in enumerate(pair) if q}
    require(len(lanes) == len(expected), "missing assigned lane")
    distance = []
    for lane in lanes:
        i, k, q = lane["origin"], lane["receiver"], lane["assigned_kg"]
        origin = data["sites"][origins[i]]
        receiver = data["sites"][k]
        m = meters(origin["point"], receiver["point"])
        road = ceil(m * p["detour"] / 100)
        minutes = ceil(road * 60 / (p["speed"] * 1000))
        require(
            expected.pop((i, k), None) == q
            and [lane["metres"], lane["one_way_m"], lane["drive_min"]] == [m, road, minutes],
            "untraceable drive",
        )
        distance.append((road, minutes))
    delivered = [0] * len(lanes)
    total = Counter()
    days_seen = book["ledger"]
    require(
        len(days_seen) == len(book["shifts"]) == days and book["detail"] == days_seen[book["detail"]["day"] - 1],
        "missing or stale selected ledger day",
    )
    for d, (row, receipt) in enumerate(zip(days_seen, book["shifts"], strict=True), 1):
        working = (lead + d - 1) % 7 < p["week"]
        prior_kg = delivered.copy()
        closed = book["closed"] if d == book["lost_day"] else None
        require(
            row["day"] == d == receipt["day"]
            and receipt["open"] is working
            and receipt["closed"] == closed
            and (working or not row["trips"]),
            "wrong calendar or day off",
        )
        used = {}
        today = Counter()
        released = [lane["assigned_kg"] * d // days for lane in lanes]
        if prior is not None:
            old = prior["ledger"][d - 1]["trips"]
            if book["response"] == "cancel":
                missing = [t for t in old if lanes[t["lane"]]["receiver"] == closed]
                require(missing == row["cancelled"], "different set of cancelled trips")
                survivors = [promise(t) for t in old if lanes[t["lane"]]["receiver"] != closed]
                require(survivors == [promise(t) for t in row["trips"]], "moved an unaffected appointment")
                counts["cancelled"] += len(missing)
            else:
                protected = [promise(t) for t in row["trips"] if t["truck"] <= book["hold"]]
                require(protected == [promise(t) for t in old], "missing protected booking")
                counts["held"] += len(protected)
        for t in row["trips"]:
            j = t["lane"]
            lane = lanes[j]
            i, k, q = lane["origin"], lane["receiver"], lane["assigned_kg"]
            kg = t["kg"]
            require(
                k != closed
                and 0 < kg <= size
                and delivered[j] + kg <= released[j]
                and t["since"] == ceil((delivered[j] + 1) * days / q),
                "load, release or closure violation",
            )
            delivered[j] += kg
            road, travel = distance[j]
            start, arrival, slot, finish = t["start"], t["arrive"], t["unload"], t["return"]
            require(
                start >= 0
                and arrival == start + load + travel
                and slot >= arrival
                and slot % unload == 0
                and finish == slot + unload + travel
                and finish <= end,
                "travel, waiting or return mismatch",
            )
            require(
                1 <= t["bay"] <= p["bays"]
                and 1 <= t["truck"] <= p["trucks"]
                and 1 <= t["loader"] <= p["loaders"],
                "resource id out of range",
            )
            mark(used, ("vehicle", i, t["truck"]), start, finish)
            mark(used, ("loader", i, t["loader"]), start, start + load)
            mark(used, ("gate", k, t["bay"]), slot, slot + unload)
            today["drive_m"] += road * 2
            today["gate_wait_min"] += slot - arrival
            today["partial"] += int(kg < size)
            today["delivered_kg"] += kg
        today["trips"] = len(row["trips"])
        today["vehicle_min"] = sum(value.bit_count() for key, value in used.items() if key[0] == "vehicle")
        today["new_kg"] = sum(released) - sum(r["assigned_kg"] * (d - 1) // days for r in lanes)
        require(
            sum(value.bit_count() for value in used.values())
            == today["vehicle_min"] + today["trips"] * (load + unload)
            and all(v == receipt[k] for k, v in today.items())
            and receipt["pending_kg"] == sum(released) - sum(delivered),
            "different minutes or day balance",
        )
        total.update(today)
        for j, entry in enumerate(row["by_lane"]):
            require(
                entry
                == {
                    "assigned_to_date_kg": released[j],
                    "delivered_before_kg": prior_kg[j],
                    "delivered_today_kg": delivered[j] - prior_kg[j],
                    "pending_kg": released[j] - delivered[j],
                },
                "different printed lane balance",
            )
        require(len(row["by_lane"]) == len(lanes), "lost an idle lane")
        for i, source in enumerate(book["holding"]):
            r = source["days"][d - 1]
            mine = [j for j, s in enumerate(lanes) if s["origin"] == i]
            age = [
                ceil((delivered[j] + 1) * days / lanes[j]["assigned_kg"])
                for j in mine
                if released[j] > delivered[j]
            ]
            gap = scheduled["demand_kg"][i] - scheduled["quota_kg"][i]
            require(
                r["oldest_day"] == min(age, default=None)
                and r["after_kg"] == sum(released[j] - delivered[j] for j in mine)
                and r["before_kg"] == sum(released[j] - prior_kg[j] for j in mine)
                and r["combined_before_kg"] == r["before_kg"] + gap * d // days,
                "unreconciled holding space",
            )
    require([r["delivered_kg"] for r in lanes] == delivered, "lost a lane")
    s = book["summary"]
    require(
        all(
            s[k] == total[k]
            for k in ("trips", "partial", "gate_wait_min", "vehicle_min", "drive_m", "new_kg", "delivered_kg")
        )
        and demand
        == sum(delivered) + s["pending_kg"] + s["allocation_gap_kg"]
        == sum(delivered) + s["total_gap_kg"]
        and s["pending_kg"] >= s["unavoidable_kg"] == s["assigned_kg"] - book["bounds"]["upper_kg"] >= 0,
        "trip totals do not reconcile",
    )
    counts.update(schedules=1, days=days, trips=total["trips"], partial=total["partial"])
    return {
        "by_origin_kg": [sum(a for j, a in enumerate(delivered) if lanes[j]["origin"] == i) for i in range(2)],
        **{
            k: s[k]
            for k in (
                "delivered_kg",
                "pending_kg",
                "total_gap_kg",
                "unavoidable_kg",
                "trips",
                "gate_wait_min",
                "vehicle_min",
                "drive_m",
            )
        },
    }


def run(data, observations, full):
    counts = Counter()
    results = []
    group = observations if full else TESTS
    for ids in group:
        plan = intake_flow.compare(data, ids)
        expected = plan["tests"]["reserve"]
        row = {
            "origins": list(ids),
            "demand_kg": sum(expected["demand_kg"]),
            "assigned_kg": sum(expected["quota_kg"]),
        }
        original = None
        for label, trucks, hold in VARIANTS:
            book = intake_shifts.schedule(plan, trucks=trucks, hold=hold, ledger=True)
            row[label] = audit(data, plan, book, counts, original if hold else None)
            if label == "base":
                original = book
        before = row["base"]["by_origin_kg"]
        row["loss_kg"] = max(0, *(a - b for a, b in zip(before, row["fresh"]["by_origin_kg"], strict=True)))
        require(
            all(a <= b for a, b in zip(before, row["protected"]["by_origin_kg"], strict=True)),
            "lost service despite protected times",
        )
        results.append(row)
    require(counts["schedules"] == 3 * len(group) and counts["days"] == 90 * len(group), "missing daily data")
    totals = Counter()
    plan = intake_flow.compare(data, HOME)
    fingerprint = sha256()
    for gate in ["1002134", "1004692", "1007682", "1007693", "1010207"] if full else ["1007693"]:
        timing = intake_timing.compare(plan, gate)
        fingerprint.update(canonical(timing))
        for rule, comparison in timing["strategies"].items():
            open_book = intake_shifts.schedule(plan, strategy=rule, ledger=True)
            require(comparison["open_kg"] == open_book["summary"]["delivered_kg"], "bad open reference")
            for test in comparison["rows"]:
                for response in ("cancel", "rebook"):
                    day = test["day"]
                    trial = intake_shifts.schedule(
                        plan, day=day, strategy=rule, closed=gate, lost_day=day, response=response, ledger=True
                    )
                    res = audit(data, plan, trial, totals, open_book if response == "cancel" else None)
                    require(
                        test[response + "_kg"] == res["delivered_kg"]
                        and test[response + "_by_origin_kg"] == res["by_origin_kg"],
                        "different date replay",
                    )
    require(totals["schedules"] == (780 if full else 156), "date comparison omitted a shift")
    return {
        "national": counts,
        "closures": totals,
        "timing_sha256": fingerprint.hexdigest(),
        "fleet_rows_sha256": digest(results),
    }


def digest(rows):
    return sha256(canonical(sorted(rows, key=lambda row: row["origins"]))).hexdigest()
