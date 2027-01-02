"""BD-228 pre-label identity, time and unit boundaries."""
from copy import deepcopy
import json
from pathlib import Path
from random import Random
import subprocess
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parents[1] / "tests/e2e/bd-228")]
import f3_commitment as reg
import predictions as data
import test_resampling


class PreLabel(unittest.TestCase):
    def freeze(self, doc):
        return reg.freeze(data.encode(doc) + b"\n")[1]

    def rejected(self, doc, code=531):
        with self.assertRaises(reg.Refusal) as raised:
            self.freeze(doc)
        self.assertEqual(raised.exception.code, code)
        self.assertTrue(raised.exception.remedy)

    def test_known_prelabel_receipts_and_fixed_index_schedule(self):
        # Calculated separately by enumerating the ordered pilot and the
        # fixed-width schedule. A candidate never supplies these expectations.
        for state, raw, semantic in (
            ("MI", "sha256:8c35cdfc1fd18a42b84813a2a7e6b67caac2982edc2752ada64e84cd028439ea",
             "sha256:ea14c9d9ab9464d289945914d30e26f7118c6c319f676e7b8fd7b883ce6e57e7"),
            ("NC", "sha256:4bf3cbfda94ee4e668ac42573a18c34fbcfc8bb7257df06181aaf59dfcd67d30",
             "sha256:503750506f94ca54cd3deb6520b2f08648ee41dace656bcdf31264d1fe0c2841"),
        ):
            request = self.freeze(data.predictions(state))
            self.assertEqual(request["predictions_sha256"], raw)
            self.assertEqual(request["commitment"], semantic)
            self.assertFalse(request["witnessed"] or request["publication_authorized"])
            self.assertEqual(request["policy"]["schedule_sha256"], data.pin(data.encode(list(test_resampling.schedule()))))
            self.assertEqual(request["ordered_ids"], [f"{i:02}" for i in range(1, 21)])
            self.assertEqual(request["ordered_ids"], request["disposal_order"])

    def test_file_and_membership_order_are_not_identity(self):
        rng = Random(228)
        doc = data.predictions("MI")
        original = self.freeze(doc)
        for _ in range(24):
            rng.shuffle(doc["eligible"])
            rng.shuffle(doc["markets"])
            for row in doc["markets"]:
                rng.shuffle(row["members"])
            candidate = self.freeze(doc)
            self.assertNotEqual(candidate["predictions_sha256"], original["predictions_sha256"])
            self.assertEqual(candidate["commitment"], original["commitment"])

    def test_every_endpoint_and_source_is_bound_without_moving_the_clock(self):
        doc = data.predictions("NC")
        original = self.freeze(doc)["commitment"]
        for i in range(20):
            for field in ("twin_life", "ghgrp_only_life"):
                for end in ("lo", "hi"):
                    altered = deepcopy(doc)
                    value = altered["markets"][i][field]
                    value[end] += ".1"
                    self.assertNotEqual(self.freeze(altered)["commitment"], original)
        for field in ("geometry_digest", "catchment_digest", "is_publishing_state", "members", "unknowns",
                      "cells", "empty_reason", "eligibility", "baseline", "predictor", "catchment"):
            changed = data.predictions("MI")
            before = self.freeze(changed)["commitment"]
            row = changed["markets"][0]
            if field in reg.METHODS:
                changed["methods"][field] = data.token("other")
            elif field == "cells":
                row["cells"]["baseline"]["locator"] = "another-cell"
            elif field == "empty_reason":
                changed["markets"][9]["empty_reason"] = "missing_evidence"
            elif field == "members":
                row["members"][0] = "another-site"
            elif field == "unknowns":
                row["unknowns"] = row["members"][:1]
            elif field == "is_publishing_state":
                for market in changed["markets"][:10]:
                    market[field] = False
            else:
                row[field] = data.token("changed")
            self.assertNotEqual(self.freeze(changed)["commitment"], before, field)

    def test_eligible_tie_and_exact_tonnage(self):
        doc = data.predictions("MI")
        doc["eligible"][-1]["disposal_st"] = "80.000000000000000001"
        self.rejected(doc)
        doc["eligible"][-1]["disposal_st"] = "79.999999999999999999"
        self.assertEqual(self.freeze(doc)["disposal_order"][-1], "20")
        doc["eligible"][-1]["market_id"] = "01"
        self.rejected(doc)

    def test_prelabel_schema_rejects_even_null_ranks_and_missing_metadata(self):
        doc = data.predictions("MI")
        for fields in (dict(holdout_scarcity_rank=None), dict(rank=4), dict(market_id="02"),
                       dict(market_id="  "), dict(is_holdout_state=True), dict(is_publishing_state=1),
                       dict(unmatched_sites_retained=True), dict(unknowns=["not-enrolled"]), dict(members=[]),
                       dict(twin_life=None), dict(empty_reason="contradiction"), dict(geometry_digest=""),
                       dict(twin_life=dict(data.life(1, "regional_life"), unit="cy"))):
            changed = deepcopy(doc)
            changed["markets"][0].update(fields)
            self.rejected(changed)
        for field in ("cells", "unknowns", "unmatched_sites_retained", "twin_life", "catchment_digest"):
            changed = deepcopy(doc)
            del changed["markets"][0][field]
            self.rejected(changed)
        doc["markets"][0]["cells"]["baseline"]["rank"] = 1
        self.rejected(doc)

    def test_both_clocks_and_freshness_are_inclusive(self):
        doc = data.predictions("NC")
        for cell in (doc["eligibility_cell"], *doc["markets"][11]["cells"].values()):
            cell.update(valid_from=doc["cut"], known_from=doc["cut"], fresh_until=doc["cut"])
            self.freeze(doc)
            for key in ("valid_from", "known_from"):
                cell[key] = "2026-01-01T00:00:01Z"
                self.rejected(doc, 215)
                cell[key] = doc["cut"]
            cell["fresh_until"] = "2025-12-31T23:59:59Z"
            self.rejected(doc, 231)
            cell["fresh_until"] = doc["cut"]
        cell.update(source="nc.swar", vintage="synthetic-fy25")
        self.rejected(doc, 251)

    def test_cli_reports_a_refusal_and_recovers_without_leaking_input(self):
        def call(raw, status):
            result = subprocess.run([sys.executable, "-I", "-B", HERE / "f3_review.py", "freeze", "-"],
                                    timeout=20, input=raw, capture_output=True)
            self.assertEqual(result.returncode, status, result.stderr)
            self.assertFalse(result.stderr)
            response = json.loads(result.stdout)
            self.assertEqual(response["exit"], status)
            self.assertEqual(response["ok"], status == 0)
            self.assertFalse(any(response["no_claim"].values()))
            self.assertNotIn(b"PRIVATE", result.stdout)
            return response

        raw = data.encode(data.predictions("MI"))
        first = call(raw, 0)
        self.assertEqual(first["as_of"], "2026-01-01T00:00:00Z")
        for bad in (b'{"PRIVATE":1,' + raw[1:], b'{"markets":[],' + raw[1:], b"["*5000, raw + raw):
            error = call(bad, 8)
            self.assertEqual(error["refusals"][0]["code"], "FWASTE-REF-531")
            self.assertTrue(error["next_actions"])
            self.assertNotIn("result", error["result"])
        self.assertEqual(call(raw, 0), first)


if __name__ == "__main__":
    unittest.main()
