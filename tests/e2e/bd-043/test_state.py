"""Check the installed replay's input and movement checks with the existing synthetic pilot."""
from copy import deepcopy
import hashlib
import json
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import state


class StateReplay(unittest.TestCase):
    def test_an_excluded_source_row_and_every_old_version_are_bound(self):
        original = HERE / "pilot-cards.json"
        compiled = json.loads(original.read_bytes())
        pin = "sha256:" + hashlib.sha256(original.read_bytes()).hexdigest()
        self.assertEqual(state.checked_pin(original, compiled), pin)

        omitted = deepcopy(compiled)
        omitted["sites"]["2000004"].pop(0)
        wrong = deepcopy(compiled)
        wrong["sites"]["2000002"][0]["records"][0]["row"] += 1
        extra = deepcopy(compiled)
        extra["sites"]["2000005"].append(dict(extra["sites"]["2000005"][-1], known_from="2026-12-22T01:02:03Z"))
        with TemporaryDirectory() as folder:
            for i, variant in enumerate((omitted, wrong, extra)):
                path = Path(folder) / str(i)
                raw = state.state_cards.site_index.encode(variant)
                state.state_cards.site_index.write_new(raw, path)
                with self.assertRaisesRegex(ValueError, "exactly these captures"):
                    state.checked_pin(path, compiled)
                self.assertEqual(path.read_bytes(), raw)
            trailing = Path(folder) / "long"
            trailing.write_bytes(original.read_bytes() + b"\n")
            with self.assertRaisesRegex(ValueError, "exactly these captures"):
                state.checked_pin(trailing, compiled)
        self.assertEqual(state.checked_pin(original, compiled), pin)

    def test_exclusions_are_read_at_the_selected_second(self):
        cards = json.loads((HERE / "pilot-cards.json").read_bytes())
        self.assertEqual(state.exclusions(cards, "2026-12-01T05:46:54Z"), {"not_yet_known": 3, "shared_permit": 2})
        self.assertEqual(state.exclusions(cards, state.FIRST), {"shared_permit": 2, "unmatched": 1})

    def test_a_file_received_early_does_not_disclose_an_unadmitted_edition(self):
        cards = json.loads((HERE / "pilot-cards.json").read_bytes())
        notices = cards["sources"]
        for name, source in notices.items():
            if name.endswith("@2026-12-20"):
                source["captured_at"] = "2026-12-20T20:36:20Z"
        old = {k: v for k, v in notices.items() if not k.endswith("@2026-12-20")}
        new = {k: v for k, v in notices.items() if not k.endswith("@2026-12-01")}
        before = "2026-12-20T20:36:24Z"
        admitted = "2026-12-20T20:36:25Z"
        state.check_notices(dict(sources=old), cards, before)
        state.check_notices(dict(sources=new), cards, admitted)
        wrong = deepcopy(old)
        wrong["tx.as187@fy2024"]["attribution"] = "Different notice"
        for reported, cut in ((notices, before), (notices, admitted), (wrong, before), (old, admitted)):
            with self.assertRaisesRegex(ValueError, "source notices"):
                state.check_notices(dict(sources=reported), cards, cut)

    def test_a_plan_accounts_for_the_whole_cohort_and_the_independent_joins(self):
        cards = json.loads((HERE / "pilot-cards.json").read_bytes())
        index = json.loads((HERE / "pilot-index.json").read_bytes())
        sites = {k: dict(state=r["place"]["state"], is_open="Y" if r["open_2023"] else "N")
                 for k, r in index["hh"].items()}
        texas = {"2000001": (600, (1000, 1000))}
        ca = {"2000004": (946, (40, 90)), "2000005": (-65, (40, 90))}
        rows = state.bench_plan(sites, cards, state.FIRST, texas, ca)
        self.assertEqual([r["state"] for r in rows], ["CA", "TX"])
        self.assertEqual([r["unit"] for r in rows], ["st/cy", "ratio"])
        self.assertEqual([r["planned"] for r in rows], [dict(reporters=3, open_2023=3)] * 2)
        self.assertEqual(rows[0]["observed"], dict(compared=2, by_grade={"A": 2}, state_figure_is_zero=0,
                                                  left_out={"unmatched": 1}))
        self.assertEqual(rows[1]["observed"], dict(compared=1, by_grade={"A": 1}, state_figure_is_zero=0,
                                                  left_out={"shared_permit": 2}))
        with self.assertRaisesRegex(ValueError, "TX roster"):
            state.bench_plan(sites, cards, state.FIRST, {"2000003": texas["2000001"]}, ca)

    def test_removing_evidence_cannot_claim_a_resolution(self):
        args = ([("a",), ("b",)], [("c",)], {"a", "b", "c"}, {"b", "c"})
        movement = dict(newly_flagged=["c"], no_longer_comparable=["a"], now_overlapping=["b"])
        state.check_receipt(movement, *args)
        for field, wrong in (("newly_flagged", []), ("no_longer_comparable", []),
                             ("now_overlapping", ["a", "b"]), ("now_overlapping", [])):
            with self.assertRaisesRegex(ValueError, "SWIS change report"):
                state.check_receipt(dict(movement, **{field: wrong}), *args)


if __name__ == "__main__":
    unittest.main()
