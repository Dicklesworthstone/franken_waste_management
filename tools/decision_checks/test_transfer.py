"""Cross-check the event and band arithmetic without trusting a saved price."""
from fractions import Fraction as Q
from itertools import product
from pathlib import Path
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import transfer


class Station(unittest.TestCase):
    def test_each_arrival_waits_for_the_truck_one_full_rotation_ahead(self):
        for width, spread, bays in product((5, 60), range(61), range(1, 4)):
            when = [3600 - (20 - n) * 3 * spread if spread else 3540 for n in range(20)]
            counted = [sum(i <= s < i + width * 60 for s in when)
                       for i in range(0, 3600, width * 60)]
            queue, total, trucks = transfer.schedule(when, bays)
            starts = []
            for i, t in enumerate(when):
                starts.append(max(t, starts[i - bays] + 90) if i >= bays else t)
            waits = [start - arrival for start, arrival in zip(starts, when, strict=True)]
            self.assertEqual(starts, [r["began"] for r in trucks])
            self.assertEqual(waits, [r["waited"] for r in trucks])
            self.assertEqual(total, sum(waits))
            self.assertEqual(queue["maximum_min"], transfer.ratio(Q(max(waits), 60)))
            self.assertEqual(queue["drain_min"], transfer.ratio(max(0, Q(starts[-1] + 90, 60) - 60)))

            # Integrate reflected cumulative work in bay-seconds. For
            # nonzero slope use the difference of squared endpoints.
            work = minimum = 0
            area = Q(0)
            for n in counted:
                initial = work - minimum
                slope = 90 * n - bays * width * 60
                work += slope
                minimum = min(work, minimum)
                final = work - minimum
                average = Q(final**2 - initial**2, 2 * slope) if slope else Q(initial)
                area += n * average / bays
            fluid, grouped_total = transfer.grouped(counted, bays)
            self.assertEqual(grouped_total, area)
            self.assertEqual(fluid["average_min"], transfer.ratio(area / 1200))

    def test_cost_changes_are_per_short_ton_and_cash_is_not_implied(self):
        _, total, _ = transfer.schedule([3540] * 20, 1)
        self.assertEqual(total, 17100)
        for trailer, direct in product(range(200, 241), range(30, 91)):
            _, gap = transfer.price(direct, Q(trailer, 10), total)
            truck = 10 * (55 - 8 - 38) + Q(115, 60) * (direct - 20 - Q(57, 4))
            self.assertEqual(gap * 10, truck - Q(29000, trailer))
        for amount, expected in [(0, "tie"), (Q(-1, 10000), "direct"), (Q(1, 10000), "transfer")]:
            self.assertEqual(transfer.lower(amount), expected)

    def test_bounded_reader_refuses_malformed_or_incomplete_exports(self):
        for raw in (b"", b"\xff", b"[" * 5000, b"null", b'{"input":0,"input":{},"answer":null}',
                    b'{"input":NaN,"answer":null}', b'{"input":{},"answer":{}}', b" " * (transfer.LIMIT + 1)):
            with self.assertRaises(transfer.Mismatch):
                transfer.replay(raw)

    def test_command_needs_a_report_and_rejects_unrelated_options(self):
        cmd = [sys.executable, "-I", "-B", str(Path(__file__).with_name("check.py")), "transfer"]
        for extra in ([], ["--report", "-", "--point"], ["--report", "-", "--profile", "unused"],
                      ["--report", "-", "--as-of", "2026-02-31T08:00:00Z"]):
            p = subprocess.run(cmd + extra, input=b"{}", capture_output=True, timeout=20)
            self.assertEqual(p.returncode, 2)
            self.assertFalse(p.stdout)


if __name__ == "__main__":
    unittest.main()
