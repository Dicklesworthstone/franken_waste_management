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
    def test_native_comparison_preserves_source_precision_and_missing_reasons(self):
        snap = dict(id="snap:test", valid_from="2026-12-01", known_from="2026-12-02T01:02:03Z")
        first = {"SWIS Number": "private", "Site Name": "Example", "Activity": "Landfill",
                 "Activity Operational Status": "Active", "County": "A", "EPA Federal RegistryID": "00111",
                 "Latitude": "35.1234565", "Longitude": "-118.3333335",
                 "Capacity UoM": "Cubic Yards", "Remaining Capacity": "0.00",
                 "Max Permit Capacity": "9007199254740993.25", "Remaining Capacity Date": "4/1/2026 12:00:00 AM",
                 "Cease Operation": "7/20/2072", "Cease Operation Type": "Estimated"}
        second = first | {"Activity": "Other", "Capacity UoM": "Tons", "Remaining Capacity": "40",
                          "Remaining Capacity Date": "", "EPA Federal RegistryID": "", "Cease Operation": "1/1/4820"}
        records = [(2, first), (3, second)]
        base = dict(swis_number="private", site_name="Example", county="A", status="Active",
                    known_from=snap["known_from"], valid_from=snap["valid_from"], source_snapshot=snap["id"],
                    location=dict(lat_e6=35123456, lon_e6=-118333334), header_shift_repaired=True,
                    closure_basis="Estimated")
        volume = dict(base, activity="Landfill", remaining_capacity_cy="0.00", frs_id="00111",
                      permitted_capacity_cy="9007199254740993.25", measured_on="2026-04-01", closure_year=2072)
        other = dict(base, activity="Other", capacity_missing='the state gives 40 in "Tons"',
                     closure_missing="refused: FWASTE-REF-905: closure year 4820 exceeds 2200 "
                                     "(extrapolation sentinel, never a calendar closure date)")
        report = dict(adapter="ca.calrecycle_swis_rdrs", swis_count=2, with_capacity=1,
                      swis_records=[volume, other], rdrs_years=None)
        expected = dict(activities=2, with_capacity_cy=1, with_measurement_date=1, excluded_closure_years=1)
        self.assertEqual(swis.compare_native(records, snap, report), expected)
        for change in [dict(header_shift_repaired=False), dict(header_shift_repaired=1), dict(frs_id="111"),
                       dict(remaining_capacity_cy=0), dict(permitted_capacity_cy="9007199254740994"),
                       dict(source_snapshot="snap:later"), dict(valid_from="2026-12-02"),
                       dict(known_from="2026-12-02T01:02:02Z"), dict(measured_on="2026-04-02"),
                       dict(location=dict(lat_e6=35123457, lon_e6=-118333334)), dict(county="B")]:
            with self.subTest(change=change), self.assertRaises(payload.Refusal) as caught:
                swis.compare_native(records, snap, dict(report, swis_records=[volume | change, other]))
            self.assertEqual(caught.exception.code, 531)
            self.assertNotIn("private", str(caught.exception))
        for bad in ([other, volume], [volume], [volume, volume], [volume, dict(other, closure_year=4820)],
                    [volume, dict(other, remaining_capacity_cy="40")], [volume, dict(other, capacity_missing="")]):
            with self.assertRaises(payload.Refusal):
                swis.compare_native(records, snap, dict(report, swis_records=bad))
        for bad in (dict(with_capacity=True), dict(swis_count=1), dict(rdrs_years={}), dict(extra=True)):
            with self.assertRaises(payload.Refusal):
                swis.compare_native(records, snap, report | bad)
        for bad in ([], records * 2, [(2, first | {"SWIS Number": ""})],
                    [(2, first | {"Remaining Capacity": "01"})]):
            with self.assertRaises(payload.Refusal) as caught:
                swis.compare_native(bad, snap, report)
            self.assertEqual(caught.exception.code, 254)
        for unit, value, reason in [("", "35", "the state gives 35 without a unit"),
                                    ("Cubic Yards", "", "the state gives no remaining capacity")]:
            row = second | {"Capacity UoM": unit, "Remaining Capacity": value, "Latitude": "", "Cease Operation": ""}
            parsed = swis.native_activity(row, snap)
            self.assertEqual(parsed["capacity_missing"], reason)
            self.assertFalse({"remaining_capacity_cy", "location", "closure_missing", "closure_year"} & parsed.keys())
        self.assertEqual(swis.compare_native(records, snap, report), expected)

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
