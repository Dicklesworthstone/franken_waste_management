"""BD-228. Commit to the inputs of the capacity ranking before opening any labels."""

from datetime import date, datetime
from hashlib import sha256
import re
import unicodedata

import f3
from f3 import Refusal, canonical, wire

SOURCES = {"MI": "mi.rswl", "NC": "nc.swar"}
SCOPES = ("synthetic", "pilot", "monitored", "independent_review")
METHODS = ("eligibility", "catchment", "predictor", "baseline")
REBUILD = "Restore the original pre-label inputs. Register a new prediction separately before any new labels arrive."
REPLAY = "Restore the reviewed files and replay them against the independently retained pins."
CLOCK = "Use the original as-known-at cut. Register later inputs separately or label the analysis a backtest."
WITNESS = "Obtain the independent receipt and its trusted archive cut from before the first label release."


def digest(raw):
    return "sha256:" + sha256(raw).hexdigest()


def commitment(kind, value):
    return digest(b"fwaste\0f3-" + kind.encode("ascii") + b"\0v1\0" + canonical(value))


def check(condition, cause, action=REBUILD):
    if not condition:
        raise Refusal(531, 8, cause, action)


def fields(value, keys, description):
    check(isinstance(value, dict) and value.keys() == set(keys.split()), "Invalid fields in " + description + ".")


def identifier(value):
    # Market IDs use the evaluator's exact order. Never trim or case-fold them.
    check(isinstance(value, str) and value.strip() and unicodedata.is_normalized("NFC", value)
          and not any(unicodedata.category(c) in ("Cc", "Cs", "Cf") for c in value),
          "Expected a nonblank NFC identifier without control characters.")
    return value


def pin(value):
    check(isinstance(value, str) and re.fullmatch(r"sha256:[0-9a-f]{64}", value)
          and value != "sha256:" + "0" * 64, "Missing or malformed SHA-256 reference.")
    return value


def instant(value):
    check(isinstance(value, str) and re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9]{2}:[0-9]{2}:[0-9]{2}Z", value),
          "Expected a UTC timestamp to the second.")
    try:
        datetime.fromisoformat(value[:-1])
    except ValueError as exc:
        raise Refusal(531, 8, "Invalid UTC timestamp.", REPLAY) from exc
    return value


def holdout_id(value):
    fields(value, "state source vintage period_end", "the holdout release")
    state = identifier(value["state"])
    check(state in SOURCES and value["source"] == SOURCES[state], "Expected Michigan EGLE or North Carolina DEQ.")
    identifier(value["vintage"])
    end = value["period_end"]
    check(isinstance(end, str) and re.fullmatch(r"[0-9]{4}-[0-9]{2}-[0-9]{2}", end),
          "Expected a fiscal period end date.")
    try:
        date.fromisoformat(end)
    except ValueError as exc:
        raise Refusal(531, 8, "Invalid fiscal period end.", REBUILD) from exc


def source_cell(cell, cut, holdout):
    fields(cell, "source vintage snapshot lineage locator valid_from known_from fresh_until", "an input cell")
    for name in ("source", "vintage", "locator"):
        identifier(cell[name])
    for name in ("snapshot", "lineage"):
        pin(cell[name])
    if (cell["source"], cell["vintage"]) == (holdout["source"], holdout["vintage"]):
        raise Refusal(251, 3, "The held-out release appears in the predictors.",
                      "Keep the held-out submission separate from all prediction and selection inputs.")
    if instant(cell["valid_from"]) > cut or instant(cell["known_from"]) > cut:
        raise Refusal(215, 3, "A prediction cell was unavailable at the frozen cut.", CLOCK)
    if instant(cell["fresh_until"]) < cut:
        raise Refusal(231, 4, "A prediction cell was stale at the frozen cut.",
                      "Check source freshness at the original cut and obtain an admissible edition.")


def unique_ids(values):
    check(isinstance(values, list), "Expected a list of site IDs.")
    ids = sorted(identifier(k) for k in values)
    check(len(set(ids)) == len(ids), "Repeated site ID within a market.")
    return ids


def top_markets(candidates):
    """Rank the supplied eligibility universe by tons. The receipt binds its full extent."""
    check(isinstance(candidates, list) and len(candidates) >= f3.SIZE, "Fewer than 20 eligible markets.")
    tons = {}
    for candidate in candidates:
        fields(candidate, "market_id disposal_st", "the eligibility universe")
        key = identifier(candidate["market_id"])
        check(key not in tons, "Repeated eligible market.")
        tons[key] = wire.decimal(candidate["disposal_st"])
        check(tons[key] >= 0, "Negative disposal tonnage.")
    return sorted(tons, key=lambda key: (-tons[key], key))[:f3.SIZE]


def market(row, cut, holdout, flags):
    fields(row, "market_id state is_publishing_state is_holdout_state members unknowns "
           "unmatched_sites_retained catchment_digest geometry_digest twin_life empty_reason "
           "ghgrp_only_life cells", "a pre-label market")
    identifier(row["market_id"])
    state = identifier(row["state"])
    pub, held = row["is_publishing_state"], row["is_holdout_state"]
    check(re.fullmatch(r"[A-Z]{2}", state) and type(pub) is bool and type(held) is bool
          and flags.setdefault(state, pub) == pub and held == (state == holdout["state"]),
          "Inconsistent state, publication or holdout flag.")
    for field in ("catchment_digest", "geometry_digest"):
        pin(row[field])
    members, unknowns = unique_ids(row["members"]), unique_ids(row["unknowns"])
    retained = row["unmatched_sites_retained"]
    check(members and set(unknowns) <= set(members) and type(retained) is int and retained == len(unknowns),
          "Unknown sites must be retained in their market and counted once.")
    f3.interval(row["ghgrp_only_life"], "ghgrp_c_minus_w")
    if row["twin_life"] is None:
        check(row["empty_reason"] in ("contradiction", "missing_evidence", "no_admissible_estimate"),
              "An empty interval needs a reason.")
    else:
        f3.interval(row["twin_life"], "regional_life")
        check(row["empty_reason"] is None, "A nonempty interval cannot carry an empty reason.")
    fields(row["cells"], "twin baseline catchment", "market source cells")
    for value in row["cells"].values():
        source_cell(value, cut, holdout)
    return dict(row, members=members, unknowns=unknowns)


def policy():
    schedule = list(f3.schedule())
    return {
        "gate": "GATE-TWIN-01", "target": "holdout_capacity_scarcity", "markets": f3.SIZE,
        "order": "exact_nfc_ids_ascending", "selection": "top_20_disposal_st_desc_then_id",
        "predictor": "regional_life", "baseline": "ghgrp_c_minus_w", "unit": "yr",
        "pairs": f3.PAIRS, "replicates": f3.DRAWS, "seed": "0x00f3000120261203",
        "index": "splitmix64_u64_mod_20", "schedule_sha256": digest(canonical(schedule)),
        "quantiles": {"order": "ascending_zero_based", "agreement": 9, "wrong": 190},
        "pass": {"min_determinate": 95, "min_agreement_lb95": "3/5", "max_wrong_ub95": "1/20",
                 "max_empty_markets": 4, "beat_baseline": True},
        "kill": "any_gate_failure_triggers_kill", "fallback": "KILL-TWIN-CAP",
    }


def freeze(raw):
    """Return normalized inputs and a request for a witness. Never issue a receipt here."""
    try:
        doc = wire.parse(raw)
        fields(doc, "format scope cut holdout methods eligibility_cell eligible markets", "the prediction file")
        check(doc["format"] == "fwaste.f3_predictions.v1" and doc["scope"] in SCOPES,
              "Unsupported prediction version or evidence class.")
        cut = instant(doc["cut"])
        holdout = doc["holdout"]
        holdout_id(holdout)
        fields(doc["methods"], " ".join(METHODS), "method digests")
        for value in doc["methods"].values():
            pin(value)
        source_cell(doc["eligibility_cell"], cut, holdout)
        top = top_markets(doc["eligible"])
        submitted = doc["markets"]
        check(isinstance(submitted, list) and len(submitted) == f3.SIZE, "Expected 20 pre-label markets.")
        flags = {}
        rows = [market(row, cut, holdout, flags) for row in submitted]
        rows.sort(key=lambda row: row["market_id"])
        ids = [row["market_id"] for row in rows]
        check(ids == sorted(top), "Market IDs differ from the predeclared top 20.")
        check(holdout["state"] in flags, "The selected roster has no holdout market.")
        normalized = dict(doc, markets=rows, eligible=sorted(doc["eligible"], key=lambda row: row["market_id"]))
        rules = policy()
        semantic = commitment("predictions", {"inputs": normalized, "policy": rules})
        request = dict(format="fwaste.f3_freeze.v1", scope=doc["scope"], cut=cut, holdout=holdout,
                       ordered_ids=ids, disposal_order=top, policy=rules, commitment=semantic,
                       predictions_sha256=digest(raw), witnessed=False, publication_authorized=False)
        return normalized, request
    except Refusal:
        raise
    except (ValueError, ArithmeticError, KeyError, TypeError, RecursionError) as exc:
        raise Refusal(531, 8, "Malformed pre-label markets or life intervals.", REBUILD) from exc


def require_pin(raw, expected, role):
    # The expected digest comes from the reviewer's archive, never from the file being opened.
    if digest(raw) != expected:
        raise Refusal(530, 8, role + " differs from the externally supplied pin.", REPLAY)


def authorize(request, raw, receipt_pin, registered_by, as_of):
    """Check the pre-release witness against the reviewer's earlier archive, without reading ranks."""
    if not raw or not receipt_pin or not registered_by:
        raise Refusal(216, 4, "The pre-label registration has no independent archive cut.", WITNESS)
    require_pin(raw, receipt_pin, "Receipt")
    receipt = wire.parse(raw)
    fields(receipt, "format scope commitment predictions_sha256 author witness strength use authorized_at "
           "witnessed_at valid_until", "the original receipt")
    check(receipt["format"] == "fwaste.f3_receipt.v1" and pin(receipt["commitment"]) == request["commitment"],
          "The frozen prediction commitment differs from the receipt.", REPLAY)
    pin(receipt["predictions_sha256"])
    if receipt["scope"] != request["scope"] or receipt["use"] != "regional_capacity_review":
        raise Refusal(250, 7, "The receipt does not authorize this review and evidence class.",
                      "Obtain the dated authorization for this release, class and review use.")
    required = "synthetic" if request["scope"] == "synthetic" else "independently_witnessed_before"
    witness = identifier(receipt["witness"])
    if witness == identifier(receipt["author"]) or receipt["strength"] != required:
        raise Refusal(216, 4, "The registration lacks the required separate witness.", WITNESS)
    seen = instant(receipt["witnessed_at"])
    if not request["cut"] <= seen <= instant(registered_by) <= instant(as_of):
        raise Refusal(216, 4, "The witness is outside the trusted registration cut.", WITNESS)
    if not instant(receipt["authorized_at"]) <= seen or instant(receipt["valid_until"]) < as_of:
        raise Refusal(250, 7, "Authorization was late or expired.",
                      "Supply authorization already in force at registration and still valid at review.")
    return receipt


def open_release(raw, expected, doc, receipt_pin, registered_by, as_of):
    if not expected:
        raise Refusal(253, 5, "No independent digest for the state release.",
                      "Obtain the dated label file and its original digest from the release custodian.")
    require_pin(raw, expected, "Label release")
    release = wire.parse(raw)
    fields(release, "format scope holdout receipt_sha256 source_snapshot lineage released_at "
           "known_from fresh_until ranks", "the label release")
    check(release["format"] == "fwaste.f3_labels.v1" and release["scope"] == doc["scope"]
          and release["holdout"] == doc["holdout"] and release["receipt_sha256"] == receipt_pin,
          "Labels belong to a different receipt, holdout or evidence class.", REPLAY)
    published = instant(release["released_at"])
    if published <= registered_by:
        raise Refusal(216, 4, "Labels were already available by the trusted registration cut.", WITNESS)
    if not (doc["holdout"]["period_end"] <= published[:10] and published <= instant(release["known_from"]) <= as_of):
        raise Refusal(215, 3, "The state release was unavailable at the declared cut.", CLOCK)
    if instant(release["fresh_until"]) < as_of:
        raise Refusal(231, 4, "The label release was stale at review.",
                      "Use a review cut covered by the authorized original release.")
    source, root = pin(release["source_snapshot"]), pin(release["lineage"])
    origins = [doc["eligibility_cell"]]
    for row in doc["markets"]:
        origins.extend(row["cells"].values())
    if any(cell["snapshot"] == source or cell["lineage"] == root for cell in origins):
        raise Refusal(251, 3, "Prediction and release share a snapshot or submission lineage.",
                      "Use independent holdout evidence and retain all shared-source exclusions.")
    check(isinstance(release["ranks"], list) and len(release["ranks"]) == f3.SIZE,
          "Expected exactly 20 dated ranks.", REPLAY)
    ranks = {}
    for row in release["ranks"]:
        fields(row, "market_id rank locator", "a capacity rank")
        key = identifier(row["market_id"])
        identifier(row["locator"])
        rank = row["rank"]
        check(key not in ranks and type(rank) is int and 0 <= rank < 2**32,
              "Duplicate market or invalid state rank.", REPLAY)
        ranks[key] = rank
    check(sorted(ranks) == [row["market_id"] for row in doc["markets"]],
          "The state release and prediction IDs do not match exactly.", REPLAY)
    return release, ranks


def join(predictions, receipt, read_labels, *, receipt_pin, registered_by, labels_pin, as_of, scope=None):
    """Open the separately retained release only after validating the trusted receipt."""
    doc, request = freeze(predictions)
    if scope is not None and request["scope"] != scope:
        raise Refusal(250, 7, "Prediction file does not match the requested evidence class.",
                      "Use the witnessed predictions for the selected review class.")
    try:
        authority = authorize(request, receipt, receipt_pin, registered_by, as_of)
        release, ranks = open_release(read_labels(), labels_pin, doc, receipt_pin, registered_by, as_of)
        normalized = dict(release, ranks=sorted(release["ranks"], key=lambda row: row["market_id"]))
        markets = []
        for row in doc["markets"]:
            market_row = {k: row[k] for k in f3.FIELDS | {"twin_life"} if k != "holdout_scarcity_rank"}
            market_row["holdout_scarcity_rank"] = ranks[row["market_id"]]
            markets.append(market_row)
        # Require the same basis, units, case rules and flag agreement as the independent reader.
        f3.roster(canonical(markets))
        binding = dict(format="fwaste.f3_join.v1", scope=doc["scope"], commitment=request["commitment"],
                       predictions_sha256=request["predictions_sha256"], receipt_sha256=receipt_pin,
                       original_prediction_bytes=request["predictions_sha256"] == authority["predictions_sha256"],
                       registered_by=registered_by, witnessed_at=authority["witnessed_at"],
                       witness_strength=authority["strength"], authorized_at=authority["authorized_at"],
                       authority_expires=authority["valid_until"], holdout=doc["holdout"], cut=doc["cut"],
                       released_at=release["released_at"], known_from=release["known_from"], as_of=as_of,
                       labels_sha256=labels_pin, label_commitment=commitment("labels", normalized),
                       joined_sha256=digest(canonical(markets)), markets=markets,
                       publication_authorized=False, execution_authorized=False)
        return doc, request, binding
    except Refusal:
        raise
    except (ValueError, ArithmeticError, KeyError, TypeError, RecursionError) as exc:
        raise Refusal(531, 8, "Malformed receipt or state release.", REPLAY) from exc
