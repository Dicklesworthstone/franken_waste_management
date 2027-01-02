"""Check original BD-229 worker replies against the positional oracle and the public checker."""
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import pair_replay as replay
import reference
import f3
import test_resampling as oracle


def responses():
    cases = replay.families()
    requests = []
    answers = {}
    # Derive both the input bytes and all 200 triples from the labelled
    # test cases, independently of the registered loop over permutations.
    for kind, change, tagged in oracle.cases(with_ids=True):
        if kind == "swap":
            family = "order"
            name = f"swap-{change[0]:02}-{change[1]:02}"
        else:
            family = kind
            name = f"{kind}-{change:02}"
        case = [cases[family][int(key.split(":")[1]) - 1] for key, _ in tagged]
        requests.append((name, sha256(f3.canonical(case)).digest()))
        if family not in answers:
            ordered = [row for _, row in sorted(tagged)]
            draws = [oracle.direct(ordered, sample) for sample in oracle.schedule()]
            report, _ = f3.evaluate(f3.roster(f3.canonical(case)))
            result = dict(diagnostic_only=True, draws=draws, report=report)
            answers[family] = reference.encode(f3.wire.success("twin-f3-eval", result))
        yield name, answers[family]
    replay.verify_inputs(requests)
    original = answers["order"]
    changed = replay.alter(original)
    for name, raw, code in (("compare", original, 0), ("altered-draw", changed, 8), ("recover", original, 0)):
        command = [sys.executable, "-I", "-B", "tools/decision_checks/check.py", *replay.CHECK[4:]]
        out = subprocess.run(command, input=raw, capture_output=True, timeout=35, cwd=HERE.parents[2])
        if out.returncode != code:
            raise ValueError(f"unexpected comparison exit at {name}: {out.returncode}")
        yield name, out.stdout


def digests():
    return {name: "sha256:" + sha256(raw).hexdigest() for name, raw in responses()}


def check(stream, run_id):
    reference.check_frames(stream, run_id, "cli_end_to_end_bd_229_pair_comparison", "BD229-OUTPUT",
                           digests(), replay.registration()["steps"])


if __name__ == "__main__":
    if len(sys.argv) == 1:
        print(json.dumps(digests()))
    elif len(sys.argv) == 3 and sys.argv[1] == "--check":
        try:
            check(sys.stdin.read(), sys.argv[2])
        except (ValueError, OSError, KeyError, TypeError, subprocess.SubprocessError) as error:
            print(f"BD-229: {error}. Supply the original --show-output transcript and a fresh directory.",
                  file=sys.stderr)
            sys.exit(8)
    else:
        sys.exit("supply --check RUN_ID with the original test output, or omit both to compute expected digests")
