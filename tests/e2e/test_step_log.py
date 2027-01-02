"""Check the byte handoff to fwaste-gaterun independently of a worker or a gate."""
from hashlib import sha256
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
from step_log import capture_steps


class Capture(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.store = Path(scratch.name)
        key = "FWASTE_E2E_CAPTURE"
        if key in os.environ:
            self.addCleanup(os.environ.__setitem__, key, os.environ[key])
        else:
            self.addCleanup(os.environ.pop, key)
        os.environ[key] = str(self.store)
        self.bodies = {"first": bytes(range(256)), "last": b"one\ntwo\n"}
        self.lines = [
            json.dumps(dict(step=name, duration_ms=1, exit_code=0,
                            envelope_digest="sha256:" + sha256(data).hexdigest()))
            for name, data in self.bodies.items()
        ]

    def test_single_pass_lines_keep_the_exact_header_and_body(self):
        capture_steps(iter(self.lines), self.bodies)
        self.assertEqual(len(list(self.store.iterdir())), 2)
        for index, (name, body) in enumerate(self.bodies.items()):
            saved = self.store / sha256(name.encode()).hexdigest()
            self.assertEqual(saved.read_bytes(), self.lines[index].encode() + b"\n" + body)
            self.assertEqual(saved.stat().st_mode & 0o077, 0)
        with self.assertRaises(FileExistsError):
            capture_steps(iter(self.lines), self.bodies)

    def test_bad_final_step_leaves_no_earlier_capture(self):
        first, last = self.lines
        for lines, bodies in [
            ([first], self.bodies),
            ([first, last, first], self.bodies),
            ([last, first], self.bodies),
            ([first, first], self.bodies),
            ([first, last[:-1]], self.bodies),
            (self.lines, {"first": self.bodies["first"]}),
            (self.lines, dict(self.bodies, last=self.bodies["last"].rstrip())),
        ]:
            with self.subTest(lines=lines, keys=list(bodies)):
                with self.assertRaises(ValueError):
                    capture_steps(iter(lines), bodies)
                self.assertEqual(list(self.store.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
