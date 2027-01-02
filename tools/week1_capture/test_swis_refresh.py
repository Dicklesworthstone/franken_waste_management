"""Synthetic checks of the isolated SWIS lane, with no actual export data."""
import hashlib
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import admission
import payload
import refresh
import swis_refresh as swis


class Isolated(unittest.TestCase):
    def test_swis_reader_checks_scope_and_digest_before_accessing_exports(self):
        root = Path(tempfile.mkdtemp(prefix="fwaste-isolation-"))
        raw = admission.canonical({"scope": "counts"})
        with (root / "observation.json").open("xb") as output:
            output.write(raw)
        for pin, code in [(hashlib.sha256(raw).hexdigest(), 254), ("0" * 64, 530)]:
            with self.assertRaises(payload.Refusal) as caught:
                swis.checked(root, pin)
            self.assertEqual(caught.exception.code, code)

    def test_federal_reader_rejects_swis_before_accessing_payloads(self):
        self.assertNotIn(swis.SCOPE, refresh.SOURCES)
        root = Path(tempfile.mkdtemp(prefix="fwaste-isolation-"))
        raw = admission.canonical({"scope": swis.SCOPE})
        with (root / "observation.json").open("xb") as out:
            out.write(raw)
        for scope in refresh.SOURCES:
            with self.assertRaises(payload.Refusal) as caught:
                refresh.inputs(root, scope, hashlib.sha256(raw).hexdigest())
            self.assertEqual((caught.exception.code, caught.exception.status), (252, 7))

    def test_blank_duplicate_and_empty_keys_cannot_silently_win(self):
        site = dict(swis="sample", activity="a", **dict.fromkeys(swis.MEASURES))
        for rows in ([], [site, site], [site | dict(activity="")]):
            with self.assertRaises(payload.Refusal):
                swis.dispositions(rows)

    def test_counts_ignore_reordering_and_never_sum_quantities_or_identify_a_site(self):
        site = dict(swis="private-key", activity="a", **dict.fromkeys(swis.MEASURES))
        left = swis.dispositions([site, site | dict(activity="b"), site | dict(activity="c")])
        right = swis.dispositions([site | dict(activity="d"), site | dict(activity="b"),
                                   site | dict(rem_cap=0, rem_cap_date="later")])
        changes = swis.differences(left, right)
        self.assertEqual(changes, dict(added=1, removed=1, common=2, changed=1, changed_fields=dict(
            rem_cap=1, rem_cap_date=1, max_permit_cap=0, act_status=0, cap_uom=0)))
        self.assertNotIn("private-key", str(changes))

    def test_header_drift_and_invalid_utf16_are_quarantined(self):
        for body in (b"a", "a,b\nx,y".encode("utf-16-le")):
            with self.assertRaises(payload.Refusal) as caught:
                swis.exports([dict(url=swis.california.URL, body=body)], {"SiteActivityExports": "0" * 64})
            self.assertEqual((caught.exception.code, caught.exception.status), (254, 4))

    def test_exact_support_counts_sites_and_preserves_ambiguity(self):
        a = dict(swis="private-site", frs_id="old", activity="one", act_status="Active")
        rows = [a, a | dict(activity="two"), a | dict(swis="private-b", act_status="Closing"),
                a | dict(swis="private-c", frs_id="new", act_status="Inactive"),
                a | dict(swis="private-d", frs_id="new", act_status="Closed")]
        pairs = {"reporter": ("old", "new"), "other": ("", "unknown")}
        expected = {"reporter": dict(prior_id="multiple_sites", later_id="one_site"),
                    "other": dict(prior_id="missing_id", later_id="no_exact_match")}
        self.assertEqual(swis.exact_support(rows, pairs), expected)
        self.assertEqual(swis.exact_support(reversed(rows), pairs), expected)
        self.assertEqual(swis.exact_support(rows[:2], pairs)["reporter"],
                         dict(prior_id="one_site", later_id="no_exact_match"))
        with self.assertRaises(payload.Refusal) as caught:
            swis.exact_support([a, a | dict(activity="two", frs_id="new")], pairs)
        self.assertEqual(caught.exception.code, 254)
