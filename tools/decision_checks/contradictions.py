"""BD-044. Reconcile the P02 negative balances and unit anomaly to actual queue entries."""
import csv
import json
import re
from collections import Counter
from datetime import date
from fractions import Fraction
from hashlib import sha256

import california as ca
import e124
import texas_source as tx
from ghgrp import Refusal, read_sites
from texas_review import require, unique

P02 = tx.STATE.with_name("ghgrp_sites_TX_CA.csv")
P02_SHA = "6900c3cdb2bebdfbdb8600ee6195c37b695d5f7de6fa9e71ca16f1584adc4ee7"
LIMIT = 2 << 20
MIRROR_DATE = "2026-12-02"
KINDS = {"negative_remaining", "unit_as_rate_field", "duplicate_year_disagreement", "capacity_below_cumulative",
         "empty_intersection", "coordinate_defect", "owner_mismatch"}


def negative_balances(sites, reference):
    """Use the federal 2023 year end for every open site, before applying any state join."""
    population = {k: s for k, s in sites.items() if s["state"] in ("TX", "CA")}
    if len(reference) != len(population) or {r["facility_id"] for r in reference} != population.keys():
        raise ValueError("P02 population differs")
    counts, findings, missing = Counter(), {}, {}
    for index, row in enumerate(reference, 2):
        key = row["facility_id"]
        site = population[key]
        cap = Fraction(site["capacity_t"])
        if (any(site[field] != row[field] for field in ("facility_name", "state", "is_open"))
                or cap != Fraction(row["capacity_t"])):
            raise ValueError(f"P02 identity or design capacity differs at {key}")
        if site["is_open"] != "Y":
            continue
        counts[site["state"]] += 1
        last = max((r["year"] for r in site["annual"]), default=None)
        if last != 2023:
            missing[key] = {"last_annual_year": last, "p02_row": index}
            continue
        series = tx.union(key, site)
        if series["quarantine"]:
            raise ValueError(f"disagreeing disposal rows at {key}")
        used = series["observed"][0]
        if round(used, 1) != Fraction(row["cum_total_t"]) or (cap < used) != (Fraction(row["rem_full_t"]) < 0):
            raise ValueError(f"P02 cumulative or sign differs at {key}")
        if cap < used:
            findings[key] = {
                "kind": "negative_remaining",
                "state": site["state"],
                "p02_row": index,
                "design_t": site["capacity_t"],
                "cumulative_t": tx.display(used),
                "signed_remaining_t": tx.display(cap - used),
                "resolver": "Check the 2023 design envelope and disposal series against the permit.",
            }
    return counts, findings, missing


def rate_anomalies(sites, programs, permits, saved):
    """Scan counted permits on the same open A/B Texas cohort as the P02 comparison."""
    links, _ = tx.join(sites, programs, permits)
    report, balances = tx.reconstruct(sites, links)
    tx.compare_saved(report, balances, saved)
    rows = {r["permit"]: (i, r) for i, r in enumerate(permits, 2)}
    result = {}
    for key in sorted(balances):
        for permit in links[key]["counted"]:
            index, row = rows[permit]
            rate = Fraction(row["rate_lb_cy"])
            if rate < 0:
                raise ValueError(f"negative compaction rate at {key}")
            if rate <= 200:
                if key in result:
                    raise ValueError(f"multiple suspect rates at {key}")
                result[key] = {
                    "kind": "unit_as_rate_field",
                    "state": "TX",
                    "permit": permit,
                    "as187_row": index,
                    "reported_lb_per_cy": row["rate_lb_cy"],
                    "resolver": "Confirm the AS-187 compaction field and its units against the filing.",
                }
    return len(balances), result


def inventory(sites):
    reference = ca.saved(P02, P02_SHA)
    counts, negatives, incomplete = negative_balances(sites, reference)
    eligible, rates = rate_anomalies(sites, tx.read_csv(tx.FRS), tx.read_csv(tx.STATE), tx.read_csv(tx.texas.SOURCE))
    if (len(negatives) != 9 or len(rates) != 1
            or any(Fraction(v["reported_lb_per_cy"]) != 70 for v in rates.values())):
        raise ValueError("source inventory differs from the nine negatives and one 70 lb/cy case")
    findings = []
    for group in (negatives, rates):
        for key, evidence in sorted(group.items()):
            task_id = f"task:p02-{evidence['kind']}-{key}"
            findings.append(dict(evidence, id=task_id, sites=["site:ghgrp-"+key],
                                 facility_id=key, name=sites[key]["facility_name"]))
    digests = {P02.name: P02_SHA, ca.EPA.name: ca.EPA_SHA, **{k.name: v for k, v in tx.DIGESTS.items()}}
    return {
        "open_by_state": counts,
        "closed": len(reference) - sum(counts.values()),
        "incomplete": incomplete,
        "compared": sum(counts.values()) - len(incomplete),
        "reporting_year": 2023,
        "rate_cohort": eligible,
        "rate_period": "FY2024",
        "findings": findings,
        "digest_sha256": digests,
    }


def parse(raw):
    def integer(token):
        if token == "-0" or len(token) > 20:
            raise ValueError("invalid queue integer")
        return int(token)

    def reject(_):
        raise ValueError("queue quantities must be decimal strings")

    def check_depth(obj, depth):
        # The deepest response path is result.tasks[].item.task.value.
        # Python's JSON recursion limit differs between interpreter versions.
        if isinstance(obj, (list, dict)):
            if depth >= 8:
                raise ValueError("unexpected nesting in queue input")
            for child in obj.values() if isinstance(obj, dict) else obj:
                check_depth(child, depth+1)

    if len(raw) > LIMIT:
        raise ValueError("queue input exceeds 2 MiB")
    try:
        obj = json.loads(raw.decode("utf-8"), object_pairs_hook=unique, parse_int=integer,
                         parse_float=reject, parse_constant=reject)
    except (json.JSONDecodeError, UnicodeDecodeError, RecursionError) as exc:
        raise ValueError("invalid queue JSON") from exc
    check_depth(obj, 0)
    return obj


def decimal(value):
    if not isinstance(value, str) or not re.fullmatch(r"-?(0|[1-9][0-9]{0,38})(\.[0-9]{1,18})?", value):
        raise ValueError("invalid queue decimal")
    n = int(value.replace(".", ""))
    if not -2**127 <= n < 2**127 or (not n and value.startswith("-")):
        raise ValueError("queue decimal outside the wire range")
    return Fraction(value)


def validate_item(item):
    task = item["task"]
    for row, field in ((item, "next_state_release"), (task, "deadline")):
        if row.get(field) is None:
            row.pop(field, None)  # The mirror omits absent optional dates.
        elif date.fromisoformat(row[field]).isoformat() != row[field]:
            raise ValueError("invalid task date")
    if (item.keys() - {"next_state_release"} != {"task", "market_id", "decision_impact", "affected_decisions",
                                                "latent_id", "market_annual_tons_st"}
            or task.keys() - {"deadline"} != {"id", "kind", "sites", "resolver", "value",
                                               "cost_lo_usd", "cost_hi_usd", "delay_days"}
            or type(task["delay_days"]) is not int or not 0 <= task["delay_days"] < 2**32
            or task["kind"] not in KINDS or not task["sites"]
            or not isinstance(task["sites"], list) or not isinstance(item["affected_decisions"], list)):
        raise ValueError("invalid queue item")
    for text in (task["id"], task["resolver"], item["market_id"], item["latent_id"],
                 *task["sites"], *item["affected_decisions"]):
        if not isinstance(text, str) or not text.strip() or re.search(r"[\ud800-\udfff]", text):
            raise ValueError("invalid task label")


def priority(item):
    """Recompute the ordering before the mirror rounds its reported score to four places."""
    task = item["task"]
    impact = ("none", "market_scarcity_ranking", "capital_or_siting", "liability_or_acceptance").index(
        item["decision_impact"])
    value = task["value"]
    tier, field = {"procurement_priority": (1, "score"), "regret_reduction": (2, "lo_usd"),
                   "net_evsi": (3, "usd")}[value["kind"]]
    if set(value) != ({"kind", field, "hi_usd"} if tier == 2 else {"kind", field}):
        raise ValueError("unexpected value fields")
    amount, cost = decimal(value[field]), decimal(task["cost_hi_usd"])
    if (not 0 <= decimal(task["cost_lo_usd"]) <= cost or decimal(item["market_annual_tons_st"]) < 0
            or (tier == 2 and amount > decimal(value["hi_usd"]))
            or (not impact and item["affected_decisions"] != [])):
        raise ValueError("invalid queue economics")
    if not impact:
        tier = 0
    score = amount / cost if cost and tier >= 2 else amount
    return -tier, -score, -impact, task["id"]


def queue_items(raw):
    """Validate the entire queue before invoking the mirror or accepting a saved ranking."""
    items = parse(raw)
    if not isinstance(items, list) or not items:
        raise ValueError("expected a queue")
    priorities = {}
    for item in items:
        if not isinstance(item, dict) or not isinstance(item.get("task"), dict) or not item["task"]:
            raise ValueError("expected a task object")
        validate_item(item)
        key = item["task"]["id"]
        if key in priorities:
            raise ValueError("duplicate task ID")
        priorities[key] = priority(item)
    return items, priorities


def audit_queue(findings, raw, report):
    """Check the full submitted order and required identities. Do not authenticate the supplied economics."""
    items, priorities = queue_items(raw)
    ranked, ranks = [], {}
    ordered = sorted(items, key=lambda x: priorities[x["task"]["id"]])
    for rank, item in enumerate(ordered, 1):
        tier, score, _, key = priorities[item["task"]["id"]]
        n = round(-score*10000)
        text = ("-" if n < 0 else "") + f"{abs(n)//10000}.{abs(n)%10000:04d}"
        ranked.append({"rank": rank, "tier": -tier, "ranking_score": text, "item": item})
        ranks[key] = rank
    envelope = {
        "fmt": "FMT-ENV-1",
        "ok": True,
        "exit": 0,
        "verb": "mirror twin-tasks",
        "world": "sim",
        "mandate": None,
        "principal": None,
        "plan_digest": None,
        "as_of": MIRROR_DATE,
        "determinism": "bitwise",
        "result": {"task_count": len(items), "tasks": ranked},
        "refusals": [],
        "next_actions": [],
        "receipts": [],
        "no_claim": dict.fromkeys(e124.FLAGS, False),
    }
    require(parse(report), envelope, "unfiltered mirror queue or rank")
    positions = {}
    for finding in findings:
        key = finding["id"]
        rank = ranks.get(key)
        if rank is None or rank > 20:
            location = "absent" if rank is None else f"rank {rank} of {len(items)}"
            raise Refusal(531, 8, f"source task {key} missing from the first 20 ({location})",
                          "Check that facility and the higher-ranked tasks in the full unfiltered queue.")
        task = ranked[rank-1]["item"]["task"]
        if task["sites"] != finding["sites"] or task["kind"] != finding["kind"]:
            raise Refusal(531, 8, f"source task {key} has the wrong site or kind",
                          "Reconcile the task against its dated source record.")
        positions[key] = rank
    return {
        "count": len(items),
        "source_ranks": positions,
        "queue_sha256": sha256(raw).hexdigest(),
        "report_sha256": sha256(report).hexdigest(),
    }


def challenge(path, queue=None, report=None, *, ranking=None, review=None):
    try:
        try:
            sites = read_sites(path)
            result = inventory(sites)
        except Refusal as exc:
            if exc.code == 530:
                raise Refusal(530, 8, "unrecognized P02 evidence", exc.remedy) from exc
            raise
        if ranking is not None:
            result["queue_check"], report = ranking(result, queue)
        elif queue is not None:
            result["queue_check"] = audit_queue(result["findings"], queue, report)
        if review is not None:
            if "queue_check" not in result:
                raise ValueError("review requires a checked queue")
            result["texas_review"] = review(sites, parse(report)["result"]["tasks"])
        return result
    except Refusal:
        raise
    except FileNotFoundError as exc:
        raise Refusal(253, 5, "missing P02 input", "Restore the EPA archive and retained P02 tables.") from exc
    except (ValueError, KeyError, TypeError, ArithmeticError, OSError, RecursionError, csv.Error) as exc:
        raise Refusal(531, 8, "P02 evidence or ranked queue differs",
                      "Check the source rows and replay the full unfiltered queue with fwaste-mirror twin-tasks.") from exc
