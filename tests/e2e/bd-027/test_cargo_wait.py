"""Exercise the actual Bash budget calculation shared by the ticket and receipt checks."""
import os
import subprocess
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent


class CargoWait(unittest.TestCase):
    def seconds(self, global_value="", wait_value=""):
        env = dict(os.environ, RCH_DAEMON_RESPONSE_TIMEOUT_SECS=global_value,
                   RCH_DAEMON_WAIT_RESPONSE_TIMEOUT_SECS=wait_value)
        out = subprocess.run(
            ["bash", "-euc", 'source "$1"; fwaste_trace_cargo_seconds', "check", str(HERE / "cargo_wait.sh")],
            timeout=5, capture_output=True, env=env, check=True,
        )
        self.assertEqual(out.stderr, b"")
        return out.stdout

    def test_only_one_configured_wait_is_added(self):
        self.assertEqual(self.seconds(), b"1800\n")
        self.assertEqual(self.seconds("", "21600"), b"23400\n")
        self.assertEqual(self.seconds("  +008 ", "21600"), b"1808\n")
        self.assertEqual(self.seconds("0", "21600"), b"23400\n")
        self.assertEqual(self.seconds("86400"), b"88200\n")

    def test_malformed_or_unbounded_wait_cannot_disable_the_deadline(self):
        for value in ["-1800", "1+2", "86401", "9" * 50, "0x20", "5.5", "wait_seconds", "1d"]:
            with self.subTest(value=value):
                self.assertEqual(self.seconds(value, "12"), b"1812\n")
                self.assertEqual(self.seconds("", value), b"1800\n")


if __name__ == "__main__":
    unittest.main()
