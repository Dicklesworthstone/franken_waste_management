"""BD-229. Compare the installed mirror's 58,000 draws with the independent market calculation."""
from hashlib import sha256
from itertools import combinations
import json
from pathlib import Path
import shlex
import sys
import time

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "bd-227"))
import registered
import native
import f3
import harness

# Digest of the 290 ordered step names and hashes of the actual request bytes.
# Recomputed independently with tagged rows in test_resampling.cases.
INPUT_SHA256 = "bd32db6cba3a26ecb2a14bfd7dcc4f7c877f164dcd5ffec452d1e58c7884e976"
PIN = "9f4e49818f0c55cb0622f839a688ed6744993c5f3593019416eed7590e7bbb42"
CHECK = ["python3", "-I", "-B", "tools/decision_checks/diagnostic.py", "f3", "--markets",
         registered.MARKETS, "--report", "-", "--compare-pairs", "--wire", "--expected-sha256", PIN]
INPUTS = [
    "tests/e2e/bd-229/run.sh", "tests/e2e/bd-229/pair_replay.py",
    "tests/e2e/bd-227/registered.py", "tests/e2e/bd-227/native.py", registered.MARKETS,
    "tests/e2e/harness.py", "tests/e2e/step_log.py", "registries/refusals.toml",
    "tools/decision_checks/diagnostic.py", "tools/decision_checks/f3.py",
    "tools/decision_checks/mirror_wire.py", "tools/decision_checks/bootstrap.py",
    "tools/decision_checks/bootstrap_reference.py", "tools/decision_checks/e124.py",
    "tools/decision_checks/measurement.py", "tools/week1_capture/ghgrp.py",
    "tools/week1_capture/payload.py", "tools/week1_capture/warcread.py", "bin/fwaste-mirror",
]


def families():
    source = f3.wire.parse((registered.HERE / "markets.json").read_bytes())
    cases = dict(native.boundaries(source))
    return dict(order=source, ties=cases["tied_margin"], missing=cases["five_missing"],
                equal=cases["equal_ranks"], empty=cases["empty"])


def rosters():
    cases = families()
    for family, rows in cases.items():
        for offset in range(f3.SIZE):
            yield f"{family}-{offset:02}", family, rows[-offset:] + rows[:-offset]
    for i, j in combinations(range(f3.SIZE), 2):
        rows = cases["order"].copy()
        rows[i], rows[j] = rows[j], rows[i]
        yield f"swap-{i:02}-{j:02}", "order", rows


def registration():
    steps = [dict(bead="BD-229", step=name, command=registered.MIRROR + " --compare-pairs",
                  verb="mirror.twin-f3-eval", exit_code=0, refusal_codes=[], next_actions=[])
             for name, _, _ in rosters()]
    for name in ("compare", "altered-draw", "recover"):
        fault = name == "altered-draw"
        steps.append(dict(bead="BD-229", step=name, command=shlex.join(CHECK), verb="reference.f3",
                          exit_code=8 if fault else 0, refusal_codes=["FWASTE-REF-531"] if fault else [],
                          next_actions=[dict(kind="human", argv=[], why=f3.PAIR_REMEDY)] if fault else []))
    return dict(id="e2e:bd-229", gate=registered.GATE, milestone="M1", rung="ST", **{"class": "cap"},
                timeout_secs=780, argv=["bash", "tests/e2e/bd-229/run.sh", "--registered"],
                inputs=INPUTS, steps=steps)


def expected(case):
    rows = f3.roster(f3.canonical(case))
    report, _ = f3.evaluate(rows)
    draws = list(f3.triples(f3.pairs(rows, "twin_life")))
    result = dict(diagnostic_only=True, draws=draws, report=report)
    return f3.canonical(f3.wire.success("twin-f3-eval", result)) + b"\n"


def alter(raw):
    """Increasing this one count changes neither ordered quantile."""
    env = f3.wire.parse(raw)
    env["result"]["draws"][17][2] += 1
    return f3.canonical(env) + b"\n"


def verify_inputs(requests):
    digest = sha256()
    for name, pin in requests:
        digest.update(name.encode("ascii") + b"\0" + pin)
    if digest.hexdigest() != INPUT_SHA256:
        raise ValueError("changed BD-229 input roster or order")


def exercise(binary, record, outputs):
    answers = {name: expected(case) for name, case in families().items()}
    before = sha256(Path(binary).read_bytes()).digest()
    requests = []
    for name, family, rows in rosters():
        data = f3.canonical(rows)
        started = time.monotonic_ns()
        code, raw, err, timeout = harness.run(
            [binary, "twin-f3-eval", "--markets", "/dev/stdin", "--compare-pairs"], 15, input_bytes=data
        )
        duration = (time.monotonic_ns() - started) // 1_000_000
        if timeout or code:
            raise ValueError(f"{name} returned {code}: {raw[-1200:]!r} {err[-300:]!r}")
        requests.append((name, sha256(data).digest()))
        if raw != answers[family]:
            try:
                f3.check(data, raw, compare_pairs=True)
            except f3.Refusal as error:
                raise ValueError(f"{name}: {error}. {error.remedy}") from error
            raise ValueError(f"changed normalized response at {name}")
        record(name, raw, duration)
    verify_inputs(requests)
    if sha256(Path(binary).read_bytes()).digest() != before:
        raise ValueError("installed mirror changed during BD-229")
    original = outputs["order-00"]
    registered.verify(CHECK, original, alter(original), "altered-draw", record)


if __name__ == "__main__":
    if sys.argv[1:] == ["--registration"]:
        print(json.dumps(registration(), indent=2))
    elif sys.argv[1:] == ["--registered"]:
        try:
            registered.collect(registration()["steps"], exercise)
        except (ValueError, OSError, KeyError, TypeError, AttributeError, IndexError, RecursionError) as error:
            print(f"BD-229: {error}. Keep the direct result and retry with the approved inputs.", file=sys.stderr)
            sys.exit(8)
    else:
        sys.exit("supply --registration or --registered")
