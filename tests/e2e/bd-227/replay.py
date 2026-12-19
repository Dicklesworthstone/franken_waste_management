"""Check libtest's complete single-threaded inventory before emitting the BD-227 step payload."""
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
    "gate_twin_01_f3_pass_and_both_cap_failure_paths",
    "invalid_rosters_reject_and_do_not_poison_a_valid_replay",
    "malformed_inputs_cannot_pass_the_cap",
    "margin_thresholds_never_split_a_tie_using_the_answers",
    "permutation_preserves_empty_and_tied_markets",
    "serialization_cannot_choose_the_cap_or_fallback_digest",
)


def check(transcript):
    # RCH may merge the remote stdout into stderr. Keep build diagnostics
    # separate from the stable inventory that the harness hashes.
    lines = [line.strip() for line in transcript.splitlines()]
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
    if len(sys.argv) != 1 or (toolchain and not re.fullmatch(r"\+[A-Za-z0-9_.-]+", toolchain)):
        print("BD-227 takes no arguments. Select Cargo with FWASTE_CARGO_TOOLCHAIN=+<toolchain>.",
              file=sys.stderr)
        return 2
    result = subprocess.run(
        ["timeout", "-k", "10", "1800", "cargo", *([toolchain] if toolchain else []),
         "test", "--manifest-path", "ingest/Cargo.toml", "-j", "1", "--locked", "--config",
         "profile.test.debug=false", "-p", "fwaste-ingest", "--test", "gate_twin_01_bd047",
         "--", "--test-threads", "1", "--color", "never"],
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        text=True, errors="replace", timeout=1810, check=False,
    )
    try:
        if result.returncode:
            raise ValueError(f"Cargo exited {result.returncode}")
        print(json.dumps({"command": result.args, **check(result.stdout)}, sort_keys=True))
    except ValueError as exc:
        print(result.stdout[-1600:], file=sys.stderr)
        print(f"BD-227 failed. {exc}", file=sys.stderr)
        return result.returncode if result.returncode > 0 else 8
    return 0


if __name__ == "__main__":
    sys.exit(main())
