"""Reconcile the synthetic library and mirror transcripts for BD-136."""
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
    CLI+"pending": "--no-sample-m1 --checkpoint-date 2027-05-30",
    CLI+"future_receipt": "--sample SAMPLE --checkpoint-date 2027-04-07",
    CLI+"kill_wedge_data": "--no-sample-m1 --checkpoint-date 2027-05-31 --m1-deadline 2027-05-31",
}
FAILURES = {**BOUNDARIES, CLI+"shared_load_ref_230": (3, 230),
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


def digest(value):
    raw = json.dumps(value, sort_keys=True, ensure_ascii=False, separators=(",", ":"), allow_nan=False)
    return "sha256:" + sha256(raw.encode()).hexdigest()


def require(condition, msg):
    if not condition:
        raise ValueError(msg)


def contract(result, cli):
    report = result["join_report"].copy()
    pin = report.pop("report_digest")
    data = result["data_contract"].copy()
    stamp = data.pop("contract_digest")
    require(compare_digest(pin, digest(report))
            and compare_digest(stamp, digest(dict(data, join_report_digest=pin)))
            and result["outcome"] == "contract_established" and data["established_on"] == "2027-04-11"
            and data["tenant_id"] == report["tenant_id"] and data["supportable_decisions"] == report["supportable"]
            and data["unsupported_decisions"] == report["unsupported"]
            and re.fullmatch(r"sha256:[0-9a-f]{64}", report["sample_digest"]), "unbound report or contract")
    first = data["first_useful_result"]
    require(first["validates_financial_lift"] is False and first["month_label"] == report["month_label"] == "2027-03"
            and first["total_net_tons"] == ("17.500000" if cli else "28.250000")
            and first["unplaced_residual_tons"] == ("0.000000" if cli else "0.250000")
            and first["effective_ticket_count"] == (2 if cli else 4)
            and first["corrections_applied"] == (0 if cli else 1)
            and first["interval_only_accounts_count"] == 2 and first["weighed_accounts_count"] == 1
            and first["contrast_only_lift_delta"] == 1, "unexpected first result")
    if cli:
        require(result["point_mass_tons"] == "5.500000", "incorrect dedicated mass")


def check_result(step, result):
    if step in (CONTRACT, CLI+"contract_ok"):
        contract(result, step.startswith(CLI))
    elif step == CLI+"pending":
        require(result == dict(outcome="awaiting_sample", m1_deadline=DEADLINE, checkpoint_date="2027-05-30"),
                "a missing sample before M1 must remain pending")
    else:
        stamp = result.pop("disposition_digest")
        require(result.pop("outcome") == "kill_wedge_data_fired" and result["kill_id"] == "KILL-WEDGE-DATA"
                and result["m1_deadline"] == result["triggered_on"] == DEADLINE
                and result["fl1_shadow_deferred_to"] == "M3"
                and result["real_world_claims_scope"] == "synthetic_and_public_only"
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
        date = {CLI+"pending": "2027-05-30", CLI+"kill_wedge_data": DEADLINE,
                CLI+"future_receipt": "2027-04-07"}.get(step, "2027-04-11" if cli else "2027-04-11T00:00:00Z")
        require(env["fmt"] == "FMT-ENV-1" and env["world"] == "sim" and env["as_of"] == date
                and env["verb"] == ("mirror field-join-report" if cli else "field.join.report")
                and type(env["exit"]) is int and env["exit"] == code and env["ok"] is (code == 0)
                and set(env["no_claim"]) == FLAGS and all(v is False for v in env["no_claim"].values()),
                "incorrect simulation boundary or cut for "+step)
        if refusal:
            ref, = env["refusals"]
            require(env["result"] is None and ref["exit"] == code and [ref["next"]] == row["next_actions"],
                    "refusal action differs for "+step)
            return
        result = env["result"].copy()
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
