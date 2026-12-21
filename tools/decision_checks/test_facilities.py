"""Prevent record collapse, industrial overcounts and permit joins across unrelated clocks."""
from copy import deepcopy
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import facilities as f
from facilities import epa, payload


def sample(code, registry="", reporter="", rcra="", address=""):
    r = [""]*133
    r[:5] = [registry, "Example", address, "City", "IL"]
    r[14:16] = ["40", "-89"]
    r[48:54] = ["N", "N", "N", "Y" if rcra else "N", "N", "Y" if reporter else "N"]
    r[89], r[119], r[123] = rcra, reporter, code
    return r


def inventory():
    def record(key, frs="", reporter="", address=""):
        return dict(id=key, source=key.split(":")[0], frs=frs, reporter=reporter, address=address, city="City",
                    state="IL", point=[-88., 40.], map_county=None, kinds=[])
    return dict(shapes={}, counties={}, records=[
        record("hh:1234567", "110000000001", "1234567", "10 North Main Street"),
        record("lmop:A", "", "1234567"),
        record("rcra:AA0000000001", "110000000002")])


class Matches(unittest.TestCase):
    def test_focus_and_denominators(self):
        rows = [sample("56299"), sample("562910 56292"), sample("56299 562"),
                sample("562212 562212 562111"), sample("1562212 5622121"), sample(""),
                sample("321000", reporter="1234567"), sample("562998", registry="110000000002")]
        rows[1][56] = "562212"
        selected, s = f.select(enumerate(rows, 2), inventory())
        self.assertEqual(set(selected), {"echo:3", "echo:5", "echo:8", "echo:9"})
        self.assertEqual(selected["echo:3"]["focus"], ["562212", "56292"])
        self.assertEqual((s["scanned"], s["sector"], s["sector_unselected"], s["selected_outside_sector"]),
                         (8, 6, 3, 1))
        self.assertEqual(s["sector_codes"]["562212"], 2)
        self.assertFalse(selected["echo:5"]["links"])

    def test_address_only_is_a_candidate_and_does_not_expand_to_all_industries(self):
        a = sample("562212", "110000000099", address="10 N Main St")
        b = sample("120000", "110000000099", address="10 N Main St")
        rows, _ = f.select([(51, a), (52, b)], inventory())
        self.assertEqual(list(rows), ["echo:51"])
        edge, = rows["echo:51"]["links"]
        self.assertEqual(edge["to"], "hh:1234567")
        self.assertTrue(edge["registry_conflict"])
        self.assertGreater(edge["meters"], 10000)
        self.assertEqual(edge["via"], ["address"])

    def test_one_row_multiple_keys_no_multiplication_or_transitivity(self):
        a = sample("562212", "110000000001", "1234567", "AA0000000001", "10 N Main St")
        b = sample("562212", "110000000001")
        c = sample("562212", rcra="AA0000000002")
        rows, _ = f.select(enumerate([a, b, c, deepcopy(c)], 2), inventory())
        self.assertEqual(len(rows), 4)
        self.assertEqual([e["via"] for e in rows["echo:2"]["links"]],
                         [["FRS", "GHG", "address"], ["GHG"], ["RCRA"]])
        self.assertEqual([e["via"] for e in rows["echo:3"]["links"]], [["FRS"]])
        self.assertEqual(rows["echo:4"]["links"], [])
        self.assertNotEqual(rows["echo:4"]["row"], rows["echo:5"]["row"])
        f.review_water(rows, {})
        self.assertEqual(f.describe(rows, {}, inventory())["coordinates"], 1)

    def test_identifiers_are_exact_tokens_and_the_cut_is_enforced(self):
        rows, _ = f.select([(2, sample("123", reporter="91234567"))], inventory())
        self.assertFalse(rows)
        with self.assertRaises(payload.Refusal) as exc:
            f.available("2026-12-01T05:47:55Z", "2026-12-01T05:47:54Z")
        self.assertEqual((exc.exception.code, exc.exception.status), (253, 5))
        bad = sample("562212")
        bad[70] = "A B"
        with self.assertRaises(payload.Refusal):
            f.select([(3, bad)], inventory())

    def test_encoding_and_calendar(self):
        self.assertEqual(f.text("A\xe2\x80\x93B"), "A–B")
        self.assertEqual(f.text("\xf1"), "ñ")
        self.assertEqual(f.iso("02/29/2024"), "2024-02-29")
        self.assertIsNone(f.iso(""))
        with self.assertRaises(ValueError):
            f.iso("02/29/2025")


class Histories(unittest.TestCase):
    def test_missing_and_zero_pair_are_different_and_a_key_does_not_override_a_registry_conflict(self):
        self.assertEqual(f.position("0", "0"), dict(point=None, location="zero pair"))
        self.assertEqual(f.position("", ""), dict(point=None, location="missing"))
        self.assertEqual(f.position("0", "46"), dict(point=[0, 46], location="reported"))
        self.assertEqual(f.position("-70", "145"), dict(point=None, location="invalid"))
        row = dict(frs="110000000001", state="NY", ids={"NPDES": ["p", "q", "r"]})
        data = {k: dict(interests=[dict(uin=uin, state=st)], inspections=[]) for k, uin, st in (
            ("p", "110000000002", "NY"), ("q", "110000000001", "OH"), ("r", "", "NY"))}
        f.review_water({"example": row}, data)
        self.assertEqual(row["water_review"], dict(p=["ICIS registry conflict"], q=["ICIS jurisdiction mismatch"],
                                                  r=["Incomplete ICIS registry"]))

    def setUp(self):
        versions = []
        for i in (2, 1, 0):
            row = [""]*28
            row[:3] = ["A"+str(i), "X01", str(i)]
            row[16] = f"04/30/201{i}"
            versions.append((10+i, row))
        self.data = {
            epa.INTEREST: [],
            epa.PERMIT: versions,
            epa.FEATURE: [(2, ["X01", "01", "0001", "41", "-89"]), (3, ["X01", "02", "0002", "", ""]),
                          (4, ["X010", "03", "1111", "42", "-89"])],
            epa.INSPECTION: [(5, ["", "X01", "abcd", "", "OBS", "routine", "", "", "10/11/2012"])],
            epa.COMPONENT: [(2, ["X01", "99", "Code"])]}

    def test_dates_not_a_join_and_empty_keys_not_duplicated(self):
        keys = ["X01", "X01", "no-match"]
        data = f.water(keys, self.data.__getitem__)
        self.assertEqual(len(data), 2)
        item = data["X01"]
        self.assertEqual([v["version"] for v in item["versions"]], ["0", "1", "2"])
        self.assertEqual([v["point"] for v in item["features"]], [[-89., 41.], None])
        self.assertEqual(item["inspections"][0]["end"], "2012-10-11")
        self.assertIsNone(item["inspections"][0]["begin"])
        self.assertEqual(item["interests"], [])
        self.assertFalse(any(data["no-match"].values()))

    def test_ambiguous_version_and_repeated_feature_are_not_silently_resolved(self):
        for name in (epa.PERMIT, epa.FEATURE):
            tables = deepcopy(self.data)
            tables[name].append((88, tables[name][0][1]))
            with self.assertRaises(payload.Refusal):
                f.water(["X01"], tables.__getitem__)


if __name__ == "__main__":
    unittest.main()
