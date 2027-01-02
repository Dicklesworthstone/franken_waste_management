"""A rank file may be opened only after the earlier authorization has checked out."""
from pathlib import Path
from random import Random
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parents[1] / "tests/e2e/bd-228")]
import archives
import f3_commitment as reg
import predictions as data


def raw(value):
    return data.encode(value) + b"\n"


class Admission(unittest.TestCase):
    def load(self, state):
        self.predictions = data.predictions(state)
        self.receipt = archives.receipt(state)
        self.labels = archives.labels(state)
        self.options = dict(receipt_pin=archives.PINS[state][2], registered_by=archives.ARCHIVE_CUT,
                            labels_pin=archives.PINS[state][3], as_of=archives.REVIEW_CUT)
        self.opened = 0

    def read_labels(self):
        self.opened += 1
        return raw(self.labels)

    def join(self):
        self.opened = 0
        return reg.join(raw(self.predictions), raw(self.receipt), self.read_labels, **self.options)[2]

    def refused(self, code, status, opened):
        with self.assertRaises(reg.Refusal) as error:
            self.join()
        self.assertEqual((error.exception.code, error.exception.status), (code, status))
        self.assertTrue(error.exception.remedy)
        self.assertEqual(self.opened, opened)

    def test_both_synthetic_archives_and_exact_id_order(self):
        for state in ("MI", "NC"):
            self.load(state)
            initial = self.join()
            self.assertEqual(self.opened, 1)
            self.assertEqual(initial["scope"], "synthetic")
            self.assertTrue(initial["original_prediction_bytes"])
            self.assertFalse(initial["execution_authorized"] or initial["publication_authorized"])
            sequence = [(row["market_id"], row["holdout_scarcity_rank"]) for row in initial["markets"]]
            self.assertEqual(sequence, [(f"{i:02}", i) for i in range(1, 21)])
            self.predictions["markets"].reverse()
            moved = self.join()
            self.assertFalse(moved["original_prediction_bytes"])
            self.assertNotEqual(moved["predictions_sha256"], initial["predictions_sha256"])
            self.assertEqual(moved["markets"], initial["markets"])
            self.labels["ranks"].reverse()
            self.refused(530, 8, 1)
            # A separately archived, reordered release keeps its semantic commitment.
            self.options["labels_pin"] = data.pin(raw(self.labels))
            repacked = self.join()
            self.assertNotEqual(repacked["labels_sha256"], initial["labels_sha256"])
            for field in ("label_commitment", "joined_sha256", "markets"):
                self.assertEqual(repacked[field], initial[field])

    def test_earlier_receipt_required_before_any_labels_are_read(self):
        for option, invalid, code, status in (
            ("registered_by", None, 216, 4), ("receipt_pin", None, 216, 4),
            ("receipt_pin", data.token("alternate"), 530, 8),
            ("registered_by", "2026-01-02T23:59:59Z", 216, 4),
            ("registered_by", "2026-12-02T00:00:01Z", 216, 4),
            ("registered_by", "2026-02-29T00:00:00Z", 531, 8),
            ("as_of", "2027-01-01T00:00:00Z", 250, 7),
        ):
            self.load("MI")
            self.options[option] = invalid
            self.refused(code, status, 0)
        for changes, code, status in (
            (dict(strength="local_sequence"), 216, 4),
            (dict(witness="forecast-team"), 216, 4),
            (dict(scope="independent_review"), 250, 7),
            (dict(use="publication"), 250, 7),
            (dict(authorized_at="2026-01-03T00:00:01Z"), 250, 7),
            (dict(witnessed_at="2025-12-31T23:59:59Z"), 216, 4),
            (dict(valid_until="2026-12-01T23:59:59Z"), 250, 7),
            (dict(commitment=data.token("different")), 531, 8),
        ):
            self.load("MI")
            self.receipt.update(changes)
            # Even an authentic archived file can record a late or inapplicable approval.
            self.options["receipt_pin"] = data.pin(raw(self.receipt))
            self.refused(code, status, 0)

    def test_the_candidate_cannot_choose_its_own_receipt(self):
        self.load("NC")
        self.predictions["markets"][0]["twin_life"]["hi"] = "9.01"
        self.refused(531, 8, 0)
        _, replaced = reg.freeze(raw(self.predictions))
        self.receipt.update(commitment=replaced["commitment"], predictions_sha256=replaced["predictions_sha256"])
        self.refused(530, 8, 0)
        self.load("NC")
        self.assertEqual(len(self.join()["markets"]), 20)

    def test_replacing_or_exchanging_ranks_requires_a_new_release(self):
        self.load("MI")
        rng = Random(1208)
        for _ in range(24):
            i, j = rng.sample(range(20), 2)
            a, b = [self.labels["ranks"][k] for k in (i, j)]
            a["rank"], b["rank"] = b["rank"], a["rank"]
            self.refused(530, 8, 1)
            a["rank"], b["rank"] = b["rank"], a["rank"]
        for field in ("renamed", "repeated", "missing", "extra", "type", "overflow", "negative"):
            self.load("NC")
            rows = self.labels["ranks"]
            if field == "missing":
                rows.pop()
            elif field == "extra":
                rows.append(dict(rows[-1]))
            elif field in ("renamed", "repeated"):
                rows[0]["market_id"] = "01 " if field == "renamed" else "02"
            else:
                rows[0]["rank"] = {"type": True, "overflow": 2**32, "negative": -1}[field]
            self.options["labels_pin"] = data.pin(raw(self.labels))
            self.refused(531, 8, 1)

    def test_stale_future_or_recycled_labels_remain_unavailable(self):
        for changes, code, status in (
            (dict(scope="pilot"), 531, 8),
            (dict(receipt_sha256=archives.PINS["NC"][2]), 531, 8),
            (dict(holdout=archives.labels("NC")["holdout"]), 531, 8),
            (dict(source_snapshot=data.token("baseline/snapshot")), 251, 3),
            (dict(lineage=data.token("twin/root")), 251, 3),
            (dict(lineage=data.token("tons/root")), 251, 3),
            (dict(released_at=archives.ARCHIVE_CUT), 216, 4),
            (dict(known_from="2026-12-02T00:00:01Z"), 215, 3),
            (dict(known_from="2026-03-10T23:59:59Z"), 215, 3),
            (dict(fresh_until="2026-12-01T23:59:59Z"), 231, 4),
        ):
            self.load("MI")
            self.labels.update(changes)
            self.options["labels_pin"] = data.pin(raw(self.labels))
            self.refused(code, status, 1)
        self.load("MI")
        self.labels.update(known_from=archives.REVIEW_CUT, fresh_until=archives.REVIEW_CUT)
        self.options["labels_pin"] = data.pin(raw(self.labels))
        self.assertEqual(self.join()["known_from"], archives.REVIEW_CUT)


if __name__ == "__main__":
    unittest.main()
