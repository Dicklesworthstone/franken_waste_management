"""Replay BD-001 offline. The private captures contain the original unedited stdout."""
from hashlib import sha256
import json
import os
from pathlib import Path
import shlex
import sys
import time
import uuid

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "tools/week1_capture"), str(ROOT / "tests/e2e")]
import admission
from admission import COUNTS, LAST_CAPTURE, canonical, require
import harness
from mirror_steps import import_args
import payload
import stage
from step_log import capture_steps, distinct

WORK = Path("data/retained-admission")
TRIAL = WORK / "import"
SOURCE = "epa.ghgrp_hh_tt"
FIRST = "snap:e321cef62865488b47af8a8d"
KNOWN = "2026-12-01T05:29:54Z"
FILE = COUNTS + ".warc.gz"
PIN = "6465d3950dafe93c3b7d93a235ca081bc4c6e08cda987987ef7278eada64d7d6"
PREFIX = "sha256:384bdd236855954186072ca97f143816d39fb72cab642927c73dd6c938710aee"
INPUTS = ["evidence/bootstrap/BD-000/" + p for p in ("MANIFEST.sha256", "WARC.sha256", "report.json")] + [
    "registries/refusals.toml", "tests/e2e/bd-001/admission.py", "tests/e2e/bd-001/registered.py",
    "tests/e2e/mirror_steps.py", "tests/e2e/step_log.py", "tests/e2e/harness.py",
    "tools/week1_capture/admission.py", "tools/week1_capture/stage.py",
    "tools/week1_capture/payload.py", "tools/week1_capture/warcread.py",
    "bin/fwaste-mirror"]  # The runner supplies this one from its own home.


def calls():
    yield "admit", ["python3", "-I", "-B", "tests/e2e/bd-001/admission.py", WORK, "--transport-only"], 0
    store = ["--store", TRIAL / "store"]
    end = ["--as-known-at", LAST_CAPTURE]
    yield "membership", ["fwaste-mirror", "snapshots", *store, *end], 0
    read = ["fwaste-mirror", "read", *store, "--source", SOURCE, "--snapshot-id", FIRST, "--as-known-at"]
    yield "too-early", [*read, "2026-12-01T05:29:53Z"], 253
    for name, cut in (("first", KNOWN), ("last", LAST_CAPTURE)):
        yield name, [*read, cut, "--out", WORK / (name + ".bin")], 0
    yield "no-grant", ["fwaste-mirror", "export-catalog", *store, *end, "--out", WORK / "catalog"], 250
    empty = ["--store", WORK / "check"]
    row = dict(source=SOURCE, tier="T1", rights_ref=f"bd-000:{payload.REPORT}#{SOURCE}",
               parser_version=admission.PARSER, valid_from=KNOWN[:10], known_from=KNOWN,
               baseline_immutable=True)
    for name in ("truncated", "missing-response", "changed-pin"):
        path, pin = (WORK / FILE, "1" + PIN[1:]) if name == "changed-pin" else (TRIAL / name / FILE, PIN)
        verb, *args = import_args(row, path, pin, 21)
        yield name, ["fwaste-mirror", verb, *empty, *args], 530 if name == "changed-pin" else 531
        yield name + "-empty", ["fwaste-mirror", "snapshots", *empty, *end], 0


def expected(name, argv, refusal):
    verb = None
    if argv[0] == "fwaste-mirror":
        verb = "mirror." + argv[1]
    row = dict(bead="BD-001", step=name, command=shlex.join(list(map(str, argv))), verb=verb,
               exit_code=0, refusal_codes=[], next_actions=[])
    if refusal:
        status, args, why = {
            253: (5, ["fwaste", "source", "status", SOURCE], "`fwaste source status <src>`"),
            250: (7, [], "Run fwaste-mirror lint-rights on the same store and cut. Check the source, registered release, tier and local use before exporting a new catalog."),
            530: (8, ["fwaste-verify", "bundle"], "quarantine the run; `fwaste-verify bundle`"),
            531: (8, ["fwaste", "replay", "diff"], "`fwaste replay diff`"),
        }[refusal]
        row.update(exit_code=status, refusal_codes=[f"FWASTE-REF-{refusal}"],
                   next_actions=[dict(kind="cmd" if args else "human", argv=args, why=why)])
    return row


def registration():
    return {"id": "e2e:bd-001", "gate": "GATE-DATA-02", "class": "exit", "rung": "FI", "milestone": "M0",
            "argv": ["python3", "-I", "-B", "tests/e2e/bd-001/registered.py", "--registered"],
            "inputs": INPUTS, "timeout_secs": 7200, "steps": [expected(*step) for step in calls()]}


def check_response(name, body, raw, row, verb):
    if verb is None:
        require(body["prefix_digest"] == PREFIX and body["snapshots"] == 303 and body["bytes"] == 2840820577
                and body["export_authorized"] is False and body["failed_fetches"] == 2
                and body["as_known_at"] == LAST_CAPTURE and body["archives"].keys() == admission.public_sources().keys(),
                "the admitted release differs from BD-000")
        return
    result = admission.check_context(body)
    instant = {"first": "2026-12-01T00:00:00Z", "last": "2026-12-01T00:00:00Z",
               "no-grant": LAST_CAPTURE}.get(name, "2026-12-02T00:00:00Z")
    require(body["as_of"] == instant, f"wrong simulation clock at {name}")
    require(raw == canonical(body) + b"\n" and body["verb"] == verb
            and body["exit"] == row["exit_code"] and body["ok"] is (row["exit_code"] == 0)
            and [r["code"] for r in body["refusals"]] == row["refusal_codes"]
            and body["next_actions"] == row["next_actions"], f"wrong envelope at {name}")
    if row["exit_code"]:
        failure, = body["refusals"]
        require(result is None and [failure["next"]] == row["next_actions"] and failure["exit"] == body["exit"],
                f"wrong recovery at {name}")
        if name == "no-grant":
            require(failure["evidence"] == ["source=" + SOURCE]
                    and "catalog requires matching registered release" in failure["cause"],
                    "missing source or different catalog refusal")
        else:
            require(SOURCE in failure["cause"] or any(SOURCE in e for e in failure["evidence"]),
                    f"missing source at {name}")
        reason = {"truncated": "unexpected EOF in gzip", "missing-response": "expected 21 responses, found 20",
                  "changed-pin": "archive digest differs"}.get(name)
        if reason:
            require(reason in failure["cause"], f"different failure mechanism at {name}")
    elif name == "membership":
        rows = result["snapshots"]
        require(result["count"] == len(rows) == 303 and admission.prefix(rows) == PREFIX
                and result["as_known_at"] == LAST_CAPTURE, "changed membership or snapshot metadata")
    elif name in ("first", "last"):
        target = WORK / (name + ".bin")
        original = admission.release(COUNTS, SOURCE)[0]
        require(canonical(result["snapshot"]) == canonical(original) and result["written_to"] == str(target)
                and result["byte_len"] == original["byte_len"] and original["id"] == FIRST
                and result["as_known_at"] == (KNOWN if name == "first" else LAST_CAPTURE),
                f"wrong readback at {name}")
        raw_page = target.read_bytes()
        require(sha256(raw_page).hexdigest() == original["payload_sha256"]
                and raw_page == (TRIAL / "original-page.bin").read_bytes(), f"changed bytes at {name}")
    else:
        admission.verify(result, [])


def run():
    run_id = os.environ.get("FWASTE_E2E_RUN_ID", "bd001-" + uuid.uuid4().hex)
    binary = Path(os.environ.get("FWASTE_MIRROR", ""))
    require(binary.is_absolute() and binary.is_file() and not binary.is_symlink() and os.access(binary, os.X_OK),
            "select an executable mirror by its absolute path")
    require(run_id.strip() and not WORK.parent.is_symlink() and not WORK.exists() and not WORK.is_symlink(),
            "use a new private checkout and nonempty run id")
    WORK.parent.mkdir(mode=0o700, exist_ok=True)
    lines, outputs = [], {}
    for name, args, refusal in calls():
        row = expected(name, args, refusal)
        verb = row.pop("verb")
        command = list(map(str, args))
        if verb is not None:
            command[0] = str(binary)
        if name == "truncated":
            # Check each failure from a fresh, staged public inventory.
            stage.stage(WORK / "check", COUNTS)
            data = payload.verified(payload.archive(COUNTS)[0], PIN, 1 << 20)
            with (WORK / FILE).open("xb") as copy:
                copy.write(data)
        start = time.monotonic()
        status, out, _, expired = harness.run(command, 6900 if name == "admit" else 180)
        duration = int((time.monotonic() - start) * 1000)
        require(status == row["exit_code"] and not expired and len(out.splitlines()) == 1,
                f"unexpected exit or missing response at {name} ({status})")
        check_response(name, json.loads(out, object_pairs_hook=distinct), out, row, verb)
        row.update(log="ADR-VER-04", run_id=run_id, gate="GATE-DATA-02", duration_ms=duration,
                   envelope_digest="sha256:" + sha256(out).hexdigest())
        lines.append(canonical(row).decode())
        outputs[name] = out
    require(not (WORK / "catalog").exists(), "a catalog was published without a grant")
    capture_steps(lines, outputs)
    print(*lines, sep="\n")


if __name__ == "__main__":
    if sys.argv[1:] == ["--registration"]:
        print(json.dumps(registration(), indent=2))
    elif sys.argv[1:] == ["--registered"]:
        try:
            run()
        except (ValueError, OSError, TypeError, KeyError, AttributeError, IndexError, RecursionError) as exc:
            print(f"BD-001: {exc}. Check the selected mirror and archive and use a fresh checkout.", file=sys.stderr)
            sys.exit(8)
    else:
        sys.exit("supply --registration or --registered")
