"""Recompute BD-228 response pins offline. Never write step logs or runner captures."""
import json
import os
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import replay


def mirror_reply(state):
    result = replay.reference.decision(state)
    triples = [[r["distinct_pairs"], r["determinate"], r["wrong"]] for r in result["draws"]]
    reply = dict(diagnostic_only=True, draws=triples, report=result["report"])
    return replay.predictions.encode(replay.f3.wire.success("twin-f3-eval", reply)) + b"\n"


def digests():
    # Exercise the public review CLI against responses computed solely
    # from the ordinal benchmark. Running the installed binary is a
    # separate check and must agree on every byte of both responses.
    previous = Path.cwd()
    pins = {}
    with tempfile.TemporaryDirectory(prefix="regional-review-", dir=os.environ.get("CARGO_TARGET_TMPDIR")) as work:
        try:
            os.chdir(work)
            replay.seed()
            for step in replay.steps():
                name = step["step"]
                if name in ("mirror-mi", "mirror-nc"):
                    raw = mirror_reply(name[-2:].upper())
                else:
                    command = shlex.split(step["command"])
                    command[0] = sys.executable
                    command[3] = str(replay.ROOT / command[3])
                    answer = subprocess.run(command, capture_output=True, stdin=subprocess.DEVNULL, timeout=60)
                    if answer.returncode != step["exit_code"]:
                        raise ValueError(f"{name} exited {answer.returncode}")
                    raw = answer.stdout
                env = replay.f3.wire.parse(raw)
                codes, actions = replay.harness.evidence(env)
                if ((env["verb"], env["exit"], codes, actions) !=
                        (step["verb"], step["exit_code"], step["refusal_codes"], step["next_actions"])):
                    raise ValueError(f"unexpected regional response at {name}")
                replay.consume(name, raw)
                pins[name] = replay.predictions.pin(raw)
        finally:
            os.chdir(previous)
    if len(pins) != 27 or pins["compare"] != pins["recover"] or pins["cap"] != pins["restore-cap"]:
        raise ValueError("incomplete regional review or failed recovery")
    return pins


if __name__ == "__main__":
    print(json.dumps(digests()))
