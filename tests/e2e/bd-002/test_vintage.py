"""Synthetic libtest transcripts for the BD-002 acceptance check."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import vintage


class Vintage(unittest.TestCase):
    def test_only_the_named_test_can_satisfy_the_step(self):
        output = (f"running 1 test\ntest {vintage.TEST} ... ok\n\n"
                  "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; "
                  "11 filtered out; finished in 0.04s\n").encode()
        self.assertTrue(vintage.completed(output))
        for broken in (b"", output * 2, output.split(b"test result")[0],
                       output.replace(vintage.TEST.encode(), b"wrong_test"),
                       output.replace(b"... ok", b"... FAILED"),
                       output.replace(b"0 ignored", b"1 ignored"),
                       output.replace(b"running 1 test", b"running 0 tests"),
                       output.replace(b"1 passed", b"0 passed")):
            self.assertFalse(vintage.completed(broken))
