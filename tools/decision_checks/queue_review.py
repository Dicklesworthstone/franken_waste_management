"""Run a P02 queue privately and relate a separate Texas review to its existing tasks."""

import json
import subprocess
from hashlib import sha256
from math import ceil, floor

import contradictions as audit
import e124
import measurement
import texas
import texas_review as reader
from ghgrp import Refusal, verified
from site_index import write_new


def lifetime_measurement(profile, quote, task_id, error_years, *, queue=None, scenario=None, cut=None):
    """Price one prospective observation from the same profile and checked simulation quote."""
    if (
        type(error_years) is not int
        or error_years not in range(7)
        or not isinstance(task_id, str)
        or not task_id.strip()
    ):
        raise ValueError("supply a task ID, a simulation quote and a whole-year error from zero through six")
    if not quote:
        raise e124.QuoteMismatch("missing simulation quote for the lifetime measurement")
    if queue is not None and scenario is not None:
        raise ValueError("supply one queue or scenario")
    table, _, _, lives, low, high, _ = e124.valuation(profile, quote)
    as_of = e124.document(quote)["as_of"]
    if as_of[:10] > audit.MIRROR_DATE:
        raise e124.QuoteMismatch("quote postdates the mirror simulation cut")
    if cut is not None and as_of > cut:
        raise Refusal(253, 5, "the lifetime quote was not yet available at this cut",
                      f"Supply an earlier quote or use --as-of {as_of} or later.")
    observation = table["bounded_error"][str(error_years)]
    lo, hi = observation["reduction_cents"]
    result = {
        "task_id": task_id,
        "profile": table["profile"],
        "profile_sha256": table["profile_sha256"],
        "quote_sha256": table["quote_sha256"],
        "quote_as_of": as_of,
        "error_years": error_years,
        "integer_life_only": True,
        "no_information_cents": table["no_information_cents"],
        "residual_regret_cents": observation["regret_cents"],
        "max_fee_cents": observation["max_fee_cents"],
        "value": {"kind": "regret_reduction", "lo_usd": e124.money(lo), "hi_usd": e124.money(hi)},
        "lambda_certified": False,
        "execution_authorized": False,
        "waste_acceptance_determination": False,
        "action": None,
    }
    if queue is not None or scenario is not None:
        original = measurement.cell_regret(low[lives[0]], high[lives[-1]])
        residual, _ = measurement.bounded_lifetime_loss(low, high, error_years)
        result["stated_cost_check"] = stated_cost_check(queue, scenario, result, original - residual)
    return result


def stated_cost_check(queue, scenario, price, reduction):
    """Compare only the named task's stated range, without changing its gross rank input."""
    try:
        if scenario is not None:
            tasks = audit.parse(scenario)["other_tasks"]
        else:
            tasks = audit.parse(queue)
        task = bind_measurement(tasks, price, fill=scenario is not None)
        lo, hi = (audit.decimal(task[k]) for k in ("cost_lo_usd", "cost_hi_usd"))
        if not 0 <= lo <= hi or type(task["delay_days"]) is not int or not 0 <= task["delay_days"] < 2**32:
            raise ValueError("invalid cost interval or delay")
    except Refusal:
        raise
    except (KeyError, TypeError, ValueError) as exc:
        raise Refusal(
            531,
            8,
            "malformed queue or cost range for lifetime measurement",
            "Check the original queue or scenario, unique keys, nonnegative cost bounds and delay in days.",
        ) from exc
    # Keep both calculations exact until after subtraction. At equality the
    # original information is just as good. No dollar cost is imputed to a day.
    return {
        "cost_lo_usd": task["cost_lo_usd"],
        "cost_hi_usd": task["cost_hi_usd"],
        "delay_days": task["delay_days"],
        "net_reduction_cents": [floor(100 * (reduction - hi)), ceil(100 * (reduction - lo))],
        "strict_improvement_at_low_cost": reduction > lo,
        "strict_improvement_at_high_cost": reduction > hi,
        "cost_completeness_verified": False,
        "purchase_authorized": False,
    }


def bind_measurement(items, measurement, *, fill=False):
    """Only a new scenario may omit the value. Never rewrite a competing or already priced task."""
    if not isinstance(items, list) or not items:
        raise Refusal(
            531,
            8,
            "empty or malformed acceptance queue",
            "Check the original task list and the lifetime measurement ID.",
        )
    key = measurement["task_id"]
    matches = [
        item
        for item in items
        if isinstance(item, dict) and isinstance(item.get("task"), dict) and item["task"].get("id") == key
    ]
    if (
        len(matches) != 1
        or key.startswith("task:p02-")
        or matches[0].get("decision_impact") != "liability_or_acceptance"
        or not matches[0].get("affected_decisions")
    ):
        raise Refusal(
            531,
            8,
            "the lifetime measurement must identify a single active acceptance task",
            "Check the task ID, affected decisions and decision impact. Keep P02 findings separate.",
        )
    task = matches[0]["task"]
    if fill and "value" not in task:
        task["value"] = measurement["value"]
    if task.get("value") != measurement["value"]:
        raise Refusal(
            531,
            8,
            "queue task value differs from the checked lifetime loss bounds",
            "Compare the profile, quote and error bound. Use the exact regret interval in dollars.",
        )
    return task


def scenario_queue(source, raw, *, measurement=None):
    """Fill only source identities and evidence. All economics must come from the caller."""
    spec = audit.parse(raw)
    if (
        not isinstance(spec, dict)
        or set(spec) != {"digest_sha256", "source_tasks", "other_tasks"}
        or not isinstance(spec["other_tasks"], list)
        or not isinstance(spec["source_tasks"], dict)
    ):
        raise ValueError("invalid P02 scenario")
    if spec["digest_sha256"] != source["digest_sha256"]:
        raise Refusal(
            530,
            8,
            "scenario does not match the source digests",
            "Compare all five input digests with check.py contradictions and revisit the assumptions.",
        )
    assumptions = spec["source_tasks"]
    if assumptions.keys() != {f["id"] for f in source["findings"]}:
        raise ValueError("scenario must name each P02 source task exactly once")
    items = []
    for finding in source["findings"]:
        item = assumptions[finding["id"]]
        fields = ("id", "sites", "kind", "resolver")
        if (
            not isinstance(item, dict)
            or not isinstance(item.get("task"), dict)
            or any(k in item["task"] for k in fields)
        ):
            raise ValueError("scenario cannot supply source facts")
        task = dict(item["task"], **{k: finding[k] for k in fields})
        items.append(dict(item, task=task))
    if measurement is not None:
        bind_measurement(spec["other_tasks"], measurement, fill=True)
    return json.dumps(items + spec["other_tasks"], sort_keys=True, separators=(",", ":")).encode() + b"\n"


def rank(source, queue, *, directory, binary, scenario, measurement=None):
    """Give the native ranker an exclusive copy. Retain its stdout without reserialization."""
    if scenario is not None:
        if queue is not None:
            raise ValueError("provide one queue input")
        queue = scenario_queue(source, scenario, measurement=measurement)
    audit.queue_items(queue)
    try:
        directory.mkdir(mode=0o700)
        submitted = directory / "queue.json"
        write_new(queue, submitted)
    except OSError as exc:
        raise Refusal(
            531,
            8,
            "cannot create a new private queue directory",
            "Choose an unused --rank-in path under a writable private directory.",
        ) from exc
    try:
        proc = subprocess.run(
            [binary, "twin-tasks", "--queue", submitted],
            timeout=30,
            stdin=subprocess.DEVNULL,
            capture_output=True,
            check=False,
        )
    except OSError as exc:
        raise Refusal(
            253,
            5,
            "cannot start the native mirror",
            "Pass --mirror-binary PATH to an installed fwaste-mirror and a fresh --rank-in.",
        ) from exc
    except subprocess.TimeoutExpired as exc:
        raise Refusal(
            531, 8, "native task ranking timed out", "Check the mirror and retry with a fresh --rank-in directory."
        ) from exc
    if proc.returncode:
        raise Refusal(
            531,
            8,
            f"native task ranking failed with exit {proc.returncode}",
            "Check the queue with fwaste-mirror twin-tasks, then retry in a new directory.",
        )
    # A partial or filtered result must never become the retained ranked file.
    checked = audit.audit_queue(source["findings"], queue, proc.stdout)
    try:
        verified(submitted, checked["queue_sha256"], audit.LIMIT)
        write_new(proc.stdout, directory / "ranked.json")
    except (Refusal, OSError) as exc:
        raise Refusal(
            531,
            8,
            "cannot retain the original queue and checked ranking",
            "Check the private directory and retry with a fresh --rank-in.",
        ) from exc
    source["queue_origin"] = {
        "input": "scenario" if scenario is not None else "supplied",
        "economics_verified": False,
        "execution_authorized": False,
    }
    if scenario is not None:
        source["queue_origin"]["scenario_sha256"] = sha256(scenario).hexdigest()
    return checked, proc.stdout


def links(ranked, sites):
    """Keep one reference per original task, even when a task touches several reviewed sites."""
    matched = []
    for row in ranked:
        item = row["item"]
        task = item["task"]
        shared = sorted(sites.intersection(task["sites"]))
        if shared:
            matched.append(
                {
                    "rank": row["rank"],
                    "tier": row["tier"],
                    "id": task["id"],
                    "kind": task["kind"],
                    "sites": task["sites"],
                    "review_sites": shared,
                    "market_id": item["market_id"],
                    "decision_impact": item["decision_impact"],
                    "deadline": task.get("deadline"),
                    "next_state_release": item.get("next_state_release"),
                    "resolver": task["resolver"],
                    "affected_decisions": item["affected_decisions"],
                    "latent_id": item["latent_id"],
                }
            )
    return matched


def marginal_reach(detail):
    """Assign a pair to the first selected endpoint only, in the original choice order."""
    pending = {frozenset((row["higher_state"], row["higher_federal"])) for row in detail["reached"]}
    if any(len(edge) != 2 for edge in pending) or len(set(detail["selected"])) != len(detail["selected"]):
        raise ValueError("repeated Texas review site")
    result = {}
    for key in detail["selected"]:
        hit = {edge for edge in pending if key in edge}
        result[key] = len(hit)
        pending -= hit
    if pending or sum(result.values()) != len(detail["reached"]):
        raise ValueError("incomplete or repeated Texas review pair")
    return result


def annotate(sites, ranked, *, reviews, stress_pct, method, costs=None, saved=None, milliseconds=100, proposed=()):
    """The queue is already verified. A failed search withdraws the entire optional choice."""
    raw = verified(texas.SOURCE, texas.DIGEST, 2 << 20)
    joined = {}
    total, mandatory, pool = reader.read_join(raw, sites=joined)
    if type(milliseconds) is not int or not 0 <= milliseconds <= 100:
        raise ValueError("invalid search deadline")
    population = {state: sorted(k for k, site in sites.items() if site["state"] == state) for state in ("TX", "CA")}
    reference = audit.ca.saved(audit.P02, audit.P02_SHA)
    for state, ids in population.items():
        reader.require(
            ids, sorted(r["facility_id"] for r in reference if r["state"] == state), f"{state} reporter population"
        )
    if not set(joined).issubset(population["TX"]):
        raise ValueError("Texas review contains a foreign reporter")
    view = {
        "cut": "20261130T2200Z",
        "measured_on": "2024-08-31",
        "source_sha256": texas.DIGEST,
        "source_rows": total,
        "mandatory": mandatory,
        "optional": len(pool),
        "population": population,
        "unmatched_tx": sorted(set(population["TX"]) - joined.keys()),
        "sites": joined,
        "request": {"reviews": reviews, "stress_pct": stress_pct, "method": method, "limit_ms": milliseconds},
        "execution_authorized": False,
        "evidence_value_assigned": False,
        "economics_verified": False,
        "cost_basis": "equal_units",
        "linked_tasks": links(ranked, {"site:ghgrp-" + k for k in mandatory}),
    }
    if proposed:
        view["request"]["compare_sites"] = sorted(proposed)
    if costs is not None:
        amounts = audit.parse(costs)
        if len(costs) > reader.REPORT_LIMIT or not isinstance(amounts, dict):
            raise ValueError("expected optional review costs by facility")
        try:
            prices = {k: audit.decimal(v) for k, v in amounts.items()}
        except ValueError as exc:
            raise Refusal(
                531,
                8,
                "invalid optional review cost",
                "Use exact nonnegative USD decimal strings for all optional Texas facility IDs.",
            ) from exc
        view.update(cost_basis="supplied_usd", costs_sha256=sha256(costs).hexdigest())
        if prices.keys() != pool.keys() or len(set(prices.values())) != 1 or min(prices.values()) < 0:
            view["unavailable"] = "one common exact cost required for all optional reviews"
        else:
            view["common_cost_usd"] = amounts[min(pool)]
    try:
        seconds = milliseconds / 1000
        if "unavailable" in view:
            # Mixed costs rule out a new selection. A submitted comparison
            # still has a source digest and a witness that we can check.
            if saved is not None:
                reader.verify(saved, raw, texas.DIGEST, seconds=seconds)
            return view
        if saved is None:
            result = texas.comparison(raw, seconds=seconds)
            saved = (
                json.dumps({"case": "texas", "diagnostic_only": True, "result": result}, sort_keys=True).encode()
                + b"\n"
            )
        checked = reader.verify(
            saved, raw, texas.DIGEST, reviews=reviews, stress_pct=stress_pct, method=method,
            seconds=seconds, proposed=proposed
        )
    except TimeoutError as exc:
        view.setdefault("unavailable", str(exc))
        return view
    except ValueError as exc:
        raise Refusal(
            531,
            8,
            "Texas comparison or cover does not match the pinned join",
            "Rebuild with check.py texas or omit --texas-report to recompute it.",
        ) from exc
    detail = checked.pop("review")
    reader.require(detail.pop("sites"), joined, "Texas site details")
    detail["new_pairs_by_site"] = marginal_reach(detail)
    if proposed:
        detail["proposal"]["linked_tasks"] = links(ranked, {"site:ghgrp-" + k for k in [*mandatory, *proposed]})
    keys = mandatory + detail["selected"]
    view.update(
        checked,
        review=detail,
        comparison_sha256=sha256(saved).hexdigest(),
        linked_tasks=links(ranked, {"site:ghgrp-" + k for k in keys}),
    )
    return view
