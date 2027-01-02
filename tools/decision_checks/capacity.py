"""Inspect a private capacity study from the verified atlas, or reproduce it from retained inputs."""

import argparse
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import atlas_reader
import atlas_release as atlas
import capacity_data as studies
import capacity_review as review
import contradictions
import intake
import intake_fleets as fleets
import intake_flow as flow
import intake_shifts as shifts
import intake_timing
import queue_review
from us_assets import payload, require, src

WORKSPACE = Path(__file__).resolve().parents[2]


def read_task_file(path):
    require(path.is_file() and not path.is_symlink(), "expected a regular local task file")
    with path.open("rb") as f:
        data = f.read(contradictions.LIMIT + 1)
    require(len(data) <= contradictions.LIMIT, "oversized task input")
    return data


def link_tasks(data, selection, queue, report):
    checked = contradictions.audit_queue(data["inventory"]["findings"], queue, report)
    ranked = contradictions.parse(report)["result"]["tasks"]
    ids = set(selection) | set(data["texas"]["checked"]["mandatory"])
    links = queue_review.links(ranked, {"site:ghgrp-" + k for k in ids})
    return dict(**checked, links=links, economics_verified=False, ranking_changed=False)


def query(opts, data):
    national, state = (data[k] for k in studies.NAMES)
    if opts.action == "check":
        return {
            "summary": national["summary"],
            "findings": len(state["inventory"]["findings"]),
            "reporters": len(state["sites"]),
            "texas": state["texas"]["checked"],
            "california": state["california"]["conditional_airspace"],
        }
    if opts.action == "site":
        k = opts.id
        if k not in national["sites"]:
            raise payload.Refusal(
                253, 5, "unknown municipal reporter", "Use the numeric HH ID on the 2023 filing."
            )
        record = national["sites"][k]
        card = state["sites"].get(k)
        match = None
        if card:
            match = state["texas" if card["state"] == "TX" else "california"]["sites"].get(k)
        return {
            "id": k,
            "federal": record,
            "p02": card,
            "linked": match,
            "findings": [f for f in state["inventory"]["findings"] if f["facility_id"] == k],
        }
    if opts.action == "review":
        require(bool(opts.queue) == bool(opts.report), "supply both queue and unfiltered report")
        checked = review.evaluate(state, opts.ids)
        result = dict(
            **checked,
            mandatory=state["texas"]["checked"]["mandatory"],
            equal_cost_review_only=True,
            ranking_changed=False,
        )
        if opts.queue:
            result["queue"] = link_tasks(state, opts.ids, read_task_file(opts.queue), read_task_file(opts.report))
        return result
    if opts.action == "rate":
        site = state["texas"]["sites"].get(opts.id)
        require(site and "experiments" in site, "choose an optional Texas reporter with one counted permit")
        return {
            "id": opts.id,
            "original": site["records"],
            "assumed_lb_cy": opts.rate,
            "alternative": site["experiments"][str(opts.rate)],
            "original_preserved": True,
            "revised_recommendation": None,
        }
    if opts.action == "history":
        return national["retrospective"]
    if opts.action == "fleets":
        results = fleets.sweep(national)
        if not opts.all:
            cases = results.pop("rows")
            results["largest_origin_loss"] = min(
                (r for r in cases if r["loss_kg"]), key=lambda r: (-r["loss_kg"], r["origins"]), default=None
            )
        return results
    cfg = {k: getattr(opts, k) for k in flow.DEFAULT if hasattr(opts, k)}
    if opts.action == "interrupt":
        return flow.compare(national, opts.ids, excluded=opts.exclude, **cfg)
    if opts.action in ("shifts", "timing"):
        plan = flow.compare(national, opts.ids, excluded=opts.exclude, **cfg)
        controls = {k: getattr(opts, k) for k in shifts.CHOICES if hasattr(opts, k)}
        if opts.action == "timing":
            return intake_timing.compare(plan, opts.gate, **controls)
        return shifts.schedule(
            plan,
            day=opts.day,
            closed=opts.closed,
            lost_day=opts.lost_day,
            hold=opts.hold,
            response=opts.response,
            ledger=opts.ledger,
            **controls,
        )
    sweep = intake.sweep(national, **cfg)
    if not opts.all:
        rows = sweep.pop("rows")
        for mode in flow.MODES:
            hits = [r for r in rows if r[mode][0] == r[mode][1] > 0]
            sweep["totals"]["pairs"][mode]["largest_false_fit"] = min(
                hits, key=lambda r: (-r[mode][0], r["origins"]), default=None
            )
    return sweep


def retained_request(opts):
    if not opts.reader or not opts.expect or opts.replay:
        raise payload.Refusal(
            531, 8, "retained studies need both pins and cannot replay raw inputs",
            "Supply --reader and --expect from the independent installation record. Omit --replay.",
        )
    # Only parsed question fields travel to the approved interpreter. Preserve
    # exact UTF-8 queue bytes without giving that process a caller-supplied path.
    local = {"reader", "expect", "receipt", "replay", "queue", "report"}
    options = {k: v for k, v in vars(opts).items() if k not in local}
    tasks = None
    if opts.action == "review":
        require(bool(opts.queue) == bool(opts.report), "supply both queue and unfiltered report")
        if opts.queue:
            tasks = [read_task_file(path).decode("utf-8") for path in (opts.queue, opts.report)]
    return {"options": options, "tasks": tasks}


def retained(opts, workspace):
    request = retained_request(opts)
    opened = atlas_reader.reopen(workspace, opts.reader, opts.expect, opts.receipt, capacity=request)
    if request["tasks"] is not None and retained_request(opts)["tasks"] != request["tasks"]:
        raise payload.Refusal(
            530, 8, "queue or report changed during the review",
            "Keep the original queue and its unfiltered report together. Check both again.",
        )
    return {
        **{k: opened[k] for k in ("release", "reader", "edition", "selection", "python", "views", "result")},
        "study_pins": {name: opened["views"][name] for name in studies.NAMES},
        "installed": opts.receipt is None,
        "replayed": False,
    }


def installed(opts, workspace):
    with atlas_reader.reading(workspace, opts.receipt, current=True) as (root, saved):
        selected = atlas.verify(root, saved["release"])
        atlas.match_receipt(workspace, saved, selected)
        views, release = selected["views"], selected["release"]
        folder = root / "releases" / release
        if opts.replay:
            data = studies.replay(folder, views, max(v["known_from"] for v in views.values()))
            if set(studies.NAMES) & views.keys():
                studies.validate(data, views)
        else:
            data = studies.read(folder, views)
        result = query(opts, data)
    return {
        "release": release,
        "study_pins": {k: studies.pin(v) for k, v in data.items()},
        "replayed": opts.replay,
        "installed": set(studies.NAMES) <= views.keys(),
        "result": result,
    }


def run(opts, workspace=WORKSPACE):
    answer = retained if opts.reader is not None or opts.expect is not None else installed
    return {
        **answer(opts, workspace),
        "decision_grade": False,
        "export_authorized": False,
        "ranking_changed": False,
        "observed_transfers": False,
        "spare_capacity_claim": False,
        "road_access_claim": False,
    }


def options(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--receipt", type=Path, help="separately saved installation receipt for this checkout")
    parser.add_argument("--reader", help="full approved local Git commit for a saved edition")
    parser.add_argument("--expect", help="release SHA-256 recorded independently for that --reader")
    parser.add_argument(
        "--replay",
        action="store_true",
        help="rebuild from the archived inputs and compare with installed studies",
    )
    commands = parser.add_subparsers(dest="action", required=True)
    commands.add_parser("check", help="inspect the scope and the four published stress comparisons")
    commands.add_parser("history", help="tabulate the next filing for every 2010–22 baseline")
    commands.add_parser("fleets", help="compare 16 and 32 trucks on the fixed national cases").add_argument(
        "--all", action="store_true", help="include all individual origin results"
    )
    commands.add_parser("site", help="trace one municipal filing ID and any P02 evidence").add_argument("id")
    picks = commands.add_parser("review", help="follow a fixed list of one to three equal-cost Texas reviews")
    picks.add_argument("ids", nargs="+")
    picks.add_argument("--queue", type=Path)
    picks.add_argument("--report", type=Path)
    rate = commands.add_parser(
        "rate", help="stress one state conversion while leaving the review ranking untouched"
    )
    rate.add_argument("id")
    rate.add_argument(
        "--rate", type=int, choices=review.RATES, required=True, help="hypothetical lb per cubic yard"
    )
    single = commands.add_parser("interrupt", help="interrupt one or two 2023 reporters and inspect every kg")
    book = commands.add_parser("shifts", help="schedule the fixed assignments in whole truck trips")
    timing = commands.add_parser("timing", help="compare every one-day closure at an assigned receiver")
    timing.add_argument("--gate", required=True, help="assigned receiver to close for one day")
    for sub in (single, book, timing):
        sub.add_argument("ids", nargs="+")
        sub.add_argument(
            "--exclude", default=[], action="append", help="withhold one nearby receiver, repeatable"
        )
    for sub in (book, timing):
        for key, values in shifts.CHOICES.items():
            if sub is timing and key == "strategy":
                continue
            sub.add_argument(
                "--" + key.replace("_", "-"), choices=values, type=type(values[0]), default=shifts.DEFAULT[key]
            )
    book.add_argument("--day", type=int, default=1, help="show every trip for this day")
    book.add_argument(
        "--ledger", action="store_true", help="include every trip on every day for a private local audit"
    )
    book.add_argument("--closed", help="close one assigned receiver for one scheduled shift")
    book.add_argument("--lost-day", type=int, help="day when the receiver closes")
    book.add_argument(
        "--response",
        choices=("rebook", "cancel"),
        default="rebook",
        help="rebook around a closure or only cancel its affected trips",
    )
    book.add_argument("--hold", type=int, default=0, help="protect the appointments of this smaller fleet")
    survey = commands.add_parser("sweep", help="run every single origin and every pair within 50 km")
    survey.add_argument(
        "--all",
        action="store_true",
        help="include all scenarios, with missed, double-counted and worst missed kg",
    )
    for sub in (single, survey, book, timing):
        for k, choices in flow.rules().items():
            if sub is survey and k in ("mode", "priority"):
                continue
            sub.add_argument("--" + k, choices=choices, type=type(choices[0]), default=flow.DEFAULT[k])
    return parser.parse_args(argv)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(lambda: run(options()))))
