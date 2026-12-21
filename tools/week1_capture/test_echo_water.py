"""ECHO CSV framing and pinned wire image checks with synthetic bytes."""
import hashlib
import io
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import echo_water as echo


class Exports(unittest.TestCase):
    header = b'"id","name"\n'
    line = b'"001","A\nB"\n'
    spec = (0, 1, 2, hashlib.sha256(header).hexdigest())

    def test_multiline_and_leading_zero(self):
        data = self.header+self.line
        self.assertEqual(list(echo.records(io.BytesIO(data), "fixture", self.spec)), [(2, ["001", "A\nB"])])

    def test_reordered_columns_wrong_width_and_counts_are_not_repaired(self):
        for data in (b'"name","id"\n'+self.line, self.header+b'1,2,3\n', self.header, self.header+2*self.line):
            with self.subTest(data=data), self.assertRaises(echo.payload.Refusal):
                list(echo.records(io.BytesIO(data), "fixture", self.spec))

    def test_different_warc_rejected_before_any_export(self):
        with self.assertRaises(echo.payload.Refusal) as why:
            with echo.archive(Path(__file__)):
                self.fail("accepted a different archive")
        self.assertEqual(why.exception.code, 530)


if __name__ == "__main__":
    unittest.main()
