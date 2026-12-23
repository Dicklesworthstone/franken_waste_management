"""Check the real diagnostic step logs and the single-threaded Rust log parser."""
import json
import os
import re
import runpy
import shlex
import subprocess
import sys
import unittest
import uuid
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
E2E = ROOT / "tests" / "e2e"


class Replay(unittest.TestCase):
    def test_restore_transcript_requires_the_complete_ordered_cli_run(self):
        suite = runpy.run_path(str(E2E / "bd-001" / "check.py"))
        check = suite["check"]
        lines = []
        for name, verb, code, refusal in suite["RESTORE"]:
            gate, bead = [("03", "BD-005"), ("04", "BD-006b"), ("05", "BD-006")][min(len(lines), 2)]
            action = (dict(kind="human", argv=[], why="expired") if refusal == 511 else
                      dict(kind="cmd", argv=["fwaste-verify", "bundle"], why="verify"))
            lines.append(json.dumps(dict(
                log="ADR-VER-04", bead=bead, gate="GATE-DATA-" + gate, step=name, run_id="drill",
                command="fwaste-mirror " + verb, envelope_digest="sha256:" + "a" * 64, duration_ms=7,
                exit_code=code, refusal_codes=[f"FWASTE-REF-{refusal}"] if refusal else [],
                next_actions=[action] if code else [])))
        transcript = "\n".join(lines)
        self.assertEqual(len(lines), 15)
        self.assertEqual(check(transcript, "drill", restore=True), lines[2:])
        for altered in (lines[1:], lines[:-1], lines + [lines[-1]], lines[:3] + [lines[2]] + lines[4:],
                        lines + ['{"bead":"BD-006","command":']):
            with self.assertRaises(ValueError):
                check("\n".join(altered), "drill", restore=True)
        for old, new in (("drill", "stale"), ("fwaste-mirror restore-drill", "fwaste-mirror put"),
                         ("FWASTE-REF-530", "FWASTE-REF-511"), ("human", "cmd"),
                         ("GATE-DATA-05", "GATE-DATA-04"), ("BD-006b", "BD-006"),
                         ("backup_at_lease_expiry", "check_expired_lease")):
            with self.subTest(old=old), self.assertRaises(ValueError):
                check(transcript.replace(old, new, 1), "drill", restore=True)

    def event(self, proc):
        self.assertEqual(len(proc.stdout.splitlines()), 1, proc.stderr)
        try:
            return json.loads(proc.stdout)
        except json.JSONDecodeError as exc:
            self.fail(f"invalid step line at {exc.colno}")

    def step(self, *options, command=("cat",), data=b""):
        return subprocess.run([sys.executable, "-I", "-B", str(E2E / "harness.py"), "step",
                               "--gate", "GATE-VERIFY-03", "--bead", "BD-023", "--step", "transport",
                               "--run-id", "transport-test", *options, "--", *command],
                              cwd=ROOT, input=data, capture_output=True, timeout=8, check=False)

    def test_runner_keeps_both_action_forms_including_failure_output(self):
        actions = ["fwaste gate status", {"kind": "human", "argv": [], "why": "a\u2028b"},
                   {"kind": "cmd", "argv": ["fwaste", "site", "search", "two words"]}]
        raw = json.dumps({"next_actions": actions}, ensure_ascii=False).encode()
        for expected, status in (("0", 0), ("3", 8)):
            proc = self.step("--expect", expected, data=raw)
            self.assertEqual(proc.returncode, status, proc.stderr)
            self.assertEqual(self.event(proc)["next_actions"], actions)
        self.assertIn(b"harness: next action: fwaste gate status", proc.stderr)
        self.assertIn(b"harness: next action: fwaste site search 'two words'", proc.stderr)

    def test_runner_cannot_pass_or_silently_drop_broken_evidence(self):
        for raw in (b'{"next_actions":null}', b'{"refusals":[{"code":1}]}',
                    b'{"refusals":[{"code":"typo"}]}', br'{"next_actions":["\ud800"]}',
                    b'{"next_actions":["fwaste gate status",false]}', b'{"refusals":[{}]}',
                    b'{"next_actions":[{"kind":"cmd","argv":[]}]}',
                    b'{"next_actions":[{"kind":"cmd","argv":[7]}]}',
                    b'{"next_actions":[{"kind":"human","argv":[],"why":true}]}',
                    b'{"next_actions":[{"kind":"human","argv":[],"extra":1}]}',
                    b'{"next_actions":[{"kind":"human","argv":[],"argv":["different"]}]}',
                    b'{"next_actions":["fwaste gate status"],"next_actions":[]}',
                    b'{"next_actions":[]}\n{"next_actions":'):
            with self.subTest(raw=raw):
                proc = self.step(data=raw)
                self.assertEqual(proc.returncode, 8, proc.stderr)
                self.assertEqual(self.event(proc)["exit_code"], 0)
                self.assertNotIn(b"Traceback", proc.stderr)

    def test_runner_deadline_cannot_satisfy_an_expected_exit(self):
        for deadline in ("0", "-1", "nan", "inf"):
            self.assertEqual(self.step("--timeout", deadline).returncode, 2)
        proc = self.step("--timeout", "0.05", "--expect", "124", command=("sleep", "3"))
        self.assertEqual(proc.returncode, 8)
        self.assertEqual(self.event(proc)["exit_code"], 124)
        self.assertIn(b"timed out", proc.stderr)

    def test_runner_distinguishes_an_expected_refusal_from_a_missing_executable(self):
        # The inner harness returns 5 before its child can start. No evidence was produced.
        missing = str(E2E / "absent-command")
        inner = (sys.executable, "-I", "-B", str(E2E / "harness.py"), "step", "--gate",
                 "GATE-VERIFY-03", "--bead", "BD-023", "--step", "missing",
                 "--run-id", "absent-command", "--", missing)
        failed = self.step("--expect", "5", command=inner)
        self.assertEqual(failed.returncode, 8, failed.stderr)
        self.assertEqual(self.event(failed)["exit_code"], 5)
        self.assertIn(b"expected refusal", failed.stderr)
        reader = (sys.executable, "-I", "-B", "tools/week1_capture/ghgrp.py", "--facility-id",
                  "1002655", "--warc", str(E2E / "absent.warc.gz"))
        passed = self.step("--expect", "5", command=reader)
        self.assertEqual(passed.returncode, 0, passed.stderr)
        event = self.event(passed)
        self.assertEqual(event["refusal_codes"], ["FWASTE-REF-253"])
        self.assertTrue(event["next_actions"][0]["why"])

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
        prefix = [sys.executable, "-I", "-B", "tools/decision_checks/check.py"]
        if sys.platform == "darwin" and os.environ.get("FWASTE_REPLAY_TASKPOLICY") == "1":
            prefix[0:0] = ["/usr/sbin/taskpolicy", "-a"]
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
                self.assertEqual(shlex.split(event["command"])[:len(prefix)], prefix)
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
