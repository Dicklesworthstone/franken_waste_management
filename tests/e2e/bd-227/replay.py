"""Check the shared F3 suite before emitting BD-227's payload or BD-047's individual steps."""
import json
import os
import re
import subprocess
import sys


EXPECTED = (
    "an_abstaining_baseline_is_not_a_defeated_baseline",
    "an_unrepresentable_margin_cannot_become_a_spurious_tie",
    "bd_047_refusals_402_440_910_and_ka_wst_87_exact",
    "f3_pair_conservation_and_correlated_shortfall_dominance",
    "fallback_requires_a_complete_partition_and_the_registered_outputs",
    "gate_twin_01_f3_pass_and_both_cap_failure_paths",
    "invalid_rosters_reject_and_do_not_poison_a_valid_replay",
    "malformed_inputs_cannot_pass_the_cap",
    "margin_thresholds_never_split_a_tie_using_the_answers",
    "permutation_preserves_empty_and_tied_markets",
    "serialization_cannot_choose_the_cap_or_fallback_digest",
    "zero_capacity_cannot_change_the_shortfall_decision",
)

GATE_STEPS = (
    ("ref-402", "check_market_hhi_claim"),
    ("ref-440", "RegionalLifeInterval::require_point"),
    ("ref-910", "combine_regional_expansions (shared regulator, independence requested)"),
    ("ka-wst-87", "combine_regional_expansions (shared and separate regulators)"),
    ("gate-twin-01-f3-pass-190-pairs", "evaluate_f3_gate_twin_01 (20 markets, 190-pair denominator, bootstrap=200)"),
    ("gate-twin-01-kill-twin-cap-fallback",
     "evaluate_f3_gate_twin_01 (planted failure -> KILL-TWIN-CAP fallback verified offline)"),
    ("gate-twin-01-failed-cap-no-kill",
     "evaluate_f3_gate_twin_01 (miss between pass line & kill trigger -> FailedCapNoKill)"),
)
RECOVERY = {
    "ref-402": {"kind": "human", "argv": [], "why": "use `LegalMarketDefinition`"},
    "ref-440": {"kind": "cmd", "argv": ["fwaste", "market", "catchment", "show"],
                "why": "`fwaste market catchment show`"},
    "ref-910": {"kind": "human", "argv": [], "why": "correlated scenario sum"},
}
# These seven deterministic fixture digests pin the regression transcript.
# They do not authenticate a runner, a field cohort or a GateRecord.
STEP_DIGESTS = {
    "ref-402": "4cc787f94d27751f11678c02c4ec334865f18f9ba40315ec3c51a165c18b1b9f",
    "ref-440": "9e7166e7b572bb24e6963d4bcbd8f8bb909d359c5d0bfa97e7507311eb810028",
    "ref-910": "a2bfc6567a189756b90efc80e45f96b35b0aef228f851962d890c108677889ef",
    "ka-wst-87": "eb001389b21c89951658c3e9c7c0251e8056f37bedccdfee9086ad98fa3f5fdf",
    "gate-twin-01-f3-pass-190-pairs": "66e02d7c2456e6be331f6e3fe1f6661d1b56d97510b28cd82228700c347cf9b6",
    "gate-twin-01-kill-twin-cap-fallback": "7d1561bd5402027cc6d6d655a07c24011fcaac6f7045fabe129fe9c1b49f859d",
    "gate-twin-01-failed-cap-no-kill": "444c909079c12221b502d051a43fb720518e6e053f832e06dde67a8278ec3b4a",
}


def distinct(fields):
    row = dict(fields)
    if len(row) != len(fields):
        raise ValueError("duplicate field in F3 log")
    return row


def step_candidate(line):
    # Keep truncated records for rejection. The Rust verifier also sees
    # embedded objects whose field names use JSON Unicode escapes.
    if any(key in line for key in ('"run_id"', '"step"', '"bead"', '"envelope_digest"', "ADR-VER-04")):
        return True
    start, end = line.find("{"), line.rfind("}")
    if start < 0 or end < start or "\\u" not in line:
        return False
    try:
        obj = json.loads(line[start:end + 1])
    except json.JSONDecodeError:
        return False
    return isinstance(obj, dict) and ("run_id" in obj or "step" in obj)


def gate_steps(transcript, run_id):
    lines = [line for line in transcript.splitlines() if step_candidate(line)]
    if not run_id.strip() or len(lines) != len(GATE_STEPS):
        raise ValueError(f"expected one run with {len(GATE_STEPS)} F3 steps, found {len(lines)}")
    for line, (name, command) in zip(lines, GATE_STEPS):
        try:
            row = json.loads(line, object_pairs_hook=distinct)
        except json.JSONDecodeError as exc:
            raise ValueError(f"malformed {name} at column {exc.colno}") from exc
        if not isinstance(row, dict):
            raise ValueError(f"expected an object for {name}")
        duration = row.pop("duration_ms", None)
        if type(duration) is not int or not 0 <= duration < 2**64 or type(row.get("exit_code")) is not int:
            raise ValueError(f"invalid duration or exit for {name}")
        expected = {"log": "ADR-VER-04", "bead": "BD-047", "gate": "GATE-TWIN-01", "run_id": run_id,
                    "step": name, "command": "f3_eval::" + command, "exit_code": 3 if name in RECOVERY else 0,
                    "envelope_digest": "sha256:" + STEP_DIGESTS[name],
                    "refusal_codes": ["FWASTE-" + name.upper()] if name in RECOVERY else [],
                    "next_actions": [RECOVERY[name]] if name in RECOVERY else []}
        if row != expected:
            fields = sorted(k for k in row.keys() | expected.keys() if k not in expected or row.get(k) != expected[k])
            raise ValueError(f"unexpected F3 fields at {name} {fields}")
    return lines


def check(transcript, *, show_output=False):
    # RCH may merge the remote stdout into stderr. Keep build diagnostics
    # separate from the stable inventory that the harness hashes.
    lines = [line.strip() for line in transcript.splitlines()]
    # With successful test output captured, Cargo should expose only the
    # inventory. Never make a foreign step disappear inside a valid summary.
    if not show_output and any(step_candidate(line) for line in lines):
        raise ValueError("unexpected step in the captured F3 inventory")
    events = [line for line in lines if line.startswith("test ") or re.match(r"running \d+ tests?\b", line)]
    prefix = [f"running {len(EXPECTED)} tests", *(f"test {name} ... ok" for name in EXPECTED)]
    for index, expected in enumerate(prefix):
        if index >= len(events) or events[index] != expected:
            raise ValueError(f"missing or unexpected result at {index}, expected {expected!r}")
    summary = (rf"test result: ok\. {len(EXPECTED)} passed; 0 failed; 0 ignored; "
               r"0 measured; 0 filtered out; finished in [0-9]+(?:\.[0-9]+)?s")
    if len(events) != len(prefix) + 1 or not re.fullmatch(summary, events[-1]):
        raise ValueError("invalid or extra libtest summary")
    return {"suite": "gate_twin_01_bd047", "passed": list(EXPECTED)}


def main():
    toolchain = os.environ.get("FWASTE_CARGO_TOOLCHAIN")
    gate = sys.argv[1:] == ["--bd-047"]
    if (len(sys.argv) != 1 and not gate) or (toolchain and not re.fullmatch(r"\+[A-Za-z0-9_.-]+", toolchain)):
        print("Use replay.py [--bd-047] and select Cargo with FWASTE_CARGO_TOOLCHAIN=+<toolchain>.", file=sys.stderr)
        return 2
    result = subprocess.run(
        ["timeout", "-k", "10", "1800", "cargo", *([toolchain] if toolchain else []),
         "test", "--manifest-path", "ingest/Cargo.toml", "-j", "1", "--locked", "--config",
         "profile.test.debug=false", "-p", "fwaste-ingest", "--test", "gate_twin_01_bd047",
         "--", "--test-threads", "1", "--color", "never", *(["--show-output"] if gate else [])],
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        text=True, errors="replace", timeout=1810, check=False,
    )
    try:
        if result.returncode:
            raise ValueError(f"Cargo exited {result.returncode}")
        inventory = check(result.stdout, show_output=gate)
        if gate:
            print(*gate_steps(result.stdout, os.environ.get("FWASTE_E2E_RUN_ID", "")), sep="\n")
        else:
            print(json.dumps({"command": result.args, **inventory}, sort_keys=True))
    except ValueError as exc:
        print(result.stdout[-1600:], file=sys.stderr)
        print(f"F3 replay failed. {exc}", file=sys.stderr)
        return result.returncode if result.returncode > 0 else 8
    return 0


if __name__ == "__main__":
    sys.exit(main())
