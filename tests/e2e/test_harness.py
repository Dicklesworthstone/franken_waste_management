"""Run a stream reader as a step. A nested report cannot supply the reader's remedy."""

import json
import os
import runpy
import subprocess
import sys
import time
import unittest
from hashlib import sha256
from pathlib import Path

HARNESS = str(Path(__file__).resolve().with_name("harness.py"))
ACTION = {"kind": "human", "argv": [], "why": "Review the bound."}


def wire(row):
    return (json.dumps(row) + "\n").encode()


def decode(raw):
    try:
        return json.loads(raw)
    except json.JSONDecodeError as exc:
        raise AssertionError(f"invalid harness JSON at column {exc.colno}") from exc


def relay(body):
    return subprocess.run(
        [sys.executable, "-I", "-B", HARNESS, "step", "--run-id", "outer", "--step", "relay",
         "--gate", "GATE-VERIFY-03", "--bead", "BD-023", "--timeout", "10", "--", "cat"],
        input=body, env={"PATH": os.environ["PATH"]}, timeout=20, check=False, capture_output=True,
    )


class Streams(unittest.TestCase):
    def setUp(self):
        self.run_stream = runpy.run_path(HARNESS)["run"]

    def child(self, source, payload, timeout=15):
        return self.run_stream([sys.executable, "-I", "-B", "-c", source], timeout, input_bytes=payload)

    def test_full_duplex_preserves_both_outputs_and_stdin_eof(self):
        payload = bytes(range(256)) * 4096
        code, out, err, expired = self.child("""
import sys
out, err = sys.stdout.buffer, sys.stderr.buffer
for block in iter(lambda: sys.stdin.buffer.read(8192), b""):
    out.write(block)
    err.write(block[::-1])
out.write(b"end")
err.write(b"done")
""", payload)
        self.assertEqual((code, expired), (0, False))
        self.assertEqual(out, payload + b"end")
        self.assertEqual(err, bytes(reversed(range(256))) * 4096 + b"done")

    def test_child_can_refuse_after_just_the_header(self):
        result = self.child("""
import os
header = os.read(0, 3)
os.close(0)
os.write(1, header)
os.write(2, b"bad header")
raise SystemExit(8)
""", b"bad" + b"x" * (1 << 20))
        self.assertEqual(result, (8, b"bad", b"bad header", False))

    def test_unread_input_cannot_defeat_deadline_or_hide_partial_output(self):
        result = self.child("""
import os, time
os.write(1, b"started")
os.write(2, b"waiting")
time.sleep(30)
""", b"x" * (1 << 20), timeout=3)
        self.assertEqual(result, (124, b"started", b"waiting", True))

    def test_a_nested_session_holding_the_pipes_cannot_extend_the_deadline(self):
        # A script can run a second step in its own process group. The first
        # group's timeout must neither signal that group nor wait for its EOF.
        start = time.monotonic()
        result = self.child("""
import os, subprocess
worker = subprocess.Popen(["sleep", "9"], start_new_session=True)
os.write(1, b"ready")
os.write(2, b"waiting")
worker.wait(timeout=12)
""", b"", timeout=3)
        self.assertEqual(result, (124, b"ready", b"waiting", True))
        self.assertLess(time.monotonic() - start, 8)


class Transcript(unittest.TestCase):
    def setUp(self):
        # Use a real harness line, including its digest, exit code and nested action.
        self.child = relay(wire({"next_actions": [ACTION]}))
        self.assertEqual(self.child.returncode, 0, self.child.stderr)
        self.assertEqual(decode(self.child.stdout)["next_actions"], [ACTION])

    def test_relay_keeps_the_full_digest_without_inheriting_a_nested_action(self):
        parent = relay(self.child.stdout)
        self.assertEqual(parent.returncode, 0, parent.stderr)
        report = decode(parent.stdout)
        self.assertEqual(report["envelope_digest"], "sha256:" + sha256(self.child.stdout).hexdigest())
        self.assertEqual((report["refusal_codes"], report["next_actions"]), ([], []))

    def test_trailing_steps_cannot_hide_a_refusal_behind_a_successful_pipe(self):
        refusal = {"fmt": "FMT-ENV-1", "ok": False, "exit": 8,
                   "refusals": [{"code": "FWASTE-REF-531"}], "next_actions": [ACTION]}
        for body in (wire(refusal) + self.child.stdout, wire(dict(refusal, log="ADR-VER-04"))):
            parent = relay(body)
            self.assertEqual(parent.returncode, 8)
            self.assertIn(b"envelope exit 8 disagrees with process exit 0", parent.stderr)
            self.assertIn(ACTION["why"].encode(), parent.stderr)
            self.assertEqual(decode(parent.stdout)["refusal_codes"], ["FWASTE-REF-531"])

    def test_damaged_final_step_cannot_fall_back_to_an_earlier_success(self):
        child = decode(self.child.stdout)
        for bad in (dict(child, next_actions=[""]), dict(child, extra=True), {"log": "ADR-VER-04"}):
            parent = relay(wire({"next_actions": [ACTION]}) + wire(bad))
            self.assertEqual(parent.returncode, 8)
            self.assertIn(b"malformed envelope", parent.stderr)


if __name__ == "__main__":
    unittest.main()
