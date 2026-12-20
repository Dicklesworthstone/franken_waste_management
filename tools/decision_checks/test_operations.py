"""Synthetic release, fuel, geometry and state-register checks. No operator data."""
from hashlib import sha256
import io
from pathlib import Path
import sys
import tempfile
import unittest
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
import us_assets as assets
from us_assets import massdep, operations, payload, power


def row(fuel="MSB"):
    data = dict(A="42", B="N", D="Synthetic", E="Unit Operator", F="711", G="MA", N="ST", O=fuel, R="M",
                S="short tons", CN="12", CP="121", CR="-1.2", CS="2025")
    return dict(data, **dict.fromkeys(power.QUANTITY, "1"), **dict.fromkeys(power.NET, "-0.1"))


def worksheet(rows):
    raw = io.BytesIO()
    with zipfile.ZipFile(raw, "w") as book:
        book.writestr("xl/worksheets/sheet1.xml",
                      '<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">'
                      '<sheetData>'+rows+'</sheetData></worksheet>')
    return raw.getvalue()


class OperationInputs(unittest.TestCase):
    def test_wrong_source_refused_before_opening_a_warc(self):
        raw = operations.receipt("massdep", {}, "2026-01-01T00:00:00Z")
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            (root/"observation.json").write_bytes(raw)
            with self.assertRaises(payload.Refusal) as error:
                operations.read("eia", root, sha256(raw).hexdigest())
            self.assertEqual((error.exception.status, error.exception.code), (7, 252))
            with self.assertRaises(payload.Refusal) as error:
                operations.read("massdep", root, "0"*64)
            self.assertEqual(error.exception.code, 530)
            with self.assertRaises(payload.Refusal):
                operations.read("massdep", root, sha256(raw).hexdigest())

    def test_sheet_uses_cached_values_and_refuses_repetition(self):
        cell = '<c r="A1"><f>1+1</f><v>11</v></c>'
        item = '<row r="1">'+cell+'</row>'
        self.assertEqual(list(operations.sheet(worksheet(item), 1)), [(1, {"A": "11"})])
        for rows in (item+item, '<row r="1">'+cell+cell+'</row>', item.replace("A1", "B2"),
                     '<row r="1"><c r="A1" t="s"><v>-1</v></c></row>'):
            with self.assertRaises(payload.Refusal):
                list(operations.sheet(worksheet(rows), 1))

    def test_monthly_values_do_not_erase_zeros_or_losses(self):
        got = power.energy_row(dict(row(), T=".", U="0", CB=".", CC="0"), 2025, 2, 99)
        self.assertEqual(got["monthly_quantity"][:3], [None, "0", "1"])
        self.assertEqual(got["monthly_net_mwh"][:3], [None, "0", "-0.1"])
        self.assertEqual((got["sheet"], got["row"], got["net_mwh"]), (2, 99, "-1.2"))

    def test_bad_units_periods_and_totals_refused(self):
        for change in (dict(CS="2024"), dict(O="LFG"), dict(CR="0"), dict(CN="11"),
                       dict(CP="NaN"), dict(CN="."), dict(T="inf"), dict(G="ZZ")):
            with self.subTest(change=change), self.assertRaises(payload.Refusal):
                power.energy_row(dict(row(), **change), 2025, 1, 2)

    def test_periods_must_be_disjoint_even_when_chp_changes(self):
        a = power.energy_row(row(), 2025, 1, 20)
        b = dict(a, chp="Y", row=21)
        with self.assertRaises(payload.Refusal):
            power.check_periods([a, b])
        for k in ("monthly_quantity", "monthly_net_mwh"):
            b[k] = [None]*8 + a[k][8:]
            a[k] = a[k][:8] + [None]*4
        split = power.plant(2025, "42", row(), [a, b], None)
        self.assertEqual(split["fuel"]["MSB"]["rows"], 2)
        self.assertIn("Combined heat and power differs by period", split["issues"])

    def test_municipal_components_separate_from_volume_and_plant_outputs(self):
        a, b, c = [power.energy_row(r, 2025, 1, i) for i, r in enumerate(
            [row(), row("MSN"), dict(row("LFG"), S="mcf")], 12)]
        place = (7, dict(G="MA", C="42", K="-71", J="42"))
        obj = power.plant(2025, "42", row(), [a, b, c], place)
        self.assertEqual(obj["details"]["MSW fuel consumed (short tons)"], "24")
        self.assertEqual(obj["fuel"]["LFG"]["unit"], "mcf")
        self.assertIn("Negative annual net generation", obj["issues"])
        self.assertEqual(assets.citations(obj), {"eia923-2025", "eia860-2025"})
        with self.assertRaises(payload.Refusal):
            power.plant(2025, "100", row(), [a], place)
        unknown = power.plant(2025, "42", row(), [a], None)
        self.assertIsNone(unknown["point"])
        self.assertNotIn("MSW fuel consumed (short tons)", unknown["details"])
        self.assertEqual(assets.citations(unknown), {"eia923-2025"})

    def test_state_plane_and_unresolved_multiple_locations(self):
        self.assertEqual(massdep.geographic(200000, 750000), [-71.5, 41])
        with self.assertRaises(payload.Refusal):
            massdep.geographic(0, 0)
        part = dict(point=[-71, 42])
        self.assertEqual(massdep.anchor([part, part]), part["point"])
        self.assertIsNone(massdep.anchor([]))
        self.assertIsNone(massdep.anchor([part, dict(point=[-70, 42])]))

    def test_change_separates_zero_from_missing_and_preserves_units(self):
        def plant(code, years):
            return {"power_history": [dict(id=code, year=y, fuel={"LFG": dict(quantity=q, unit="mcf")})
                                      for y, q in years.items()]}
        a = plant("a", {2023: "10", 2025: "0"})
        b = plant("b", {2023: "8"})
        c = plant("c", {2025: "5"})
        comparison = power.trends([c, a, b])["LFG"]
        self.assertEqual((comparison["both"], comparison["matched_change"], comparison["change"]), (1, "-10", "-13"))
        self.assertEqual((comparison["first_only"], comparison["last_only"]), (["b"], ["c"]))
        self.assertIsNone(comparison["annual"]["2024"]["quantity"])
        self.assertEqual(comparison["annual"]["2025"], dict(quantity="5", positive=1, plants=2))
        self.assertIsNone(power.trends([b])["LFG"]["change"])
        with self.assertRaises(payload.Refusal):
            power.trends([a, a])
        c["power_history"][0]["fuel"] = {"MSB": dict(unit="short tons", quantity="11")}
        with self.assertRaises(payload.Refusal):
            power.trends([c])

    def test_dumping_grounds_and_inactive_landfills_are_not_active_landfills(self):
        def account(code, status, county=None):
            return dict(kinds=[massdep.classify("Land Disposal", code)], map_county=county, status=status,
                        details={"Waste category": "ASH"})
        counts = massdep.landfill_counts([account("LF", "Active"), account("ClsdCLF", "Closed", "25003"),
                                         account("CSU-DG", "Inactive"), account("CSU-LF", "Inactive")])
        self.assertEqual(counts["unassigned"]["active_waste"], {"ASH": 1})
        self.assertEqual(counts["unassigned"]["accounts"], 2)
        self.assertEqual(counts["25003"]["active_waste"], {})
        with self.assertRaises(payload.Refusal):
            massdep.classify("Land Disposal", "unknown")


if __name__ == "__main__":
    unittest.main()
