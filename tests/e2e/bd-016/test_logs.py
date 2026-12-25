"""Pass a real BD-016 run ID and its complete log on stdin. Challenge both grant changes."""
import json
import shlex
import sys
from copy import deepcopy
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from logs import check


def challenge(lines, run):
    original = check(lines, run)
    if len(original) != 59:
        raise AssertionError("expected 17 lifecycle, 24 comparison and 18 renewal steps")
    try:
        rows = [json.loads(line) for line in original]
    except json.JSONDecodeError as error:
        raise AssertionError("the checker forwarded a malformed step") from error
    index = {row["step"]: i for i, row in enumerate(rows)}
    first = index["forecast-register-shadow-ref-300"]
    lifecycle = original[first:first + 17]
    if check(lifecycle, run, lifecycle_only=True) != lifecycle:
        raise AssertionError("the standalone lifecycle changed")
    trials = 0

    def reject(bad, defect):
        nonlocal trials
        if bad == original:
            raise AssertionError(f"ineffective control for {defect}")
        try:
            check(bad, run)
        except ValueError:
            trials += 1
        else:
            raise AssertionError(f"accepted {defect}")

    for name, i in index.items():
        reject(original[:i] + original[i + 1:], f"missing {name}")
        reject(original[:i] + [original[i]] + original[i:], f"repeated {name}")

    # Substitute a different real approval. Leave every exit and remedy
    # alone, including any instructions to re-plan after a refusal.
    for target, donor in [
        ("grant", "record"), ("record", "grant"), ("admit", "grant"), ("retry", "grant"),
        ("changed-score", "resolve"), ("resolve", "changed-score"), ("resolve-again", "changed-score"),
    ]:
        i = index["renew-" + target]
        command = shlex.split(rows[i]["command"])
        other = shlex.split(rows[index["renew-" + donor]]["command"])
        at = command.index("--commit") + 1
        token = other[other.index("--commit") + 1]
        if command[at] == token:
            raise AssertionError(f"{target} and {donor} unexpectedly shared a plan")
        command[at] = token
        bad = original.copy()
        bad[i] = json.dumps({**rows[i], "command": shlex.join(command)})
        reject(bad, f"borrowed approval for {target}")

    for commit, read, revoked in [
        ("renew-admit", "renew-show-registration", "registration-read-revoked"),
        ("renew-resolve", "renew-show-score", "score-read-revoked"),
    ]:
        for name in (read, revoked):
            i = index[name]
            row = rows[i]
            for key, value in [
                ("bead", "BD-033" if name == read else "BD-016"),
                ("gate", "GATE-FCST-01" if name == revoked else "GATE-AUTH-01"),
                ("exit_code", 0 if name == revoked else 7),
                ("command", row["command"] + " --plan"),
                ("refusal_codes", ["FWASTE-REF-539"]),
            ]:
                bad = original.copy()
                bad[i] = json.dumps({**row, key: value})
                reject(bad, f"changed {key} for {name}")

        # Changing the offered command and both invocations together must
        # still fail. The caller and ledger come from the original commit.
        for flag in ["--mandate", "--principal", "--world", "show"] + (["--forecast"] if commit == "renew-admit" else []):
            bad = original.copy()
            offered = deepcopy(rows[index[commit]])
            argv, = [a["argv"] for a in offered["next_actions"] if a["kind"] == "cmd"]
            argv[argv.index(flag) + 1] = "other"
            bad[index[commit]] = json.dumps(offered)
            for name in (read, revoked):
                bad[index[name]] = json.dumps({**rows[index[name]], "command": shlex.join(argv)})
            reject(bad, f"substituted {flag} after {commit}")
    return trials


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("expected the original forecast run ID")
    print(f"BD-016 rejected {challenge(sys.stdin.read().splitlines(), sys.argv[1])} changed transcripts")
