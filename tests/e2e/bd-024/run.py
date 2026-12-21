"""Run the BD-024 register selector and ingest as separate native processes.

Only the two host tools handle retained public observations. No archived
rows or bootstrap draws go into Cargo, test fixtures, logs or the registry.
"""
import argparse
from fractions import Fraction
from hashlib import sha256
from hmac import compare_digest
import json
import os
from pathlib import Path
import shlex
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

MATRIX = tuple("KA-WST-" + n for n in ("63", "64", "64b", "64c", "65", "76", "92"))
GATE = "GATE-TWIN-07"
BEAD = "BD-024"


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


def evaluate(program, row, archives):
    key = row["id"]
    raw, reference, controls = archives.get(key, (None, None, {}))
    request = {k: row[k] for k in ("id", "revision", "inputs")}
    receipt = dict(id=key, revision=row["revision"], input_digest=bench.digest(row["inputs"]),
                   expected=row["expected"], executed=False, verified=False)
    if raw is not None:
        request["archive"] = bench.encoded(raw).decode()
        receipt.update(projection=bench.digest(raw), sources=raw["sources"], controls=controls)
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
    def __init__(self, parent, selector, ingest):
        self.folder = Path(tempfile.mkdtemp(prefix="ka-", dir=parent))
        self.run_id = os.environ.get("FWASTE_E2E_RUN_ID") or "bd-024-" + uuid.uuid4().hex
        check(self.run_id.strip(), "empty run id")
        self.selector, self.ingest = selector, ingest
        check(selector.name != ingest.name, "selector and calculator need separate names")
        self.programs = {p.name: digest(p.read_bytes()) for p in (selector, ingest)}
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
        for row in selected:
            key = row["id"]
            start = time.monotonic_ns()
            try:
                code, reply = evaluate(self.ingest, row, bench.cases([key]))
            except (OSError, ValueError, KeyError, IndexError, TypeError, ArithmeticError,
                    subprocess.SubprocessError) as exc:
                missing = isinstance(exc, FileNotFoundError)
                code = 5 if missing else 8
                reply = dict(id=key, revision=row["revision"], input_digest=bench.digest(row["inputs"]),
                             expected=row["expected"], actual=None, verified=False, executed=False,
                             **problem(253 if missing else 531, "Replay could not complete: "+type(exc).__name__,
                                       "Verify the native tools, source digests and local archive."))
            self.log(key, [self.ingest.name, "<", reply["input_digest"]], start, code, reply)
            if reply["executed"]:
                executed.append(key)
            if reply["verified"]:
                verified.append(key)
            else:
                failures.append(code)
        start = time.monotonic_ns()
        selected_ids = [r["id"] for r in selected]
        summary = dict(requested=requested, selected=selected_ids, executed=executed, verified=verified)
        if requested != selected_ids or requested != executed or requested != verified:
            code = 8 if 8 in failures or not failures else failures[0]
            summary.update(problem(531 if code == 8 else 253, "Incomplete KA replay.",
                                   "Resolve the unverified cases listed in the individual envelopes."))
        else:
            code = 0
        self.log("reconcile", ["bash", "tests/e2e/bd-024/run.sh", *args], start, code, summary)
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
        for program in (self.selector, self.ingest):
            check(compare_digest(digest(program.read_bytes()), self.programs[program.name]),
                  "executable changed during replay")
        for step in self.steps:
            body = (self.folder / step["envelope_digest"][7:]).read_bytes()
            check(compare_digest(digest(body), step["envelope_digest"]) and
                  harness.evidence(decode(body)) == (step["refusal_codes"], step["next_actions"]),
                  "evidence differs from logged step")
        print(f"Schema and envelope digests checked for {len(self.steps)} steps. {digest(stream)}", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--matrix", action="store_true")
    parser.add_argument("--negative", action="store_true")
    parser.add_argument("case", nargs="*")
    args = parser.parse_args()
    if int(args.matrix)+int(args.negative)+bool(args.case)!=1 or len(args.case)>2:
        parser.error("supply --matrix, --negative or a KA id [revision]")
    os.umask(0o077)
    paths = [Path(os.environ.get(env, ROOT / "data/bin" / default)).resolve(strict=True)
             for env, default in (("FWASTE_KA_SELECT", "ka_select"), ("FWASTE_KA_TWIN", "ka_twin"))]
    for path in paths:
        check(path.is_file() and os.access(path, os.X_OK), "need both native executables")
    parent = ROOT/"data"
    parent.mkdir(mode=0o700, exist_ok=True)
    runner = Replay(parent, *paths)
    code = runner.negatives() if args.negative else runner.run(["--matrix"] if args.matrix else args.case)
    runner.save()
    return code


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError) as exc:
        missing = isinstance(exc, FileNotFoundError)
        print(bench.encoded(problem(253 if missing else 531, "Cannot run the KA check: "+type(exc).__name__,
                                    "Check the binaries, archive and selector output.")).decode(), file=sys.stderr)
        sys.exit(5 if missing else 8)
