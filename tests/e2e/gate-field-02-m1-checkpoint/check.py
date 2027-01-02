"""Reconcile the synthetic library and mirror transcripts for BD-136."""
from collections import Counter
from hashlib import sha256
from hmac import compare_digest
import json
import os
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from step_log import parse_step, step_candidate
from harness import evidence

LIB = ("cargo test --manifest-path ingest/Cargo.toml -j 1 --locked -p fwaste-ingest "
       "--test gate_field_02_bd136 -- --nocapture --test-threads 1")
CLI = "cli_field_join_report_"
CONTRACT = "gate_field_02_contract_established"
KILL = "gate_field_02_kill_wedge_data_fallback"
BOUNDARIES = {"boundary_ref_444": (3, 444), "boundary_ref_445": (3, 445), "boundary_ref_705": (7, 705)}
REQUESTS = {
    CLI+"contract_ok": "--sample SAMPLE --point-mass-account acct:ro1 --claim-kind contrast_only --design-kind contrast_only",
    CLI+"shared_load_ref_230": "--sample SAMPLE --point-mass-account acct:a",
    CLI+"causal_lift_ref_445": "--sample SAMPLE --claim-kind causal_lift --design-kind contrast_only",
    CLI+"cluster_label_ref_444": "--sample SAMPLE --claim-kind causal_lift --design-kind cluster",
    CLI+"changed_deadline": "--no-sample-m1 --checkpoint-date 2027-01-15 --m1-deadline 2027-01-15",
    CLI+"pending": "--no-sample-m1 --checkpoint-date 2027-05-30",
    CLI+"future_receipt": "--sample SAMPLE --checkpoint-date 2027-04-07",
    CLI+"kill_wedge_data": "--no-sample-m1 --checkpoint-date 2027-05-31 --m1-deadline 2027-05-31",
}
FAILURES = {**BOUNDARIES, CLI+"shared_load_ref_230": (3, 230),
            CLI+"cluster_label_ref_444": (3, 444), CLI+"changed_deadline": (2, None),
            CLI+"causal_lift_ref_445": (3, 445), CLI+"future_receipt": (5, 253)}
OTHER = {
    ("GATE-TWIN-09", "BD-040b"): {"cli_twin_identity_relations_"+name for name in
                                   ("six_fixtures", "unit_pool_ref_255", "stale_ref_231")},
    ("GATE-FIELD-01", "BD-135"): {"cli_field_lint_readonly_pass", "cli_field_lint_readonly_planted_write_ref_303",
                                  "cli_field_ingest_write_grant_ref_303", "cli_field_ingest_public_twin_ref_705"},
}
DEADLINE = "2027-05-31"
FLAGS = {"waste_acceptance_determination", "regulatory_compliance_claim", "engineering_signoff",
         "execution_authorized", "capacity_disclosure_claim", "competition_law_clearance_claim",
         "emissions_report_claim", "billing_entitlement_determination"}
ACTIONS = {
    None: ([], "Run fwaste-mirror help to check flags and subcommands."),
    230: (["fwaste", "site", "show", "account:acct:a", "--set"], "`fwaste site show <id> --set`"),
    253: (["fwaste", "source", "status", "sample:cli-2027-03"], "`fwaste source status <src>`"),
    444: (["fwaste", "robot-docs", "study"], "`fwaste robot-docs study`"),
    445: ([], "report a contrast"),
    705: ([], "block and audit"),
}


def digest(value):
    raw = json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":"), allow_nan=False)
    return "sha256:" + sha256(raw.encode()).hexdigest()


def require(condition, msg):
    if not condition:
        raise ValueError(msg)


def fields(value, names):
    require(isinstance(value, dict) and set(value) == set(names.split()), "unexpected evidence fields")


def edge(name, left, right):
    """Reference multiplicities from the keys of the two synthetic tables."""
    def pct(n, d):
        points = (10_000 * n + d // 2) // d
        return f"{points // 100}.{points % 100:02d}"

    a, b = Counter(left), Counter(right)
    forward = [b[key] for key in left if key in b]
    reverse = [a[key] for key in right if key in a]
    ambiguous = sum(n > 1 for n in forward)
    x = "many" if max(reverse) > 1 else "one"
    y = "many" if max(forward) > 1 else "one"
    return dict(edge=name, multiplicity=f"{x}_to_{y}",
                left_total=len(left), left_matched=len(forward), left_unmatched=len(left)-len(forward),
                right_total=len(right), right_matched=len(reverse), right_unmatched=len(right)-len(reverse),
                max_fanout_left=max(forward), max_fanout_right=max(reverse), ambiguous_left_count=ambiguous,
                coverage_pct=pct(len(forward), len(left)), ambiguity_pct=pct(ambiguous, len(forward)))


def check_tables(report, first, cli):
    # Effective ticket order is T1/T2 for the mirror and T-001C/002/003/004
    # for the library. Only the latter has a missing route and a split ticket.
    if cli:
        routes, stops, accounts = [1, 2], [1, 1, 2], ["a", "b", "ro"]
        tickets, placements = [1, 2], [1, 2]
        matched, unmatched = "17.500000", "0.000000"
    else:
        routes, stops, accounts = [1, 1, 2, None], [1, 1, 1, 2], ["a", "b", "a", "ro"]
        tickets, placements = [1, 2, 3, 4], [1, 1, 2, 3, 4]
        matched, unmatched = "24.250000", "4.000000"
    joins = [edge("ticket_to_route", routes, stops),
             edge("route_to_invoice", accounts, ["a", "b", "ro"]),
             edge("ticket_to_cell", tickets, placements)]
    # Include the JSON types. Python equality alone would accept False for 0.
    require(compare_digest(digest(report["joins"]), digest(joins)), "incorrect join multiplicities")
    missing = [] if cli else ["missing:route_id_on_tickets(1)"]
    missing.append("missing:per_account_weighed_disposition(2_shared_load_accounts)")
    require(report["missing_claims"] == missing, "incorrect missing evidence")
    for r in report["residuals"]:
        fields(r, "name unit left_total right_total delta detail")
    residuals = [(r["name"], r["unit"], r["left_total"], r["right_total"], r["delta"])
                 for r in report["residuals"]]
    require(residuals == [
        ("ticket_vs_placement_tons", "st", first["total_net_tons"], first["cell_placed_tons"],
         first["unplaced_residual_tons"]),
        ("stops_vs_billed_lifts", "lifts", str(first["total_stop_lifts"]), str(first["total_billed_lifts"]),
         str(first["contrast_only_lift_delta"])),
        ("unmatched_ticket_route_tons", "st", first["total_net_tons"], matched, unmatched),
    ], "incorrect reconciliation residual or unit")


def contract(result, cli):
    fields(result, "outcome join_report data_contract" + (" point_mass_tons shadow_claim" if cli else ""))
    report = result["join_report"].copy()
    fields(report, "sample_id tenant_id month_label sample_digest joins missing_claims residuals "
                   "account_mass_claims supportable unsupported report_digest")
    pin = report.pop("report_digest")
    data = result["data_contract"].copy()
    fields(data, "contract_id tenant_id consent_ref established_on supportable_decisions unsupported_decisions "
                 "prohibited_inferences first_useful_result contract_digest")
    stamp = data.pop("contract_digest")
    require(compare_digest(pin, digest(report))
            and compare_digest(stamp, digest(dict(data, join_report_digest=pin)))
            and result["outcome"] == "contract_established" and data["established_on"] == "2027-04-11"
            and data["tenant_id"] == report["tenant_id"] and data["supportable_decisions"] == report["supportable"]
            and data["unsupported_decisions"] == report["unsupported"]
            and re.fullmatch(r"sha256:[0-9a-f]{64}", report["sample_digest"]), "unbound report or contract")
    tenant = "tenant:cli" if cli else "tenant:op-north"
    require(report["tenant_id"] == tenant and data["contract_id"] == "contract:"+tenant+":2027-03"
            and report["sample_id"] == ("sample:cli-2027-03" if cli else "sample:op-north-2027-03")
            and data["consent_ref"] == ("dpa:cli-1" if cli else "dpa:op-north-2027-01-15"),
            "wrong synthetic population or approval reference")
    require(report["supportable"] == ["ticket_month_mass_balance", "cell_airspace_burn",
                                    "route_level_leakage_contrast", "account_level_weighed_profitability"]
            and report["unsupported"] == [] and data["prohibited_inferences"] == [
                "no_manufactured_per_account_point_mass_from_shared_loads (INV-FIELD-4)",
                "no_causal_lift_from_unrandomized_shadow_contrast (ADR-FIELD-03, FWASTE-REF-445)",
                "no_shadow_bytes_to_public_twin_or_other_tenant (ADR-FIELD-04, FWASTE-REF-705)",
                "feasibility_validates_mapping_not_financial_lift (ADR-FIELD-02)",
            ], "incorrect support or prohibited inferences")
    first = data["first_useful_result"]
    fields(first, "month_label total_net_tons unplaced_residual_tons cell_placed_tons effective_ticket_count "
                  "corrections_applied interval_only_accounts_count weighed_accounts_count total_stop_lifts "
                  "total_billed_lifts contrast_only_lift_delta validates_financial_lift")
    require(first["validates_financial_lift"] is False and first["month_label"] == report["month_label"] == "2027-03"
            and first["total_net_tons"] == ("17.500000" if cli else "28.250000")
            and first["unplaced_residual_tons"] == ("0.000000" if cli else "0.250000")
            and first["effective_ticket_count"] == (2 if cli else 4)
            and first["corrections_applied"] == (0 if cli else 1)
            and first["interval_only_accounts_count"] == 2 and first["weighed_accounts_count"] == 1
            and first["contrast_only_lift_delta"] == 1, "unexpected first result")
    require(first["total_stop_lifts"] == (4 if cli else 7) and first["total_billed_lifts"] == (3 if cli else 6)
            and first["cell_placed_tons"] == ("17.500000" if cli else "28.000000")
            and all(type(first[k]) is int for k in ("effective_ticket_count", "corrections_applied",
                    "interval_only_accounts_count", "weighed_accounts_count", "total_stop_lifts",
                    "total_billed_lifts", "contrast_only_lift_delta")), "incorrect native counts")
    check_tables(report, first, cli)
    pooled = ("acct:a", "acct:b") if cli else ("acct:comm-A", "acct:comm-B")
    limit, loads = ("12.000000", ["T1"]) if cli else ("18.000000", ["T-001C", "T-002"])
    dedicated = ("acct:ro1", "5.500000", "T2") if cli else ("acct:rolloff-1", "6.250000", "T-003")
    claims = [dict(account_id=account, kind="interval_claim", lo_tons="0.000000", hi_tons=limit,
                   shared_load_pool_tons=limit, weighed_component_tons="0.000000",
                   shared_ticket_ids=loads, weighed_ticket_ids=[]) for account in pooled]
    claims.append(dict(account_id=dedicated[0], kind="weighed_exact", exact_tons=dedicated[1],
                       ticket_ids=[dedicated[2]]))
    require(report["account_mass_claims"] == claims, "incorrect shared or dedicated mass")
    if cli:
        shadow = result["shadow_claim"]
        fields(shadow, "tenant_id claim_kind contrast_only_lift_delta note")
        require(result["point_mass_tons"] == dedicated[1] and shadow["claim_kind"] == "contrast_only"
                and shadow["tenant_id"] == report["tenant_id"]
                and shadow["note"] == "leakage claim (contrast); no billing determination and no causal lift claimed"
                and type(shadow["contrast_only_lift_delta"]) is int and shadow["contrast_only_lift_delta"] == 1,
                "incorrect dedicated mass or unsupported claim")


def check_result(step, result):
    if step in (CONTRACT, CLI+"contract_ok"):
        contract(result, step.startswith(CLI))
    elif step == CLI+"pending":
        require(result == dict(outcome="awaiting_sample", m1_deadline=DEADLINE, checkpoint_date="2027-05-30"),
                "a missing sample before M1 must remain pending")
    else:
        fields(result, "disposition_digest outcome kill_id m1_deadline triggered_on fl1_shadow_deferred_to "
                       "real_world_claims_scope withdrawn_claims preserved_journeys")
        stamp = result.pop("disposition_digest")
        require(result.pop("outcome") == "kill_wedge_data_fired" and result["kill_id"] == "KILL-WEDGE-DATA"
                and result["m1_deadline"] == result["triggered_on"] == DEADLINE
                and result["fl1_shadow_deferred_to"] == "M3"
                and result["real_world_claims_scope"] == "synthetic_and_public_only"
                and result["withdrawn_claims"] == ["FL1_shadow_live_operator", "real_operator_financial_lift_claims"]
                and result["preserved_journeys"] == ["J1_sim_season", "J4_twin_ranking",
                                                    "synthetic_shadow_drills_BD138_GATE_FIELD_04"]
                and compare_digest(stamp, digest(result)), "wrong fallback disposition")
        return stamp


def envelope(row, step):
    env = row["evidence"]
    code, refusal = FAILURES.get(step, (0, None))
    expected = [f"FWASTE-REF-{refusal}"] if refusal else []
    require(isinstance(env, dict) and row["exit_code"] == code
            and compare_digest(row["envelope_digest"], digest(env))
            and row["refusal_codes"] == expected and evidence(env) == (expected, row["next_actions"]),
            "envelope or refusal differs for "+step)
    cli = step in REQUESTS
    if cli or refusal:
        fields(env, "fmt world as_of verb exit ok no_claim receipts plan_digest principal mandate next_actions "
                    "refusals result determinism")
        date = {CLI+"pending": "2027-05-30", CLI+"kill_wedge_data": DEADLINE, CLI+"changed_deadline": "2027-01-15",
                CLI+"future_receipt": "2027-04-07"}.get(step, "2027-04-11") + "T00:00:00Z"
        require(env["fmt"] == "FMT-ENV-1" and env["world"] == "sim" and env["as_of"] == date
                and env["receipts"] == [] and env["determinism"] == "bitwise"
                and all(env[k] is None for k in ("plan_digest", "principal", "mandate"))
                and env["verb"] == ("mirror.field-join-report" if cli else "field.join.report")
                and type(env["exit"]) is int and env["exit"] == code and env["ok"] is (code == 0)
                and set(env["no_claim"]) == FLAGS and all(v is False for v in env["no_claim"].values()),
                "incorrect simulation boundary or cut for "+step)
        if code:
            argv, why = ACTIONS[refusal]
            require(row["next_actions"] == [dict(kind="cmd" if argv else "human", argv=argv, why=why)],
                    "incorrect next action for "+step)
        if step == CLI+"changed_deadline":
            require(set(env["result"]) == {"kind", "error"} and env["result"]["kind"] == "report"
                    and DEADLINE in env["result"]["error"]
                    and env["refusals"] == [] and len(row["next_actions"]) == 1,
                    "deadline change must be a usage error")
            return
        if refusal:
            ref, = env["refusals"]
            fields(ref, "cause code evidence exit next retry")
            require(env["result"] is None and type(ref["exit"]) is int
                    and ref["exit"] == code and [ref["next"]] == row["next_actions"],
                    "refusal action differs for "+step)
            return
        result = env["result"].copy()
        require(result.pop("kind", None) == "report", "missing mirror report type")
        require(result.pop("checkpoint_recorded") is False and result.pop("owner_consent_verified") is False,
                "simulation asserts authority")
    else:
        result = env.copy()
    require(not row["next_actions"], "unexpected success action")
    return check_result(step, result)


def check(lines, run_id):
    require(run_id.strip() and run_id != "local", "need a unique run ID")
    wanted = {CONTRACT, KILL, *BOUNDARIES, *REQUESTS}
    seen, accepted, dispositions, samples = set(), [], set(), set()
    for n, line in enumerate(lines, 1):
        if not step_candidate(line):
            continue
        raw = line[line.index("{"):].rstrip("\r\n")
        row = parse_step(raw, f"step at line {n}")
        step = row["step"]
        require(row["log"] == "ADR-VER-04" and row["run_id"] == run_id and step not in seen,
                f"wrong run, log or repeated step at line {n}")
        seen.add(step)
        pair = row["gate"], row["bead"]
        if step in OTHER.get(pair, ()):
            continue
        require(pair == ("GATE-FIELD-02", "BD-136") and step in wanted, f"unexpected step at line {n}")
        wanted.remove(step)
        command = row["command"]
        if step in REQUESTS:
            args = re.sub(r"--sample (\S+/sample\.json)(?= )", "--sample SAMPLE", command)
            if "SAMPLE" in REQUESTS[step]:
                match = re.search(r"--sample (\S+/sample\.json) ", command)
                require(match, "missing sample path")
                samples.add(match[1])
            require(args == "fwaste-mirror field-join-report "+REQUESTS[step], "wrong command for "+step)
        else:
            require(command == LIB, "incorrect library invocation")
        stamp = envelope(row, step)
        if stamp:
            dispositions.add(stamp)
        accepted.append(raw)
    require(not wanted and len(samples) == len(dispositions) == 1,
            "unmatched sample, dispositions or missing steps "+", ".join(sorted(wanted)))
    return accepted


if __name__ == "__main__":
    try:
        print(*check(sys.stdin, os.environ.get("FWASTE_E2E_RUN_ID", "")), sep="\n")
    except (KeyError, ValueError, TypeError, IndexError, AttributeError, RecursionError) as exc:
        print(f"BD-136 replay rejected ({exc}). Rerun bd-136.sh and inspect the synthetic evidence.", file=sys.stderr)
        sys.exit(8)
