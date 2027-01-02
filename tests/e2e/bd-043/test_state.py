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
