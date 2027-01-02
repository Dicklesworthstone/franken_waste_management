"""BD-228. Exercise the independent archive, actual mirror and offline reader."""
import json
import os
from pathlib import Path
import shlex
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(HERE))
import archives
import predictions
import reference

sys.path.insert(0, str(HERE.parent / "bd-227"))
import registered
import harness
import f3
import f3_commitment as reg

INPUTS = [
    "tests/e2e/bd-228/run.sh", "tests/e2e/bd-228/replay.py", "tests/e2e/bd-228/archives.py",
    "tests/e2e/bd-228/predictions.py", "tests/e2e/bd-228/reference.py",
    "tests/e2e/bd-227/registered.py", "tests/e2e/bd-227/native.py",
    "tests/e2e/harness.py", "tests/e2e/step_log.py", "registries/refusals.toml",
    "tools/decision_checks/f3_review.py", "tools/decision_checks/f3_commitment.py",
    "tools/decision_checks/f3_audit.py", "tools/decision_checks/test_resampling.py",
    "tools/decision_checks/diagnostic.py", "tools/decision_checks/f3.py",
    "tools/decision_checks/mirror_wire.py", "tools/decision_checks/bootstrap.py",
    "tools/decision_checks/bootstrap_reference.py", "tools/decision_checks/e124.py",
    "tools/decision_checks/measurement.py", "tools/week1_capture/ghgrp.py",
    "tools/week1_capture/payload.py", "tools/week1_capture/warcread.py", "bin/fwaste-mirror",
]

# Separate archive controls include correctly pinned but ineligible releases.
# An unapproved swap, by contrast, must fail the original release pin.
LATE = "sha256:b2752158ab451fbb1fc73087eb781abdc0523c6e8db90066b84ab2fb0a402e4d"
RELEASES = {
    "renamed": "sha256:6cb93c088415f6bb73e3ec1d26c30cb2e53af809f0f046f5718777cdeedf45e3",
    "missing": "sha256:e9128ad797a6326983d2cfa675d5f0bef41717356ecd0a042b24412167f96747",
    "repeated": "sha256:2ad8baec2118419b8a0861e088fbac70524eb4b3cb125d1c51742c5226d11b92",
    "stale": "sha256:29fbc9d67bc8075516c4fcec70e54d2160b7d97f89ed383267905d1cc1bcd9f3",
    "shared": "sha256:dc6407f06d20823cb637420b0c9382f4086f38a1abf655688af0e5888a6409e9",
}
LABELS = "Use independent holdout evidence and retain all shared-source exclusions."
FRESH = "Use a review cut covered by the authorized original release."
RIGHTS = "Supply authorization already in force at registration and still valid at review."
MIRROR = registered.MIRROR + " --compare-pairs"
CLI = ["python3", "-I", "-B", "tools/decision_checks/f3_review.py"]


def steps():
    def row(name, verb, argv, code=None, action=None):
        status = {None: 0, 216: 4, 250: 7, 251: 3, 231: 4, 530: 8, 531: 8}[code]
        return dict(bead="BD-228", step=name, verb=verb, command=shlex.join(argv), exit_code=status,
                    refusal_codes=[] if not code else [f"FWASTE-REF-{code}"],
                    next_actions=[] if not code else [dict(kind="human", argv=[], why=action)])

    def entry(name, op, code=None, action=None, *, state="MI", forecast=None, release=None,
              approved=True, late=False, by=archives.ARCHIVE_CUT, report=None, copy=None):
        argv = [*CLI, op, forecast or state + ".predictions"]
        if op != "freeze":
            _, _, receipt_pin, labels_pin = archives.PINS[state]
            if approved:
                argv.extend(["--receipt", "late.receipt" if late else state + ".receipt",
                             "--receipt-pin", LATE if late else receipt_pin, "--registered-by", by])
            argv.extend(["--labels", (release or state) + ".labels", "--labels-pin", RELEASES.get(release, labels_pin),
                         "--as-of", archives.REVIEW_CUT])
        if op == "review":
            argv.extend(["--report", report or state + ".mirror"])
            if copy:
                argv.extend(["--check-review", copy])
        return row(name, "reference.f3-" + op, argv, code, action)

    yield entry("freeze-mi", "freeze")
    yield entry("early-label", "freeze", 531, reg.REBUILD, forecast="early.predictions")
    yield entry("unsealed", "join", 216, reg.WITNESS, approved=False)
    yield entry("late-authorization", "join", 250, RIGHTS, late=True)
    yield entry("late-cut", "join", 216, reg.WITNESS, by="2026-03-11T00:00:00Z")
    for change in ("endpoint", "geometry", "flag", "lost"):
        action = reg.REPLAY if change in ("endpoint", "geometry") else reg.REBUILD
        yield entry(change, "join", 531, action, forecast=change + ".predictions")
    for change in ("renamed", "missing", "repeated"):
        yield entry(change, "join", 531, reg.REPLAY, release=change)
    yield entry("swapped", "join", 530, reg.REPLAY, release="swapped")
    yield entry("stale", "join", 231, FRESH, release="stale")
    yield entry("shared", "join", 251, LABELS, release="shared")
    yield entry("join-mi", "join")
    yield row("mirror-mi", "mirror.twin-f3-eval", shlex.split(MIRROR))
    yield entry("compare", "review")
    yield entry("changed-draw", "review", 531, f3.PAIR_REMEDY, report="changed.mirror")
    yield entry("missing-pair", "review", 531, reg.REPLAY, copy="incomplete.review")
    yield entry("recover", "review", copy="MI.review")
    yield entry("freeze-nc", "freeze", state="NC")
    yield entry("join-nc", "join", state="NC")
    yield row("mirror-nc", "mirror.twin-f3-eval", shlex.split(MIRROR))
    yield entry("cap", "review", state="NC")
    yield entry("withdrawal", "review", 531, reg.REPLAY, state="NC", copy="narrow.review")
    yield entry("restore-cap", "review", state="NC", copy="NC.review")


def registration():
    return dict(id="e2e:bd-228", gate="GATE-TWIN-01", milestone="M1", rung="ST", **{"class": "cap"},
                timeout_secs=680, argv=["bash", INPUTS[0], "--registered"], inputs=INPUTS, steps=list(steps()))


def save(name, value):
    with Path(name).open("xb") as dest:
        dest.write(value if isinstance(value, bytes) else predictions.encode(value) + b"\n")


def seed():
    for state in ("MI", "NC"):
        save(state + ".predictions", predictions.predictions(state))
        save(state + ".receipt", archives.receipt(state))
        save(state + ".labels", archives.labels(state))
    save("late.receipt", dict(archives.receipt("MI"), authorized_at="2026-03-11T00:00:00Z"))
    for change in ("early", "endpoint", "geometry", "flag", "lost"):
        source = predictions.predictions("MI")
        row = source["markets"][-1]
        if change == "early":
            row["holdout_scarcity_rank"] = 20
        elif change == "endpoint":
            row["twin_life"]["lo"] = "61.01"
        elif change == "geometry":
            row["geometry_digest"] = predictions.token("moved")
        elif change == "flag":
            row["is_holdout_state"] = False
        else:
            row["unknowns"] = []
        save(change + ".predictions", source)
    for change in (*RELEASES, "swapped"):
        source = archives.labels("MI")
        ranks = source["ranks"]
        if change == "renamed":
            ranks[0]["market_id"] = "one"
        elif change == "missing":
            ranks.pop()
        elif change == "repeated":
            ranks[0]["market_id"] = "02"
        elif change == "stale":
            source["fresh_until"] = "2026-12-01T00:00:00Z"
        elif change == "shared":
            source["lineage"] = predictions.token("baseline/root")
        else:
            ranks[0]["rank"], ranks[1]["rank"] = 2, 1
        save(change + ".labels", source)


def consume(name, raw):
    """Pass only the original replies to later steps. Retain edits in distinct files."""
    if name in ("freeze-mi", "freeze-nc"):
        state = name[-2:].upper()
        request = f3.wire.parse(raw)["result"]["result"]
        if (request["predictions_sha256"], request["commitment"]) != archives.PINS[state][:2]:
            raise ValueError("changed pre-label request")
    if name in ("mirror-mi", "mirror-nc"):
        state = name[-2:].upper()
        save(state + ".mirror", raw)
        if state == "MI":
            changed = f3.wire.parse(raw)
            changed["result"]["draws"][17][2] += 1
            save("changed.mirror", changed)
    if name in ("compare", "cap"):
        state = "MI" if name == "compare" else "NC"
        checked = f3.wire.parse(raw)
        review = checked["result"]["result"]
        reference.compare(state, review)
        save(state + ".review", raw)
        if state == "MI":
            review["pairs"].pop()
            save("incomplete.review", checked)
        else:
            review["report"]["gate_outcome"]["fallback"]["withdrawn_outputs"].pop()
            save("narrow.review", checked)


def mirror_input(join):
    row = f3.wire.parse(join)["result"]["result"]
    payload = predictions.encode(row["markets"])
    if predictions.pin(payload) != row["joined_sha256"]:
        raise ValueError("changed input to the mirror")
    return payload


def exercise(binary, record, outputs):
    before = predictions.pin(Path(binary).read_bytes())
    original = Path.cwd()
    with tempfile.TemporaryDirectory(prefix="bd-228-", dir=os.environ.get("CARGO_TARGET_TMPDIR")) as work:
        try:
            os.chdir(work)
            Path("tools").symlink_to(ROOT / "tools", target_is_directory=True)
            seed()
            for step in steps():
                name = step["step"]
                argv = shlex.split(step["command"])
                data = None
                if step["verb"] == "mirror.twin-f3-eval":
                    argv[0] = binary
                    data = mirror_input(outputs["join-" + name[-2:]])
                start = time.monotonic_ns()
                # Offline review enumerates all 200 resamples independently.
                # The production mirror still enforces its own draw budget.
                limit = 60 if step["verb"] == "reference.f3-review" else 20
                code, raw, err, expired = harness.run(argv, limit, input_bytes=data)
                elapsed = (time.monotonic_ns() - start) // 1_000_000
                if expired or code != step["exit_code"]:
                    raise ValueError(f"{name} returned {code}, expected {step['exit_code']}: {err[-240:]!r}")
                record(name, raw, elapsed)
                consume(name, raw)
        finally:
            os.chdir(original)
    if predictions.pin(Path(binary).read_bytes()) != before:
        raise ValueError("installed mirror changed during BD-228")
    if outputs["cap"] != outputs["restore-cap"]:
        raise ValueError("changed fallback after recovery")


if __name__ == "__main__":
    if sys.argv[1:] == ["--registration"]:
        print(json.dumps(registration(), indent=2))
    elif sys.argv[1:] == ["--registered"]:
        try:
            registered.collect(list(steps()), exercise)
        except (ValueError, OSError, KeyError, TypeError, IndexError, RecursionError) as error:
            print(f"BD-228: {error}. Recheck the retained inputs and run the complete dated review.", file=sys.stderr)
            sys.exit(8)
    else:
        sys.exit("supply --registration or --registered")
