"""A fixed national comparison. Keep both origins visible when a larger fleet increases total work."""

import intake
import intake_flow
import intake_shifts as shifts
from us_assets import require

VARIANTS = {
    "base": {"trucks": 16, "hold": 0},
    "fresh": {"trucks": 32, "hold": 0},
    "protected": {"trucks": 32, "hold": 16},
}


def result(book):
    delivery = [sum(r["delivered_kg"] for r in book["lanes"] if r["origin"] == i) for i in (0, 1)]
    return {
        "by_origin_kg": delivery,
        **{
            k: book["summary"][k]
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


def harm(a, b):
    return max(0, *(x - y for x, y in zip(a["by_origin_kg"], b["by_origin_kg"], strict=True)))


def compare(data, ids):
    plan = intake_flow.compare(data, ids)
    test = plan["tests"][intake_flow.DEFAULT["mode"]]
    runs = {key: result(shifts.schedule(plan, **args)) for key, args in VARIANTS.items()}
    a, b, c = (runs[k] for k in VARIANTS)
    require(
        not harm(a, c) and all(sum(t["by_origin_kg"]) == t["delivered_kg"] for t in runs.values()),
        "lost an origin or a protected commitment",
    )
    return {
        "origins": list(ids),
        "assigned_kg": test["moved_kg"],
        "demand_kg": test["cuts_kg"]["demand"],
        "loss_kg": harm(a, b),
        **runs,
    }


def summary(rows):
    def totals(batch):
        def gap(r, k, earlier):
            return r[k]["delivered_kg"] - r[earlier]["delivered_kg"]

        def count(fn):
            return sum(1 for r in batch if fn(r))

        stats = {
            "cases": len(batch),
            "some_assigned": count(lambda r: r["assigned_kg"] > 0),
            "all_assigned": count(lambda r: r["demand_kg"] == r["assigned_kg"]),
            "loses_service": count(lambda r: r["loss_kg"] > 0),
            "loses_despite_gain": count(lambda r: r["loss_kg"] and gap(r, "fresh", "base") > 0),
            "protect_more": count(lambda r: gap(r, "protected", "fresh") > 0),
            "protect_less": count(lambda r: gap(r, "protected", "fresh") < 0),
            "protect_tie": count(lambda r: gap(r, "protected", "fresh") == 0),
        }

        def variant(k):
            return {
                "all_displaced": count(lambda r: r[k]["total_gap_kg"] == 0),
                "all_assigned_positive": count(lambda r: r["assigned_kg"] > 0 and r[k]["pending_kg"] == 0),
                "provable_shortfall": count(lambda r: r[k]["unavoidable_kg"] > 0),
                "unsettled": count(lambda r: r[k]["pending_kg"] > 0 and r[k]["unavoidable_kg"] == 0),
                "better": count(lambda r: gap(r, k, "base") > 0),
                "worse": count(lambda r: gap(r, k, "base") < 0),
            }

        stats.update({k: variant(k) for k in VARIANTS})
        return stats

    return {
        label: totals([r for r in rows if len(r["origins"]) == n]) for n, label in [(1, "singles"), (2, "pairs")]
    }


def sweep(data):
    rows = [compare(data, keys) for keys in intake.cases(data)]
    stats = summary(rows)
    require(
        stats["singles"]["cases"] == data["summary"]["status"]["active"]
        and stats["pairs"]["cases"] == data["summary"]["pairs"],
        "incomplete truck study",
    )
    return {
        "scenarios": VARIANTS,
        "interruption": intake_flow.DEFAULT,
        "fleet": shifts.DEFAULT,
        "totals": stats,
        "rows": rows,
        **shifts.CLAIMS,
    }
