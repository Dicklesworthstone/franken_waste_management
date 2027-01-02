"""Independent controls for the C024 reader checks. The synthetic cards contain no state data."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import owners

PILOT = HERE.parent / "bd-043"
INDEX = json.loads((PILOT / "pilot-index.json").read_bytes())
CARDS = json.loads((PILOT / "pilot-cards.json").read_bytes())
FIRST, LATER = (c["known_from"] for c in CARDS["sites"]["2000004"])


class Ownership(unittest.TestCase):
    def test_a_shared_word_is_not_a_parent(self):
        self.assertEqual(owners.comparison("Waste Management Inc", "Waste Management, Inc."),
                         dict(name="WASTE MANAGEMENT INC", brand="WASTE MANAGEMENT", signal="normalized_name"))
        self.assertEqual(owners.comparison("Recology", "Recology Elsewhere"),
                         dict(name=None, brand="RECOLOGY", signal="shared_brand"))
        for parent, role in [("Example County", "Example City"), ("Recology", "RecologyX"),
                             ("US Government", "United States"), ("City of Recology", "Recology")]:
            self.assertEqual(owners.comparison(parent, role), dict(name=None, brand=None, signal="unresolved"))

    def test_role_multisets_include_missing_dates_and_duplicate_names(self):
        first, latest = CARDS["sites"]["2000004"]
        self.assertEqual(owners.changed(first, latest), ["owner"])
        other = deepcopy(first)
        other["roles"].reverse()
        other["roles"][0]["row"] += 17
        self.assertFalse(owners.changed(first, other))
        other["roles"][0]["started_on"] = LATER[:10]
        other["roles"].append(dict(first["roles"][0], row=21))
        self.assertEqual(owners.changed(first, other), ["owner", "operator"])
        rows = owners.state_rows("Example County", other, CARDS["sources"], "2026-12-19T23:59:59Z")
        self.assertEqual([r["timing"] for r in rows], ["starts_later", "start_unknown", "start_unknown"])
        rows = owners.state_rows("Example County", other, CARDS["sources"], "2026-12-20T00:00:00Z")
        self.assertEqual(rows[0]["timing"], "started")

    def test_role_source_parent_index_and_admission_are_bound(self):
        # Hand count the four statements for the printed county and the separate operator.
        hh = INDEX["hh"]["2000004"]["dimension"]
        parent = dict(name="EXAMPLE COUNTY", role="parent", source="epa.ghgrp_hh_tt", share="100",
                      reporting_year="2023", citation=hh, known_from=hh["captured_at"])
        match = dict(name="EXAMPLE COUNTY", signal="normalized_name", brand=None)
        listing = dict(name="Example County", role="owner", source="epa.lmop", record="lmop:24",
                       release="2024-09", known_from=INDEX["lmop_at"], workbook_row=3, parent_comparison=match)
        source = dict(source="ca.swis", started_on=None, timing="start_unknown", captured_at=FIRST,
                      known_from=FIRST, sha256="e" * 64, grade="A", attribution="Example notice")
        operator = dict(source, role="operator", name="Example Operator LLC", row=9,
                        release="ca.swis.operator@2026-12-01",
                        parent_comparison=dict(name=None, signal="unresolved", brand=None))
        owner = dict(source, role="owner", name="Example County", row=8,
                     release="ca.swis.owner@2026-12-01", parent_comparison=match)
        answer = dict(site=dict(id="hh:2000004", name="Example 2000004", state="CA", county="Test"),
                      statements=[parent, listing, operator, owner], earlier=[],
                      parent_statements=dict(names={"EXAMPLE COUNTY": [0]}, brands={}),
                      distinct_names={"EXAMPLE COUNTY": ["ca.swis", "epa.ghgrp_hh_tt", "epa.lmop"],
                                      "EXAMPLE OPERATOR LLC": ["ca.swis"]})

        def check(response, cut=FIRST):
            return owners.check_site(response, INDEX, CARDS, "2000004", cut)

        self.assertEqual(check(answer), [operator, owner])
        for cut in ("2026-12-01T05:46:54Z", LATER):
            with self.assertRaises(ValueError):
                check(answer, cut)
        for field, value in [("role", "owner"), ("row", 8), ("known_from", LATER),
                             ("started_on", "2026-12-01"), ("sha256", "0" * 64), ("parent_comparison", match)]:
            edited = deepcopy(answer)
            edited["statements"][2][field] = value
            with self.assertRaises(ValueError):
                check(edited)
        for field in ("statements", "distinct_names", "parent_statements", "earlier"):
            with self.assertRaises(ValueError):
                check(dict(answer, **{field: None}))
        answer["parent_statements"]["names"]["EXAMPLE COUNTY"] = [False]
        with self.assertRaises(ValueError):
            check(answer)


if __name__ == "__main__":
    unittest.main()
