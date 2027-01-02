"""Reopen the two restored releases with the installed mirror and retain every original response."""
from hashlib import sha256
import json
import os
from pathlib import Path
import shlex
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from proof import BEFORE, CUT, FIRST, SECOND, PREFIX, SOURCE, TRIAL, WORK
import admission
from admission import canonical, require
import harness
from mirror_steps import check_reply
from step_log import capture_steps, distinct

GATE = "GATE-DATA-05"
BASE = "sha256:6d391b1a72a6cfdd46ecd00c6c85b599481c765b0630de25a165c3797151b0bc"
SNAPSHOTS = {"first": "3377b7386c8b4634e9a23db4cd04a4040f69d334ad106e9757b22424bdb62e04",
             "later": "ace97f131f89e6fae2c15800181084bda108ef03d15eb3d50539bfc411377544"}
INPUTS = ["evidence/bootstrap/BD-000/" + name for name in ("MANIFEST.sha256", "WARC.sha256", "report.json")] + [
    "registries/refusals.toml", "tests/e2e/bd-001/admission.py", "tests/e2e/mirror_steps.py",
    "tests/e2e/step_log.py", "tests/e2e/harness.py", "tests/e2e/bd-200/answers.sha256",
] + ["tests/e2e/bd-200/" + name for name in ("proof.py", "registered.py", "outage.py", "repeated.py")] + [
    "tools/week1_capture/" + name for name in ("admission.py", "stage.py", "payload.py", "warcread.py",
                                             "refresh.py", "ghgrp.py", "report.py", "inventory.toml")
] + ["bin/fwaste-mirror"]


def calls():
    yield "drill", ["python3", "-I", "-B", "tests/e2e/bd-200/proof.py"], None
    faults = ["--store", TRIAL / "restored"]
    restored = ["--store", TRIAL / "both-restored"]
    for name, at, refusal in (("outage", "2026-12-02T12:00:00Z", 256), ("column", "2026-12-02T12:00:02Z", 254)):
        yield name, ["fwaste-mirror", "read", *faults, "--source", SOURCE, "--as-known-at", at,
                     "--out", WORK / (name + ".bin")], refusal
    yield "expired", ["fwaste-mirror", "backup", *faults, "--lease-id", "bd-200-local",
                      "--at", "2026-12-02T12:00:02Z", "--dest", WORK / "expired"], 511
    for name, cut in (("previous", BEFORE), ("complete", CUT)):
        yield name, ["fwaste-mirror", "snapshots", *restored, "--as-known-at", cut], None
    for name, snap, at in (("early", SECOND, BEFORE), ("first", FIRST, CUT), ("later", SECOND, CUT)):
        yield name, ["fwaste-mirror", "read", *restored, "--source", SOURCE, "--snapshot-id", snap,
                     "--as-known-at", at, "--out", WORK / (name + ".bin")], 253 if name == "early" else None
    yield "no-grant", ["fwaste-mirror", "export-catalog", *restored, "--as-known-at", CUT,
                       "--out", WORK / "catalog"], 250


def expected(name, argv, refusal):
    verb = None if name == "drill" else "mirror." + argv[1]
    row = dict(bead="BD-200", step=name, command=shlex.join(list(map(str, argv))), verb=verb,
               exit_code=0, refusal_codes=[], next_actions=[])
    if refusal:
        code, args, why = {
            250: (7, [], "Run fwaste-mirror lint-rights on the same store and cut. Check the source, registered "
                  "release, tier and local use before exporting a new catalog."),
            253: (5, ["fwaste", "source", "status", SOURCE], "`fwaste source status <src>`"),
            254: (4, [], "Run fwaste-mirror quarantine on the same store and cut. Inspect the schema and "
                  "revalidate the parser before reading this release."),
            256: (5, [], "Run fwaste-mirror quarantine on the same store and cut. Retry the failed or "
                  "incomplete fetch before treating this release as complete."),
            511: (5, [], "reference reads `Expired`; no cache fallback"),
        }[refusal]
        row.update(exit_code=code, refusal_codes=[f"FWASTE-REF-{refusal}"],
                   next_actions=[dict(kind="cmd" if args else "human", argv=args, why=why)])
    return row


def registration():
    return dict(id="e2e:bd-200", gate=GATE, milestone="M0", rung="FI", **{"class": "exit"},
                argv=["bash", "tests/e2e/bd-200/run.sh", "--registered"], timeout_secs=1200,
                inputs=INPUTS, steps=[expected(*spec) for spec in calls()])


def check(name, args, refusal, raw, row):
    if name == "drill":
        return
    body = json.loads(raw, object_pairs_hook=distinct)
    result = check_reply(name, args, body, raw, row["exit_code"], row["next_actions"], refusal,
                         SOURCE if refusal and name != "expired" else None, None)
    date = {"first": "2026-12-01", "later": "2026-12-20"}.get(name, "2026-12-02")
    require(body["as_of"] == (CUT if name == "no-grant" else date + "T00:00:00Z")
            and body["next_actions"] == row["next_actions"]
            and [f["code"] for f in body["refusals"]] == row["refusal_codes"], f"wrong recovery at {name}")
    if refusal:
        target = Path(args[-1])
        require(not target.exists() and not target.is_symlink(), f"denied read or export wrote {target}")
    elif name in ("previous", "complete"):
        snapshots = result["snapshots"]
        size, cut, prefix = (21, BEFORE, BASE) if name == "previous" else (42, CUT, PREFIX)
        require(len(snapshots) == size and admission.prefix(snapshots) == prefix, f"changed release at {name}")
        admission.verify(result, snapshots, cut)
    else:
        snap = result["snapshot"]
        require(sha256(canonical(snap)).hexdigest() == SNAPSHOTS[name], f"changed citation at {name}")
        target = Path(args[-1])
        admission.verify_read(result, snap, CUT, target)
        with target.open("rb") as source:
            admission.check_body(snap, source)


def run():
    run_id = os.environ["FWASTE_E2E_RUN_ID"]
    binary = Path(os.environ["FWASTE_MIRROR"])
    require(binary.is_absolute() and binary.is_file() and not binary.is_symlink() and os.access(binary, os.X_OK),
            "select an installed mirror by its absolute path")
    require(run_id.strip() and not WORK.parent.is_symlink(), "supply a private data root and run ID")
    WORK.parent.mkdir(mode=0o700, exist_ok=True)
    WORK.mkdir(mode=0o700)
    outputs, lines = {}, []
    expected_lines = Path(__file__).with_name("answers.sha256").read_text(encoding="ascii").splitlines()
    require(len(expected_lines) == len(list(calls())), "incomplete BD-200 answer set")
    for (name, args, refusal), pin in zip(calls(), expected_lines):
        row = expected(name, args, refusal)
        verb = row.pop("verb")
        command = [str(binary) if verb else sys.executable, *map(str, args[1:])]
        start = time.monotonic_ns()
        status, out, err, expired = harness.run(command, 660 if not verb else 60)
        duration = (time.monotonic_ns() - start) // 1_000_000
        if expired or status != row["exit_code"] or len(out.splitlines()) != 1:
            print(err[-512:].decode(errors="replace"), file=sys.stderr)
            raise ValueError(f"{name} returned {status}, expected {row['exit_code']} and one response")
        digest = sha256(out).hexdigest()
        require(pin == f"{name} {digest}", f"{name} differs from the retained releases")
        check(name, args, refusal, out, row)
        outputs[name] = out
        lines.append(canonical(dict(row, log="ADR-VER-04", gate=GATE, run_id=run_id, duration_ms=duration,
                                    envelope_digest="sha256:" + digest)).decode())
    capture_steps(lines, outputs)
    print(*lines, sep="\n")


if __name__ == "__main__":
    if sys.argv[1:] == ["--registration"]:
        print(json.dumps(registration(), indent=2))
    elif sys.argv[1:] == ["--registered"]:
        try:
            run()
        except (ValueError, KeyError, OSError, TypeError, AttributeError, IndexError, RecursionError) as error:
            print(f"BD-200: {error}. Check both releases and the mirror, then use a fresh checkout.", file=sys.stderr)
            sys.exit(8)
    else:
        sys.exit("supply --registration or --registered")
