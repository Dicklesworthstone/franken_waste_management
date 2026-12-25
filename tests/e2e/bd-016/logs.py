"""Reject missing, duplicated or damaged CLI test steps before forwarding a BD-016 log."""
import argparse
import os
from pathlib import Path
import re
import shlex
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))
from step_log import parse_step, step_candidate


# Each Rust test also validates its own envelopes, claims, receipts and
# results in the ledger. Keep the order within a test even if libtest
# changes the order of the three tests.
LIFECYCLE = [
    "forecast-register-shadow-ref-300", "forecast-register-late-horizon-ref-206",
    "forecast-register-plan-model", "forecast-register-malformed", "forecast-register-bad-digest",
    "forecast-register-commit-model", "forecast-register-idempotent-retry",
    "forecast-register-plan-base", "forecast-register-commit-base",
    "forecast-score-early-pub-ref-206", "forecast-score-preview-model",
    "forecast-score-commit-no-mandate-ref-301", "forecast-score-commit-model",
    "forecast-score-preview-base", "forecast-score-commit-base",
    "forecast-leaderboard-alpha", "forecast-leaderboard-early-cut",
]
FOLLOW = {
    "match-early": "match-follow-board",
    "match-early-monitor": "match-follow-monitor",
    "match-missing-key": "match-follow-missing",
    "match-malformed-key": "match-follow-malformed",
    "match-historical-preview": "match-follow-preview",
}
PAIRING = ["match-board", "match-monitor", "match-early", "match-historical-preview",
           "match-early-monitor", "match-missing-key", "match-malformed-key", *FOLLOW.values()] + [
    f"{name}-{reader}" for name in ("tie", "forward", "reverse", "many", "truth", "missing")
    for reader in ("board", "monitor")
]
# Each commit prints a read. The same argv runs under the original grant
# and again after its forecast.show permission has been removed.
READS = {
    "renew-admit": ("renew-show-registration", "registration-read-revoked"),
    "renew-resolve": ("renew-show-score", "score-read-revoked"),
}
REVOKED = [denied for _, denied in READS.values()]
# The grant and the record change separately. A borrowed digest can
# produce the right refusal for the wrong reason. Check the entire argv.
RENEW_FOLLOW = {
    "renew-plan": ("renew-grant",),
    "renew-grant": ("renew-replan",),
    "renew-replan": ("renew-record",),
    "renew-record": ("renew-inputs",),
    "renew-inputs": ("renew-admit", "renew-retry"),
    "renew-score": ("renew-changed-score",),
    "renew-changed-score": ("renew-rescore",),
    "renew-rescore": ("renew-resolve", "renew-resolve-again"),
    **READS,
}
RENEW = ["renew-" + name for name in (
    "plan", "grant", "replan", "record", "inputs", "admit", "retry", "show-registration",
    "score", "changed-score", "unresolved", "rescore", "resolve", "resolve-again", "show-score", "census",
)] + REVOKED
FAILURES = {
    "forecast-register-shadow-ref-300": (7, 300),
    "forecast-register-late-horizon-ref-206": (3, 206),
    "forecast-register-malformed": (2, None),
    "forecast-register-bad-digest": (7, 539),
    "forecast-score-early-pub-ref-206": (3, 206),
    "forecast-score-commit-no-mandate-ref-301": (7, 301),
    "match-historical-preview": (2, None),
    "match-missing-key": (5, None),
    "match-malformed-key": (2, None),
    "renew-grant": (7, 539), "renew-record": (7, 539), "renew-changed-score": (7, 539),
    **{name: (7, 301) for name in REVOKED},
}
GATES = {
    "forecast-register-shadow-ref-300": "GATE-AUTH-01",
    "forecast-score-commit-no-mandate-ref-301": "GATE-AUTH-01",
    "forecast-leaderboard-early-cut": "GATE-DATA-02",
    **{name: "GATE-AUTH-01" for name in REVOKED},
}


def valid_action(action):
    if not isinstance(action, dict) or set(action) != {"kind", "why", "argv"}:
        return False
    why, argv = action["why"], action["argv"]
    if (not isinstance(why, str) or not why.strip() or not isinstance(argv, list)
            or not all(isinstance(v, str) for v in argv)):
        return False
    if action["kind"] == "human":
        return not argv
    return (action["kind"] == "cmd" and bool(argv)
            and argv[0] in ("fwaste", "fwaste-verify", "fwaste-gaterun"))


def printed_action(step, argv, actions):
    commands = [a["argv"] for a in actions if a["kind"] == "cmd"]
    if len(commands) != 1:
        raise ValueError(f"{step} needs a single command to follow")
    command = commands[0]
    if step not in READS:
        return command
    caller = argv[:argv.index("--commit")]
    if (len(caller) != 7 or caller[:-1] != ["fwaste", "--world", "sim", "--principal", "agent-fcst", "--mandate"]
            or not caller[-1]):
        raise ValueError(f"{step} lost its caller")
    expected = caller + ["forecast", "show", option(argv, "--run")]
    if step == "renew-admit":
        # The key starts with the occurrence supplied on this commit.
        key = option(command, "--forecast")
        occurrence, _, digest = key.partition(":")
        if (occurrence != option(argv, "--occurrence") or not re.fullmatch(r"[a-f0-9]{32}", occurrence)
                or not re.fullmatch(r"sha256:[a-f0-9]{64}", digest)):
            raise ValueError(f"{step} lost the registered forecast")
        expected.extend(["--forecast", key])
    if command != expected:
        raise ValueError(f"{step} did not offer a read of the same run under the same authority")
    return command


def option(argv, flag):
    index = argv.index(flag)
    if argv.count(flag) != 1 or index + 1 == len(argv) or not argv[index + 1]:
        raise ValueError(f"expected a single value for {flag}")
    return argv[index + 1]


def check(raw, run, *, lifecycle_only=False):
    if not run.strip():
        raise ValueError("empty run id")
    wanted = (LIFECYCLE,) if lifecycle_only else (LIFECYCLE, PAIRING, RENEW)
    blocks = {block[0]: block for block in wanted}
    expected = iter(())
    result = []
    follow = {}
    for line in raw:
        if not step_candidate(line):
            continue
        row = parse_step(line, "BD-016")
        name = row.get("step")
        step = next(expected, None)
        if step is None:
            if not isinstance(name, str) or name not in blocks:
                raise ValueError(f"unexpected block starting at {name!r}")
            expected = iter(blocks.pop(name))
            step = next(expected)
        if name != step:
            raise ValueError(f"expected {step}, got {name!r}")
        status, refusal = FAILURES.get(step, (0, None))
        command = row.pop("command", "")
        digest = row.pop("envelope_digest", "")
        actions = row.pop("next_actions", None)
        gate = GATES.get(step, "GATE-FCST-01")
        bead = "BD-033" if step in REVOKED else "BD-016"
        argv = shlex.split(command) if isinstance(command, str) else []
        if (row != dict(log="ADR-VER-04", gate=gate, bead=bead, run_id=run, step=step,
                        exit_code=status, refusal_codes=[f"FWASTE-REF-{refusal}"] if refusal else [])
                or argv[:1] != ["fwaste"] or "forecast" not in argv
                or not isinstance(digest, str) or not re.fullmatch("sha256:[a-f0-9]{64}", digest)
                or not isinstance(actions, list) or (status and not actions)
                or not all(valid_action(a) for a in actions)):
            raise ValueError(f"{step} has invalid command, run, result or remedy")
        if step in FOLLOW:
            flag = "--as-of" if step == "match-historical-preview" else "--as-known-at"
            if (argv.count(flag) != 1 or argv[-1] == flag
                    or argv.count("--as-of") + argv.count("--as-known-at") != 1):
                raise ValueError(f"{step} needs exactly one {flag} cut")
            cut = argv[argv.index(flag) + 1]
            commands = [a["argv"] for a in actions if a["kind"] == "cmd"]
            if (len(commands) != 1 or commands[0][-2:] != ["--as-known-at", cut]
                    or commands[0].count("--as-known-at") != 1 or "--as-of" in commands[0]):
                raise ValueError(f"{step} lost its observation cut")
            follow[FOLLOW[step]] = commands[0]
        if step in RENEW_FOLLOW:
            offered = printed_action(step, argv, actions)
            for target in RENEW_FOLLOW[step]:
                follow[target] = offered
        if step in follow and argv != follow[step]:
            raise ValueError(f"{step} did not execute the printed recovery command")
        if refusal == 539:
            commit = argv.index("--commit")
            preview = argv[:commit] + ["--plan"] + argv[commit + 2:]
            if not any(a["kind"] == "cmd" and a["argv"] == preview for a in actions):
                raise ValueError(f"{step} lost the preview of its own inputs and authority")
        result.append(line)
    if blocks or next(expected, None) is not None:
        raise ValueError(f"incomplete forecast transcript after {len(result)} steps")
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--lifecycle-only", action="store_true")
    args = parser.parse_args()
    try:
        lines = check(sys.stdin.read().splitlines(), os.environ["FWASTE_E2E_RUN_ID"],
                      lifecycle_only=args.lifecycle_only)
    except (KeyError, TypeError, ValueError) as error:
        print(f"BD-016 verification failed. {error}. Re-run the complete CLI test.", file=sys.stderr)
        sys.exit(8)
    print(*lines, sep="\n")
