"""Run a stream reader as a step. A nested report cannot supply the reader's remedy."""

import json
import os
import subprocess
import sys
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
