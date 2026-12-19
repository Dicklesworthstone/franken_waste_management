"""Check the real diagnostic step logs and the single-threaded Rust log parser."""
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
import sys
import unittest
import uuid


ROOT = Path(__file__).resolve().parents[2]
E2E = ROOT / "tests" / "e2e"


class Replay(unittest.TestCase):
    def test_gate_step_sequence(self):
        suite = runpy.run_path(str(E2E / "bd-227" / "replay.py"))
        check = suite["gate_steps"]
        steps = suite["GATE_STEPS"]
        self.assertEqual([k for k, _ in steps], [
            "ref-402", "ref-440", "ref-910", "ka-wst-87", "gate-twin-01-f3-pass-190-pairs",
            "gate-twin-01-kill-twin-cap-fallback", "gate-twin-01-failed-cap-no-kill"])
        lines = []
        for name, command in steps:
            refusal = name.startswith("ref-")
            lines.append(json.dumps(dict(
                log="ADR-VER-04", bead="BD-047", gate="GATE-TWIN-01", run_id="parser-control",
                step=name, command="f3_eval::" + command, exit_code=3 if refusal else 0, duration_ms=7,
                envelope_digest="sha256:" + suite["STEP_DIGESTS"][name],
                refusal_codes=["FWASTE-" + name.upper()] if refusal else [],
                next_actions=[suite["RECOVERY"][name]] if refusal else [])))
        self.assertEqual(check("\n".join(lines), "parser-control"), lines)
        for extra in (r'{"st\u0065p":"extra"}', r'output: {"run\u005fid":"other"}',
                      '{"bead":"BD-047","command":', r'{"\u0073tep":"old",',
                      r'{"b\u0065ad":"BD-047"}', r'test: {"envel\u006fpe_digest":',
                      r'{"log":"ADR-VER-\u0030\u0034",'):
            with self.subTest(extra=extra), self.assertRaises(ValueError):
                check("\n".join([extra, *lines]), "parser-control")
        for key, number in (("duration_ms", 7), ("exit_code", 0)):
            altered = lines[-1].replace(f'"{key}": {number}', f'"{key}": -0')
            with self.subTest(key=key), self.assertRaises(ValueError):
                check("\n".join([*lines[:-1], altered]), "parser-control")
        self.assertEqual(check("\n".join([r'compiler: {"note":"\u0065"}', *lines]),
                               "parser-control"), lines)
        for altered in (lines[:-1], lines + lines[:1], lines[::-1], [lines[1], *lines[1:]],
                        [lines[0][:-1], *lines[1:]], ['{"step":"extra",' + lines[0][1:], *lines[1:]]):
            with self.assertRaises(ValueError):
                check("\n".join(altered), "parser-control")
        try:
            first = json.loads(lines[0])
        except json.JSONDecodeError as exc:
            self.fail(f"invalid refusal fixture {exc}")
        for key, change in (("run_id", "other"), ("gate", "GATE-OTHER"), ("next_actions", []),
                            ("command", "replaced"), ("duration_ms", True), ("duration_ms", 2**64),
                            ("exit_code", 3.0),
                            ("refusal_codes", []), ("envelope_digest", "sha256:" + "0" * 64)):
            row = {**first, key: change}
            with self.assertRaises(ValueError):
                check("\n".join([json.dumps(row), *lines[1:]]), "parser-control")

    def test_libtest_inventory_parser(self):
        # Unit-level format examples only. A runtime replay still needs Cargo.
        suite = runpy.run_path(str(E2E / "bd-227" / "replay.py"))
        source = ROOT / "ingest/crates/fwaste-ingest/tests/gate_twin_01_bd047.rs"
        tests = sorted(re.findall(r"#\[test\]\s*fn (\w+)\(", source.read_text()))
        self.assertEqual(tests, list(suite["EXPECTED"]))
        body = [f"test {name} ... ok" for name in tests]
        summary = (f"test result: ok. {len(tests)} passed; 0 failed; 0 ignored; "
                   "0 measured; 0 filtered out; finished in 2.14s")
        head = f"running {len(tests)} tests"
        complete = [head, *body, summary]
        check = suite["check"]
        self.assertEqual(check("\n".join(complete))["passed"], tests)
        borrowed = [head, *body, '{"step":"borrowed","run_id":"old"}', summary]
        with self.assertRaises(ValueError):
            check("\n".join(borrowed))
        with self.assertRaises(ValueError):
            check("\n".join([*complete, r'{"r\u0075n_id":']))
        for altered in ([], [summary], complete[:-1], complete[1:], complete + [summary],
                        [head, *body[:-1], body[0], summary], [head, *reversed(body), summary],
                        [head, *body, summary.replace("0 ignored", "1 ignored")],
                        [head, *body, summary.replace("0 filtered", "1 filtered")],
                        [head, *body[:-1], "test foreign ... ok", summary],
                        [head, *body[:-1], body[-1].replace("ok", "FAILED"), summary]):
            with self.assertRaises(ValueError):
                check("\n".join(altered))

    def test_real_steps_reject_log_mutations(self):
        script = E2E / "decision_replay.py"
        check = runpy.run_path(str(script))["check_step"]
        for bead in ("BD-230", "BD-231", "BD-235", "BD-236"):
            run = "recheck-" + uuid.uuid4().hex
            proc = subprocess.run([sys.executable, "-I", "-B", str(script), bead], cwd=ROOT,
                                  env={**os.environ, "FWASTE_E2E_RUN_ID": run},
                                  capture_output=True, text=True, timeout=85, check=False)
            self.assertEqual(proc.returncode, 0, proc.stderr)
            lines = proc.stdout.splitlines()
            self.assertEqual(len(lines), 3)
            steps = [("reproduce", 0), ("wrong-digest", 8), ("recover", 0)]
            for raw, (step, code) in zip(lines, steps):
                check(raw, bead, run, step, code)
                try:
                    event = json.loads(raw)
                except json.JSONDecodeError as exc:
                    self.fail(f"invalid step {exc}")
                for key, change in (("command", "other"), ("step", "foreign"), ("run_id", "stale"),
                                    ("duration_ms", -1), ("duration_ms", 2**64), ("exit_code", float(code)),
                                    ("envelope_digest", "sha256:" + "0"*64)):
                    with self.assertRaises(ValueError):
                        check(json.dumps({**event, key: change}), bead, run, step, code)
                for changed in (raw[:-1], raw + "\n" + raw, '{"step":"extra",' + raw[1:]):
                    with self.assertRaises(ValueError):
                        check(changed, bead, run, step, code)
                for key in (["duration_ms"] if code else ["duration_ms", "exit_code"]):
                    changed = re.sub(rf'"{key}":\s*\d+', f'"{key}":-0', raw)
                    with self.subTest(bead=bead, step=step, key=key), self.assertRaises(ValueError):
                        check(changed, bead, run, step, code)
                if code:
                    event["next_actions"][0]["why"] = "different action"
                    with self.assertRaises(ValueError):
                        check(json.dumps(event), bead, run, step, code)
