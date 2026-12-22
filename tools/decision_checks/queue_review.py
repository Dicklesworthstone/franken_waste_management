"""Run a P02 queue privately and relate a separate Texas review to its existing tasks."""
from hashlib import sha256
import json
import subprocess

import contradictions as audit
from ghgrp import Refusal, verified
from site_index import write_new
import texas
import texas_review as reader


def scenario_queue(source, raw):
    """Fill only source identities and evidence. All economics must come from the caller."""
    spec = audit.parse(raw)
    if (not isinstance(spec, dict) or set(spec) != {"digest_sha256", "source_tasks", "other_tasks"}
            or not isinstance(spec["other_tasks"], list) or not isinstance(spec["source_tasks"], dict)):
        raise ValueError("invalid P02 scenario")
    reader.require(spec["digest_sha256"], source["digest_sha256"], "scenario sources")
    assumptions = spec["source_tasks"]
    if assumptions.keys() != {f["id"] for f in source["findings"]}:
        raise ValueError("scenario must name each P02 source task exactly once")
    items = []
    for finding in source["findings"]:
        item = assumptions[finding["id"]]
        fields = ("id", "sites", "kind", "resolver")
        if (not isinstance(item, dict) or not isinstance(item.get("task"), dict)
                or any(k in item["task"] for k in fields)):
            raise ValueError("scenario cannot supply source facts")
        task = dict(item["task"], **{k: finding[k] for k in fields})
        items.append(dict(item, task=task))
    return json.dumps(items + spec["other_tasks"], sort_keys=True, separators=(",", ":")).encode() + b"\n"


def rank(source, queue, *, directory, binary, scenario):
    """Give the native ranker an exclusive copy. Retain its stdout without reserialization."""
    if scenario is not None:
        if queue is not None:
            raise ValueError("provide one queue input")
        queue = scenario_queue(source, scenario)
    audit.queue_items(queue)
    try:
        directory.mkdir(mode=0o700)
        submitted = directory / "queue.json"
        write_new(queue, submitted)
    except OSError as exc:
        raise Refusal(531, 8, "cannot create a new private queue directory",
                      "Choose an unused --rank-in path under a writable private directory.") from exc
    try:
        proc = subprocess.run([binary, "twin-tasks", "--queue", submitted], timeout=30,
                              stdin=subprocess.DEVNULL, capture_output=True, check=False)
    except OSError as exc:
        raise Refusal(253, 5, "cannot start the native mirror",
                      "Pass --mirror-binary PATH to an installed fwaste-mirror and a fresh --rank-in.") from exc
    except subprocess.TimeoutExpired as exc:
        raise Refusal(531, 8, "native task ranking timed out",
                      "Check the mirror and retry with a fresh --rank-in directory.") from exc
    if proc.returncode:
        raise Refusal(531, 8, f"native task ranking failed with exit {proc.returncode}",
                      "Check the queue with fwaste-mirror twin-tasks, then retry in a new directory.")
    # A partial or filtered result must never become the retained ranked file.
    checked = audit.audit_queue(source["findings"], queue, proc.stdout)
    try:
        verified(submitted, checked["queue_sha256"], audit.LIMIT)
        write_new(proc.stdout, directory / "ranked.json")
    except (Refusal, OSError) as exc:
        raise Refusal(531, 8, "cannot retain the original queue and checked ranking",
                      "Check the private directory and retry with a fresh --rank-in.") from exc
    source["queue_origin"] = dict(input="scenario" if scenario is not None else "supplied",
                                  economics_verified=False, execution_authorized=False)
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
            matched.append(dict(rank=row["rank"], tier=row["tier"], id=task["id"], kind=task["kind"],
                                sites=task["sites"], review_sites=shared, market_id=item["market_id"],
                                decision_impact=item["decision_impact"],
                                deadline=task.get("deadline"), next_state_release=item.get("next_state_release"),
                                resolver=task["resolver"], affected_decisions=item["affected_decisions"],
                                latent_id=item["latent_id"]))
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


def annotate(sites, ranked, *, reviews, stress_pct, method, costs=None, saved=None, milliseconds=100):
    """The queue is already verified. A failed search withdraws the entire optional choice."""
    raw = verified(texas.SOURCE, texas.DIGEST, 2 << 20)
    joined = {}
    total, mandatory, pool = reader.read_join(raw, sites=joined)
    if type(milliseconds) is not int or not 0 <= milliseconds <= 100:
        raise ValueError("invalid search deadline")
    population = {state: sorted(k for k, site in sites.items() if site["state"] == state)
                  for state in ("TX", "CA")}
    reference = audit.ca.saved(audit.P02, audit.P02_SHA)
    for state, ids in population.items():
        reader.require(ids, sorted(r["facility_id"] for r in reference if r["state"] == state),
                       f"{state} reporter population")
    if not set(joined).issubset(population["TX"]):
        raise ValueError("Texas review contains a foreign reporter")
    view = dict(cut="20261130T2200Z", measured_on="2024-08-31", source_sha256=texas.DIGEST,
                source_rows=total, mandatory=mandatory, optional=len(pool), population=population,
                unmatched_tx=sorted(set(population["TX"]) - joined.keys()), sites=joined,
                execution_authorized=False, evidence_value_assigned=False, cost_basis="equal_units",
                linked_tasks=links(ranked, {"site:ghgrp-" + k for k in mandatory}))
    if costs is not None:
        amounts = audit.parse(costs)
        if len(costs) > reader.REPORT_LIMIT or not isinstance(amounts, dict):
            raise ValueError("expected optional review costs by facility")
        prices = {k: audit.decimal(v) for k, v in amounts.items()}
        view.update(cost_basis="supplied_usd", costs_sha256=sha256(costs).hexdigest())
        if prices.keys() != pool.keys() or len(set(prices.values())) != 1 or min(prices.values()) < 0:
            return dict(view, unavailable="one common exact cost required for all optional reviews")
        view["common_cost_usd"] = amounts[min(pool)]
    try:
        seconds = milliseconds / 1000
        if saved is None:
            result = texas.comparison(raw, seconds=seconds)
            saved = json.dumps(dict(case="texas", diagnostic_only=True, result=result), sort_keys=True).encode() + b"\n"
        checked = reader.verify(saved, raw, texas.DIGEST, reviews=reviews, stress_pct=stress_pct,
                                method=method, seconds=seconds)
    except TimeoutError as exc:
        return dict(view, unavailable=str(exc))
    except ValueError as exc:
        raise Refusal(531, 8, "Texas comparison or cover does not match the pinned join",
                      "Rebuild with check.py texas or omit --texas-report to recompute it.") from exc
    detail = checked.pop("review")
    reader.require(detail.pop("sites"), joined, "Texas site details")
    detail["new_pairs_by_site"] = marginal_reach(detail)
    keys = mandatory + detail["selected"]
    view.update(checked, review=detail, comparison_sha256=sha256(saved).hexdigest(),
                linked_tasks=links(ranked, {"site:ghgrp-" + k for k in keys}))
    return view
