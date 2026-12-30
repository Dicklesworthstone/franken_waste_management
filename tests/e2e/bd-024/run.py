"""Run the BD-024 register selector and ingest as separate native processes.

Retained observations stay on the host. No archived rows or bootstrap
draws go into Cargo, test fixtures, logs or the registry.
"""
import argparse
from datetime import datetime
from fractions import Fraction
from hashlib import sha256
from hmac import compare_digest
import json
import os
from pathlib import Path
import shlex
import shutil
import subprocess
import sys
import tempfile
import time
import uuid

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path[:0] = [str(HERE.parent), str(ROOT / "tools/decision_checks")]
import harness
from step_log import distinct, integer
import twin_bench as bench
from federal_mirror import FilingStore, filing_sites, with_filing_source
from ghgrp import Refusal

MATRIX = tuple("KA-WST-" + n for n in ("63", "64", "64b", "64c", "65", "76", "92"))
GATE = "GATE-TWIN-07"
BEAD = "BD-024"
REPLAY_ERRORS = (OSError, ValueError, KeyError, IndexError, TypeError, ArithmeticError, subprocess.SubprocessError)


def check(ok, why):
    if not ok:
        raise ValueError(why)


def decode(raw):
    def invalid(_):
        raise ValueError("unexpected floating point value")
    try:
        return json.loads(raw, object_pairs_hook=distinct, parse_int=integer, parse_float=invalid,
                          parse_constant=invalid)
    except json.JSONDecodeError as exc:
        raise ValueError("invalid child JSON") from exc


def digest(raw):
    return "sha256:" + sha256(raw).hexdigest()


def invoke(program, args=(), *, cwd=ROOT, request=None):
    command = [str(program), *args]
    raw = request if isinstance(request, bytes) else bench.encoded(request) if request else b""
    proc = subprocess.run(command, cwd=cwd, input=raw,
                          stdout=subprocess.PIPE, stderr=subprocess.PIPE, timeout=65, check=False)
    check(0 <= proc.returncode <= 9 and 0 < len(proc.stdout) <= 1024**2, "tool failed to return a KA response")
    return proc.returncode, decode(proc.stdout)


def problem(code, reason, action):
    return dict(refusals=[dict(code=f"FWASTE-REF-{code:03d}", why=reason)],
                next_actions=[dict(kind="human", argv=[], why=action)])


def failure(exc):
    if isinstance(exc, Refusal):
        return exc.status, problem(exc.code, str(exc), exc.remedy)
    if isinstance(exc, FileNotFoundError):
        return 5, problem(253, "Missing local replay input.",
                          "Check the native executables, captures and P02 tables for this case.")
    return 8, problem(531, "Replay could not complete: "+type(exc).__name__,
                      "Verify the native tools, source digests and local archive.")


def rounded(value, places):
    scale = 10**places
    n = round(Fraction(value)*scale)
    digits = str(abs(n)).zfill(places+1)
    return ("-" if n < 0 else "") + (digits[:-places]+"."+digits[-places:] if places else digits)


def validate_selection(rows, requested):
    check(isinstance(rows, list) and [r["id"] for r in rows] == list(requested),
          "missing, repeated or reordered KA selection")
    for r in rows:
        check(set(r) == {"id", "revision", "inputs", "expected"} and r["id"] in MATRIX
              and type(r["revision"]) is int and r["revision"] == (2 if r["id"] == "KA-WST-76" else 1)
              and all(isinstance(r[k], dict) and r[k] and all(isinstance(v, str) for v in r[k].values())
                      for k in ("inputs", "expected")), "wrong revision or incomplete fixture")


def compare(fixture, code, answer, reference):
    """Compare exact rationals before applying the register's display precision."""
    key, expected = fixture["id"], fixture["expected"]
    check(answer.get("id") == key and type(answer.get("revision")) is int and
          answer["revision"] == fixture["revision"], "ingest returned a different id or revision")
    codes, actions = harness.evidence(answer)
    check(code == int(expected.get("exit", "0")), "wrong ingest exit")
    if "refusal" in expected:
        check(codes == [expected["refusal"]] and len(actions) == 1 and actions[0]["argv"][-1] == key and
              answer["refusals"][0].get("next") == actions[0] and len(answer["refusals"][0]["evidence"]) == 2,
              "expected refusal must preserve both method members and the next action")
    else:
        check(not codes and not actions, "unexpected refusal")
    values = answer["values"]
    check(all(isinstance(v, str) for v in values.values()), "exact results must be strings")
    display = {}
    if reference is None:
        check(set(values) == set(expected), "changed result fields")
        for k, v in expected.items():
            if k in ("far", "near", "refusal", "exit"):
                check(values[k] == v, "wrong order or refusal")
            else:
                check(Fraction(values[k]) == Fraction(v), "exact rational mismatch")
            display[k] = v
    else:
        check(values == reference, "exact independent archive arithmetic differs")
        check(set(expected) <= set(values), "missing archive result")
        for k, v in expected.items():
            if k == "unit":
                display[k] = values[k]
            else:
                if "." not in v:
                    check(Fraction(values[k]).denominator == 1, "non-integer count")
                display[k] = rounded(values[k], len(v.partition(".")[2]))
    return display


def evaluate(program, row, archives, mirror=None):
    key = row["id"]
    raw, reference, controls = archives.get(key, (None, None, {}))
    request = {k: row[k] for k in ("id", "revision", "inputs")}
    receipt = dict(id=key, revision=row["revision"], input_digest=bench.digest(row["inputs"]),
                   expected=row["expected"], executed=False, verified=False)
    if raw is not None:
        request["archive"] = bench.encoded(raw).decode()
        receipt.update(projection=bench.digest(raw), sources=raw["sources"], controls=controls)
        if mirror is not None:
            # Keep the historical identifiers inside the digest-bound request.
            # The receipt describes the actual input to this replay.
            receipt.update(locked_projection_sources=receipt.pop("sources"), federal_archive_read=False)
            with_filing_source(receipt, mirror)
        if key == "KA-WST-76":
            reference = dict(reference, unit="st/cy")
            receipt.update(captured_at=raw["captured_at"], requested_release=row["inputs"]["release"],
                           original_b4_authenticated=False)
        receipt.update(independent_arithmetic=reference)
    code, reply = invoke(program, request=request)
    receipt.update(ingest_exit=code, actual=reply)
    try:
        receipt["executed"] = (reply.get("id"), reply.get("revision")) == (key, row["revision"])
        display = compare(row, code, reply, reference)
        receipt.update(display=display, exact_agreement=True)
    except (KeyError, TypeError, ValueError, ZeroDivisionError) as exc:
        return 8, {**receipt, **problem(531, "Ingest result failed an exact check: "+str(exc),
                                        "Inspect the selected revision, arithmetic and evidence before retrying.")}
    if display != row["expected"]:
        receipt["different"] = sorted(k for k, v in display.items() if v != row["expected"][k])
        return 8, {**receipt, **problem(531, "Comparison differs from active register values.",
                                       "Check the original archive and unit ruling. Preserve the locked revision.")}
    if receipt.get("original_b4_authenticated") is False:
        return 5, {**receipt, **problem(253, "Original frozen B4 bytes unavailable.",
                                       "Supply the authenticated B4 capture and its digest.")}
    return code, dict(receipt, verified=True, refusals=reply["refusals"], next_actions=reply["next_actions"])


class Replay:
    def __init__(self, parent, selector, ingest, source=None):
        self.source = source
        self.tools = {selector.name: selector, ingest.name: ingest}
        check(len(self.tools) == 2, "selector and calculator need separate names")
        self.options = []
        if source is not None:
            mirror = Path(source.binary)
            check("fwaste-mirror" not in self.tools and not any(mirror.samefile(p) for p in self.tools.values()),
                  "use a separate native mirror executable")
            self.tools["fwaste-mirror"] = mirror
            self.options = ["--hh-store", "<store>", "--pages", "<pages>", "--as-of", source.cut,
                            "--mirror-binary", "fwaste-mirror"]
        self.programs = {name: digest(p.read_bytes()) for name, p in self.tools.items()}
        self.folder = Path(tempfile.mkdtemp(prefix="ka-", dir=parent))
        self.run_id = os.environ.get("FWASTE_E2E_RUN_ID") or "bd-024-" + uuid.uuid4().hex
        check(self.run_id.strip(), "empty run id")
        self.selector, self.ingest = selector, ingest
        self.steps = []
        print("Private evidence", self.folder, file=sys.stderr)

    def log(self, name, command, start, code, reply):
        codes, actions = harness.evidence(reply)
        check(code == 0 or codes and actions, "refusal missing evidence")
        body = bench.encoded(dict(reply, programs=self.programs)) + b"\n"
        pin = digest(body)
        with (self.folder / pin[7:]).open("xb") as out:
            out.write(body)
        line = dict(log="ADR-VER-04", gate=GATE, bead=BEAD, step=name, run_id=self.run_id,
                    command=shlex.join(command), exit_code=code, envelope_digest=pin,
                    duration_ms=(time.monotonic_ns()-start)//1_000_000,
                    refusal_codes=codes, next_actions=actions)
        self.steps.append(line)
        print(bench.encoded(line).decode(), flush=True)
        if code and not reply.get("verified"):
            print("Last envelope", body.decode().strip(), file=sys.stderr)
            for action in actions:
                print("Next action", action["why"], file=sys.stderr)

    def run(self, args):
        requested = list(MATRIX) if args == ["--matrix"] else [args[0]]
        start = time.monotonic_ns()
        code, selected = invoke(self.selector, args)
        command = [self.selector.name, *args]
        if code:
            self.log("select", command, start, code, selected)
            return code
        validate_selection(selected, requested)
        if len(args) == 2:
            check(selected[0]["revision"] == int(args[1]), "selector ignored requested revision")
        self.log("select", command, start, code, dict(requested=requested, selected=selected))
        executed, verified, failures = [], [], []
        filings = unavailable = None
        for row in selected:
            key = row["id"]
            start = time.monotonic_ns()
            # One federal inventory (or one failure) for the whole selection.
            # A separate state failure must not suppress the other calculation.
            if key in bench.ARCHIVED and filings is None and unavailable is None:
                try:
                    filings = filing_sites(self.source or bench.WARC)
                except REPLAY_ERRORS as exc:
                    unavailable = exc
            try:
                if key in bench.ARCHIVED and unavailable is not None:
                    raise unavailable
                archives = bench.cases([key], filings=filings)
                code, reply = evaluate(self.ingest, row, archives, filings[1] if filings else None)
            except REPLAY_ERRORS as exc:
                code, issue = failure(exc)
                reply = dict(id=key, revision=row["revision"], input_digest=bench.digest(row["inputs"]),
                             expected=row["expected"], actual=None, verified=False, executed=False,
                             **issue)
                if key in bench.ARCHIVED and filings:
                    with_filing_source(reply, filings[1])
            command = [self.ingest.name, "<", reply["input_digest"]]
            if self.options and key in bench.ARCHIVED:
                command = ["bash", "tests/e2e/bd-024/run.sh", key, str(row["revision"]), *self.options]
            self.log(key, command, start, code, reply)
            if reply["executed"]:
                executed.append(key)
            if reply["verified"]:
                verified.append(key)
            else:
                failures.append((code, int(reply["refusals"][0]["code"][-3:])))
        start = time.monotonic_ns()
        selected_ids = [r["id"] for r in selected]
        summary = dict(requested=requested, selected=selected_ids, executed=executed, verified=verified)
        if requested != selected_ids or requested != executed or requested != verified:
            code, reason = next((f for f in failures if f[0] == 8), failures[0] if failures else (8, 531))
            summary.update(problem(reason, "Incomplete KA replay.",
                                   "Resolve the unverified cases listed in the individual envelopes."))
        else:
            code = 0
        self.log("reconcile", ["bash", "tests/e2e/bd-024/run.sh", *args, *self.options], start, code, summary)
        print(bench.encoded(summary).decode(), file=sys.stderr)
        return code

    def negatives(self):
        # Derive independent scratch copies. Never modify the checkout or saved inputs.
        tests = [("stale", ["KA-WST-76", "1"], 541),
                 ("missing", ["--matrix"], 541), ("edited-lock", ["--matrix"], 538)]
        for name, args, expected in tests:
            start = time.monotonic_ns()
            directory = self.folder/name/"registries"
            directory.mkdir(parents=True, mode=0o700)
            for file in ("ka.toml", "ka.lock"):
                text = (ROOT/"registries"/file).read_text()
                if name == "edited-lock" and file == "ka.lock":
                    key = "KA-WST-92 r1.fixture sha256:"
                    pos = text.index(key) + len(key)
                    text = text[:pos] + ("0" if text[pos] != "0" else "1") + text[pos+1:]
                if name == "missing":
                    if file == "ka.toml":
                        pos = text.index('id = "KA-WST-64c"')
                        text = text[:text.rindex("[[ka]]", 0, pos)] + text[text.index("[[ka]]", pos):]
                    else:
                        text = "".join(line for line in text.splitlines(True) if not line.startswith("KA-WST-64c "))
                with (directory/file).open("x") as stream:
                    stream.write(text)
            code, reply = invoke(self.selector, args, cwd=directory.parent)
            check(code == 8 and harness.evidence(reply)[0] == [f"FWASTE-REF-{expected}"], "negative case escaped")
            self.log(name, [self.selector.name, *args], start, code, dict(reply, verified=True))
        return 0

    def save(self):
        stream = b"".join(bench.encoded(step)+b"\n" for step in self.steps)
        with (self.folder/"steps.jsonl").open("xb") as saved:
            saved.write(stream)
        code, schema = invoke(self.selector, ["--check-steps", self.run_id], request=stream)
        check(code == 0 and schema == {"steps": len(self.steps)}, "invalid ADR-VER-04 step log")
        for name, program in self.tools.items():
            check(compare_digest(digest(program.read_bytes()), self.programs[name]),
                  "executable changed during replay")
        for step in self.steps:
            body = (self.folder / step["envelope_digest"][7:]).read_bytes()
            check(compare_digest(digest(body), step["envelope_digest"]) and
                  harness.evidence(decode(body)) == (step["refusal_codes"], step["next_actions"]),
                  "evidence differs from logged step")
        print(f"Schema and envelope digests checked for {len(self.steps)} steps. {digest(stream)}", file=sys.stderr)


def parse_args(argv):
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--matrix", action="store_true")
    parser.add_argument("--negative", action="store_true")
    parser.add_argument("--hh-store", type=Path, help="read the HH filings from the admitted BD-001 store")
    parser.add_argument("--pages", type=Path, help="new private directory or complete saved response set")
    parser.add_argument("--as-of", help="UTC capture cut to the second")
    parser.add_argument("--mirror-binary", help="path to fwaste-mirror (default: search PATH)")
    parser.add_argument("case", nargs="*")
    args = parser.parse_args(argv)
    if int(args.matrix)+int(args.negative)+bool(args.case)!=1 or len(args.case)>2:
        parser.error("supply --matrix, --negative or a KA id [revision]")
    if any(v is not None for v in (args.hh_store, args.pages, args.as_of, args.mirror_binary)):
        if not args.matrix and (not args.case or args.case[0] not in bench.ARCHIVED):
            parser.error("the HH mirror applies only to KA-WST-76, KA-WST-92 or --matrix")
        if not (args.hh_store and args.pages and args.as_of) or args.mirror_binary == "":
            parser.error("supply --hh-store STORE --pages DIR --as-of UTC together")
        try:
            if datetime.strptime(args.as_of, "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z" != args.as_of:
                raise ValueError
        except ValueError:
            parser.error("expected --as-of in UTC to the second, YYYY-MM-DDTHH:MM:SSZ")
    return args


def main():
    args = parse_args(sys.argv[1:])
    os.umask(0o077)
    paths = [Path(os.environ.get(env, ROOT / "data/bin" / default)).resolve(strict=True)
             for env, default in (("FWASTE_KA_SELECT", "ka_select"), ("FWASTE_KA_TWIN", "ka_twin"))]
    for path in paths:
        check(path.is_file() and os.access(path, os.X_OK), "need both native executables")
    parent = ROOT/"data"
    source = None
    if args.hh_store is not None:
        binary = shutil.which(args.mirror_binary or "fwaste-mirror")
        if not binary:
            raise Refusal(253, 5, "Missing native mirror executable.",
                          "Pass --mirror-binary with the path to fwaste-mirror.")
        if any(parent.resolve().is_relative_to(p.resolve()) for p in (args.hh_store, args.pages)):
            raise Refusal(531, 8, "Private KA output would overlap the mirror inputs.",
                          "Keep the store and the page directory separate from the output directory.")
        source = FilingStore(args.hh_store, args.pages, str(Path(binary).resolve(strict=True)), args.as_of)
    parent.mkdir(mode=0o700, exist_ok=True)
    runner = Replay(parent, *paths, source)
    code = runner.negatives() if args.negative else runner.run(["--matrix"] if args.matrix else args.case)
    runner.save()
    return code


if __name__ == "__main__":
    try:
        sys.exit(main())
    except REPLAY_ERRORS as exc:
        code, issue = failure(exc)
        print(bench.encoded(issue).decode(), file=sys.stderr)
        sys.exit(code)
