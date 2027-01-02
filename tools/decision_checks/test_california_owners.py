"""Check the two role channels and the original C024 denominator without local WARCs."""
from collections import Counter
import json
from pathlib import Path
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import california as ca
import california_owners as owners


def role_body(*entries):
    header = ["Site ID", "SWIS Number"] + ["field"]*6 + ["Is Archived", "Owner Name", "Started On"]
    lines = [",".join(header)]
    for key, name, archived, start in entries:
        fields = ["id", key] + [""]*6 + [archived, name, start, 'private "contact"'] + [""]*10
        lines.append('"' + '","'.join(fields) + '",')
    return "\r\n".join(lines).encode("utf-16-le")


class Ownership(unittest.TestCase):
    def test_project_only_applicable_active_roles(self):
        body = role_body(("site", "A, Inc.", "No", "9/2/2022"), ("site", "Other", "Yes", ""),
                         ("outside", "Other", "No", ""), ("site", "B", "No", ""))
        rows = owners.read_roles(body, "owner", {"site"})
        self.assertEqual(rows, {"site": [dict(name="A, Inc.", row=2, started_on="2022-09-02"),
                                         dict(name="B", row=5, started_on=None)]})
        self.assertNotIn("contact", json.dumps(rows))
        for invalid in (b"", body[:-2], role_body(("site", "", "No", "")),
                        role_body(("site", "Other", "Maybe", "")), role_body(("site", 'a"b', "No", "")),
                        role_body(("site", "Other", "No", "2/29/2011"))):
            with self.assertRaises(ValueError):
                owners.read_roles(invalid, "owner", {"site"})
        with self.assertRaises(ValueError):
            owners.read_roles(body, "operator", {"site"})

    def test_corrections_are_organization_rules_not_id_exceptions(self):
        cases = [("Republic Services Inc (100%)", "Republic Services of Sonoma County, Inc.", "shared_brand"),
                 ("Example Co (66.7%)", "Example Company", "normalized_name"),
                 ("Example Co (%)", "Example Company", "normalized_name"),
                 ("Example Co (.5%)", "Example Company", "normalized_name"),
                 ("Example Co (6.6.7%)", "Example Company", None),
                 ("Example Co (.%)", "Example Company", None),
                 ("Example １ Inc", "Example 1 Inc", None),
                 ("Example ① Inc", "Example 1 Inc", None),
                 ("Example (０%)", "Example", None),
                 ("Example (66.7%) East", "Example East", None),
                 ("Recology Inc", "Recology New Site", "shared_brand"),
                 ("Clover Flat Landfill Inc", "Clover Flat Landfill, Inc.", "normalized_name"),
                 ("Corral de Piedra Land Co (100%)", "Corral De Piedra Land Company", "normalized_name"),
                 ("Recology Inc", "RecologyX", None), ("City of One", "County of Two", None),
                 ("Delta Inc.", "Delta LLC", None), ("Republic Services", "Republican Services", None),
                 ("WM", "City Waste Management Department", None),
                 ("A"*32+" East", "A"*32+" West", None), ("", "", None)]
        for parent, role, expected in cases:
            self.assertEqual(owners.witness(parent, role), expected)
        self.assertEqual(owners.historical_label(cases[0][1]), "PUBLIC")
        self.assertEqual(owners.historical_label("Waste Connections US Inc"), "WCN")

    def test_new_signal_does_not_rewrite_original_role_agreement(self):
        expected = dict(ghgrp_parent="Republic Services Inc", ghgrp_brand="REPUBLIC",
                        swis_owner_brand="PUBLIC", swis_operator_brand="PUBLIC",
                        agree_operator="False", agree_owner="False")
        records = dict(owner=[dict(name="City of Example", row=4, started_on=None)],
                       operator=[dict(name="Republic Services of County A", row=10, started_on=None)])
        result = owners.reconcile("a", expected["ghgrp_parent"], records, expected)
        self.assertFalse(result["owner"]["p02_agrees"])
        self.assertFalse(result["operator"]["p02_agrees"])
        self.assertEqual(result["operator"]["candidates"][0]["signals"], ["shared_brand"])
        self.assertEqual(result["owner"]["candidates"][0]["signals"], [])
        swapped = dict(owner=records["operator"], operator=records["owner"])
        self.assertNotEqual(owners.reconcile("a", expected["ghgrp_parent"], swapped, expected), result)
        for bad in (dict(expected, ghgrp_parent="another"), dict(expected, agree_owner="True"),
                    dict(expected, swis_operator_brand="REPUBLIC")):
            with self.assertRaises(ValueError):
                owners.reconcile("a", expected["ghgrp_parent"], records, bad)

    def test_broad_public_agreement_is_not_an_entity_signal(self):
        expected = dict(ghgrp_parent="City of A", ghgrp_brand="PUBLIC",
                        swis_owner_brand="PUBLIC", swis_operator_brand="PUBLIC",
                        agree_operator="True", agree_owner="True")
        rows = [dict(name="County of B", row=2, started_on=None), dict(name="City of C", row=3, started_on=None)]
        records = dict(owner=rows, operator=rows[::-1])
        result = owners.reconcile("a", "City of A", records, expected)
        self.assertEqual(result["owner"], result["operator"])
        self.assertTrue(result["owner"]["public_category_only"])
        self.assertEqual([x["signals"] for x in result["owner"]["candidates"]], [[], []])

    def test_frozen_denominator_and_legacy_roles(self):
        joined = ca.saved(ca.JOINED, ca.JOINED_SHA)
        reference = ca.saved(ca.JOINED.with_name("ca_owner_operator_check.csv"), owners.REFERENCE_SHA)
        cohort = {r["facility_id"]: dict(excluded_for=[] if r["grade"] in {"A", "B"}
                                        and r["is_open"] == "Y" and r["swis_shared_with_other_fid"] == "False"
                                        else ["outside"]) for r in joined}
        report = dict(sites=cohort)
        chosen = owners.cohort_sites(report, joined, reference)
        self.assertEqual(len(chosen), 57)
        counts = Counter()
        for r in reference:
            parent = owners.historical_label(r["ghgrp_parent"])
            self.assertEqual(r["ghgrp_brand"], parent)
            counts.update([role for role in owners.ROLES if r["agree_"+role] == "True"])
            counts["public"] += parent == "PUBLIC" and r["agree_owner"] == "True"
        self.assertEqual(counts, dict(owner=41, operator=36, public=32))
        for bad in (reference[:-1], reference + reference[:1], reference[:-1] + reference[:1],
                    [dict(reference[0], swis=reference[1]["swis"]), *reference[1:]]):
            with self.assertRaises(ValueError):
                owners.cohort_sites(report, joined, bad)
        for key in ("", "x|y", reference[1]["swis"]):
            altered = [dict(r, swis=key) if r["facility_id"] == reference[0]["facility_id"] else r for r in joined]
            with self.assertRaisesRegex(ValueError, "ambiguous"):
                owners.cohort_sites(report, altered, reference)

    def test_cli_no_inferred_or_undated_input(self):
        here = Path(__file__)
        for case, extra, status in (("california-source", ["--as-of", "2026-12-01T05:46:55Z"], 2),
                                    ("california-owners", ["--as-of", "2026-12-01"], 2),
                                    ("california-owners", ["--as-of", "2026-02-29T00:00:00Z"], 2),
                                    ("california-owners", ["--swis-warc", here], 8)):
            run = subprocess.run([sys.executable, "-I", "-B", here.with_name("check.py"), case, *extra],
                                 capture_output=True, text=True, timeout=10, check=False)
            self.assertEqual(run.returncode, status, run.stderr)
            self.assertNotIn('"result"', run.stdout)
            if status == 8:
                self.assertIn("FWASTE-REF-530", run.stdout)
                self.assertNotIn(here.name, run.stdout)
