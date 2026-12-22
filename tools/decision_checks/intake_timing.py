"""One gate, every possible closure date. Fresh dispatch and cancellations with the other trips fixed."""

import intake_book
import intake_shifts as shifts
from us_assets import require


def outcomes(lanes, moved, count):
    return [sum(m for r, m in zip(lanes, moved, strict=True) if r["origin"] == i) for i in range(count)]


def timeline(days, p, lanes, count, gate):
    work = shifts.calendar(days, p)
    due = [[r["assigned_kg"] * d // days for r in lanes] for d in work]
    starts = [[0] * len(lanes)]
    cancellations = []
    for d, available in zip(work, due, strict=True):
        opening = starts[-1]
        moved = opening.copy()
        jobs = shifts.bookings(d, days, p, lanes, moved, available, count, None)
        intake_book.audit(d, days, True, None, p, lanes, jobs, opening, moved)
        starts.append(moved)
        cancellations.append([t for t in jobs if lanes[t["lane"]]["receiver"] == gate])
    total = sum(starts[-1])
    rows = []
    for i, d in enumerate(work):
        fixed = starts[-1].copy()
        for job in cancellations[i]:
            fixed[job["lane"]] -= job["kg"]
        moved = starts[i].copy()
        rejoined = None
        for j in range(i, len(work)):
            before = moved.copy()
            block = gate if j == i else None
            jobs = shifts.bookings(work[j], days, p, lanes, moved, due[j], count, block)
            intake_book.audit(work[j], days, True, block, p, lanes, jobs, before, moved)
            # Each morning starts with free equipment and empty appointment books. Once every lane
            # has exactly the original balance, the rest of this deterministic schedule repeats.
            if moved == starts[j + 1]:
                rejoined = work[j]
                moved = starts[-1]
                break
        revised, kept = sum(moved), sum(fixed)
        rows.append(
            {
                "day": d,
                "rejoined": rejoined,
                "cancelled_trips": len(cancellations[i]),
                "cancel_kg": kept,
                "rebook_kg": revised,
                "lost_kg": total - revised,
                "rebook_by_origin_kg": outcomes(lanes, moved, count),
                "cancel_by_origin_kg": outcomes(lanes, fixed, count),
            }
        )
    return {
        "open_kg": total,
        "open_by_origin_kg": outcomes(lanes, starts[-1], count),
        "rebook_better": sum(r["rebook_kg"] > r["cancel_kg"] for r in rows),
        "cancel_better": sum(r["rebook_kg"] < r["cancel_kg"] for r in rows),
        "above_open": sum(r["lost_kg"] < 0 for r in rows),
        "rows": rows,
    }


def compare(plan, gate, **changes):
    require("strategy" not in changes, "timing comparison already covers every dispatch rule")
    p = shifts.settings(**changes)
    days = plan["settings"]["days"]
    lanes = shifts.routes(plan, p)
    require(
        isinstance(gate, str) and any(r["receiver"] == gate for r in lanes), "choose a receiver with assigned kg"
    )
    settings = {k: v for k, v in p.items() if k != "strategy"}
    work = shifts.calendar(days, p)
    cases = {
        rule: timeline(days, dict(p, strategy=rule), lanes, len(plan["origins"]), gate)
        for rule in shifts.CHOICES["strategy"]
    }
    return {
        "gate": gate,
        "open_days": work,
        "strategies": cases,
        "origins": plan["origins"],
        "interruption": plan["settings"],
        "withheld": sorted(k for k, r in plan["receivers"].items() if r["excluded"]),
        "settings": settings,
        "hold": 0,
        **shifts.CLAIMS,
    }
