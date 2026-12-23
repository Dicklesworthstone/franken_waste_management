"""GATE-VERIFY-03 checks the five BD-023 controls before forwarding their logs.
Retire this check when the runner enforces the same inventory and paired stdout.
"""
import hashlib
import os
from pathlib import Path
import re
import shlex
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from step_log import parse_step, step_candidate


EXPECTED = {
    "verb_list": (0, [], ["robot-docs", "verb", "list"]),
    "planted_typo": (2, [], ["gate", "stats"]),
    "expected_refusal": (2, ["FWASTE-REF-535"], ["gym", "baselines"]),
    "masked_refusal": (0, ["FWASTE-REF-535"], ["gym", "baselines"]),
    "deadline": (124, [], ["sleep", "30"]),
}


def check(lines, run):
    if not run.strip():
        raise ValueError("missing run id")
    controls = {}
    executables = set()
    accepted = []
    for raw in lines:
        if not step_candidate(raw):
            continue
        row = parse_step(raw, "BD-023")
        name = row.get("step")
        if not isinstance(name, str) or name not in EXPECTED or name in controls:
            raise ValueError(f"unexpected or repeated step {name!r}")
        status, refusals, words = EXPECTED[name]
        command = row.pop("command", None)
        digest = row.pop("envelope_digest", None)
        actions = row.pop("next_actions", None)
        if (row != dict(log="ADR-VER-04", gate="GATE-VERIFY-03", bead="BD-023", step=name,
                        run_id=run, exit_code=status, refusal_codes=refusals)
                or not isinstance(command, str) or not command.strip()
                or not isinstance(digest, str) or not re.fullmatch(r"sha256:[0-9a-f]{64}", digest)
                or not isinstance(actions, list)):
            raise ValueError(f"invalid result for {name}")
        argv = shlex.split(command)
        if name == "deadline":
            if argv != words or digest != "sha256:" + hashlib.sha256(b"").hexdigest():
                raise ValueError("changed timeout control")
        else:
            if name == "masked_refusal":
                if argv[:4] != ["sh", "-c", '"$@" | cat', "pipeline"]:
                    raise ValueError("missing pipeline")
                argv = argv[4:]
            if (not argv or Path(argv[0]).name != "fwaste"
                    or argv[1:] != [*words, "--as-of", "2026-12-01T00:00:00Z"]):
                raise ValueError(f"wrong command for {name}")
            executables.add(argv[0])
        # The Rust integration test checks stderr. Keep its recovery intact across transport.
        if name in ("verb_list", "deadline"):
            if actions:
                raise ValueError(f"spurious recovery for {name}")
        else:
            listing = ["fwaste", "robot-docs", "verb", "list"]
            want = ([[], ["fwaste", "gate", "status"], listing] if name == "planted_typo"
                    else [[*listing, "--milestone", "M0"]])
            if len(actions) != len(want) or not all(
                    isinstance(a, dict) and a.keys() == {"kind", "argv", "why"}
                    and a["kind"] == ("cmd" if args else "human") and a["argv"] == args
                    and isinstance(a["why"], str) and a["why"].strip()
                    for a, args in zip(actions, want)):
                raise ValueError(f"missing recovery for {name}")
        controls[name] = (digest, actions)
        accepted.append(raw)
    if missing := EXPECTED.keys() - controls.keys():
        raise ValueError(f"missing steps {sorted(missing)}")
    if len(executables) != 1:
        raise ValueError("different CLI paths in one run")
    if controls["expected_refusal"] != controls["masked_refusal"]:
        raise ValueError("the pipeline changed the refusal")
    return accepted


if __name__ == "__main__":
    try:
        rows = check(sys.stdin.read().splitlines(), os.environ["FWASTE_E2E_RUN_ID"])
    except (ValueError, KeyError, RecursionError) as exc:
        print(f"bd-023: {exc}", file=sys.stderr)
        sys.exit(8)
    print(*rows, sep="\n")
