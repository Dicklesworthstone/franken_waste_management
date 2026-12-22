"""Compare the mathematics executed by offline Chrome with the integer and rational CLI results."""

import sys
from collections import Counter
from hashlib import sha256
from itertools import combinations, islice, product
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import capacity_review
import intake
import intake_flow
from us_assets import canonical, require


def batches(stream, size):
    it = iter(stream)
    while block := list(islice(it, size)):
        yield block


def equal(a, b, context):
    # Python's ordinary equality would accept True for 1, or a floating kg count for an integer.
    require(canonical(a) == canonical(b), "browser disagrees with CLI for " + context)


def compare_selections(page, data, full):
    keys = sorted(data["texas"]["optional"])
    counts = Counter()
    fingerprint = sha256()
    for n in (1, 2, 3):
        lists = combinations(keys, n)
        if not full:
            lists = islice(lists, 32)
        for group in batches(lists, 180):
            results = page.evaluate("lists=>lists.map(ids=>CapacityStudy.score(ids))", group)
            for ids, actual in zip(group, results, strict=True):
                expected = capacity_review.evaluate(data, ids)["tests"]
                equal(actual, expected, "review " + ",".join(ids))
                fingerprint.update(canonical(actual))
                counts[str(n)] += 1
    if full:
        require(counts == {"1": 52, "2": 1326, "3": 22100}, "incomplete set of lists")
    return {"lists": counts, "lists_sha256": fingerprint.hexdigest()}


def interruption_settings(full):
    for r in (25, 50, 100, 150):
        settings = product((7, 30, 90, 365), (25, 50, 100), (10, 25, 50, 100)) if full else [(30, 100, 25)]
        for days, loss, surge in settings:
            yield intake_flow.settings(radius=r, days=days, loss=loss, surge=surge)


def compare_surveys(page, data, full):
    fingerprint = sha256()
    count = rows = 0
    for cfg in interruption_settings(full):
        expected = intake.sweep(data, **cfg)
        # Keep the large nested row array out of the browser protocol's per-object encoding.
        encoded = page.evaluate("cfg=>JSON.stringify(IntakeStudy.sweep(cfg))", cfg)
        actual = intake.src.debris.decode_json(encoded.encode(), "browser sweep")
        equal(actual, expected, "national comparison " + str(cfg))
        fingerprint.update(canonical(actual))
        count += 1
        rows += len(actual["rows"])
    require(count == (192 if full else 4) and rows == count * 1746, "incomplete national comparison")
    return {"settings": count, "mode_cases": rows * 3, "sweep_sha256": fingerprint.hexdigest()}


def compare_plans(page, data, full):
    counts = Counter()
    fingerprint = sha256()
    for origin_batch in batches(intake.cases(data), 48):
        jobs = [
            (ids, intake_flow.settings(mode=mode, priority=priority))
            for ids in origin_batch
            for mode in intake_flow.MODES
            for priority in (intake_flow.POLICIES if len(ids) == 2 else ["proportional"])
        ]
        raw = page.evaluate(
            "jobs=>JSON.stringify(jobs.map(([ids,cfg])=>IntakeStudy.calculate(ids,cfg,[])))", jobs
        )
        results = intake.src.debris.decode_json(raw.encode(), "browser assignment")
        for (ids, cfg), result in zip(jobs, results, strict=True):
            equal(result, intake_flow.compare(data, ids, **cfg), "assignment " + ",".join(ids) + " " + str(cfg))
            fingerprint.update(canonical(result))
            counts["plans"] += 1
            counts["steps"] += len(result["steps"])
            counts["exchanges"] += sum(s["reassign_to"] is not None for s in result["steps"])
        if not full:
            break
    if full:
        require(counts["plans"] == 3 * (916 + 830 * 3), "incomplete plan comparison")
    return {"counts": counts, "plans_sha256": fingerprint.hexdigest()}


def check_grid(page, data, ids, cfg, removed):
    expected = []
    for radius, surge in product(intake_flow.RADII, intake_flow.SURGES):
        keep = sorted(set(removed) & intake_flow.group(data, ids, radius).keys())
        plan = intake_flow.compare(data, ids, excluded=keep, **dict(cfg, radius=radius, surge=surge))
        gap = plan["tests"][cfg["mode"]]["missed_kg"]
        worst = gap + max((r["loss_if_removed_kg"] for r in plan["receivers"].values()), default=0)
        expected.append({"radius": radius, "surge": surge, "gap": gap, "worst": worst})
    equal(page.evaluate("IntakeStudy.grid()"), expected, "radius and surge assumptions")
    return len(expected)
