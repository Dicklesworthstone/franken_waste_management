"""Exercise the site projection with retained release rows and small exhaustive counterexamples."""
from fractions import Fraction
from itertools import combinations, product
import json
from pathlib import Path
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check
import site_card as sc


class Search(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        rows = sc.ca.saved(sc.ca.DISPOSAL.with_name("ghgrp_sites_TX_CA.csv"),
                           "6900c3cdb2bebdfbdb8600ee6195c37b695d5f7de6fa9e71ca16f1584adc4ee7")
        cls.sites = {row["facility_id"]: row for row in rows}
        cls.permits = sc.tx.read_csv(sc.tx.STATE)
        cls.links, _ = sc.tx.join(cls.sites, sc.tx.read_csv(sc.tx.FRS), cls.permits)
        cls.amounts = {p["permit"]: int(Fraction(p["rem_tons_st"])) for p in cls.permits}

    def test_public_search_and_all_or_nothing_batches(self):
        self.assertEqual(sc.select(self.sites, None, " bAdLanDs ", None), ["1000046"])
        self.assertEqual(sc.select(self.sites, None, "mcCarty Road", "TX"), ["1006899"])
        self.assertEqual(sc.select(self.sites, ["1000090", "1000046"], None, None), ["1000046", "1000090"])
        for state, count in (("TX", 98), ("CA", 93)):
            self.assertEqual(len(sc.select(self.sites, None, None, state)), count)
        for args in ((["1000046", "9999999"], None, None), (None, "Badlands", "TX"),
                     (["1000046", "1000090"], None, "CA")):
            with self.assertRaises(sc.Refusal) as error:
                sc.select(self.sites, *args)
            self.assertEqual((error.exception.code, error.exception.status), (253, 5))

    def test_shared_permit_is_never_assigned_twice_even_for_single_site_search(self):
        a, b = "1005894", "1006899"
        cases = sc.permit_cases(b, self.links, self.amounts, 20_000_000)
        self.assertEqual(cases, sc.permit_cases(a, self.links, self.amounts, 20_000_000))
        self.assertEqual(cases["attributed_bounds_st"], {a: [0, 28_312_503], b: [13_075_692, 41_388_195]})
        self.assertEqual([r["at_least"] for r in cases["assignments"]], [[], [a], [b]])
        self.assertEqual([sum(r["attributed_st"].values()) for r in cases["assignments"]],
                         [13_075_692, 41_388_195, 41_388_195])
        self.assertEqual(self.links["1007276"]["counted"], ["956C"])
        self.assertIsNone(sc.permit_cases("1007276", self.links, self.amounts, None))
        # A changed permit matters to only its own component and only some assignments.
        changed = dict(self.amounts, **{"1149B": 1})
        self.assertEqual(sc.permit_cases("1007357", self.links, changed, None),
                         sc.permit_cases("1007357", self.links, self.amounts, None))
        altered = sc.permit_cases(b, self.links, changed, 20_000_000)
        self.assertEqual(altered["assignments"][0], cases["assignments"][0])
        self.assertEqual([r["at_least"] for r in altered["assignments"]], [[], [], []])

    def test_graph_enumeration_against_edge_subsets(self):
        # Alternative oracle: enumerate binary subsets of incidence edges. Vary both
        # the amounts and which facility bridges the two shared permits.
        for mid, x, y in product("abc", (0, 1, 5), (2, 5, 8)):
            left, right = sorted(set("abc") - {mid})
            links = {left: dict(counted=["x", "z"]), mid: dict(counted=["x", "y"]),
                     right: dict(counted=["y"]), "d": dict(counted=["other"])}
            amounts = dict(x=x, y=y, z=3, other=100)
            edges = [(k, p) for k in "abc" for p in links[k]["counted"]]
            oracle = []
            for n in range(len(edges)+1):
                for subset in combinations(edges, n):
                    if (left, "z") not in subset or len({p for _, p in subset}) != n:
                        continue
                    oracle.append(tuple(sum(amounts[p] for site, p in subset if site == k) for k in "abc"))
            group = sc.permit_cases(left, dict(reversed(links.items())), amounts, 5)
            self.assertEqual(len(oracle), 9)
            self.assertCountEqual([tuple(a["attributed_st"].values()) for a in group["assignments"]], oracle)
            self.assertEqual(group["attributed_bounds_st"],
                             {k: [min(col), max(col)] for k, col in zip("abc", zip(*oracle), strict=True)})
        large = {k: dict(counted=list("abcdefgh")) for k in "ab"}
        with self.assertRaisesRegex(ValueError, "too many"):
            sc.permit_cases("a", large, dict.fromkeys("abcdefgh", 1), 2)


class Boundary(unittest.TestCase):
    def envelope(self, text):
        try:
            return json.loads(text)
        except json.JSONDecodeError as exc:
            self.fail(f"invalid site envelope at column {exc.colno}")

    def test_ask_before_rounding_and_do_not_turn_negatives_into_zero(self):
        epsilon = Fraction(1, 10**12)
        for mass, answer in [(5-epsilon, "below"), (5, "at_least"), (5+epsilon, "at_least")]:
            result = sc.compare(mass, (5, 8), 5)
            self.assertEqual(result["threshold"], dict(federal=answer, state="at_least"))
            self.assertEqual(result.get("review"), "source_disagreement" if mass < 5 else None)
        self.assertEqual(sc.compare(4, (4, 5), 5)["review"], "density_sensitive")
        self.assertEqual(sc.compare(5, (4, 5-epsilon), 5)["review"], "source_disagreement")
        self.assertNotIn("threshold", sc.compare(4, (2, 8), None))
        invalid = sc.compare(-epsilon, (2, 8), 7)
        self.assertEqual(invalid["federal_st"], [-1, 0])
        self.assertEqual(invalid["review"], "negative_remaining")
        self.assertNotIn("threshold", invalid)

    def test_operator_start_cannot_certify_a_previous_measurement(self):
        dates = ["2005-06-30", "2022-09-02", "2022-09-03"]
        role = dict(candidates=[dict(row=1, started_on="2022-09-02"), dict(row=2, started_on=None)])
        earlier, unknown = sc.role_timing(role, dates)["candidates"]
        self.assertEqual(list(earlier["timing"].values()), ["later_start", "started_by", "started_by"])
        self.assertEqual(set(unknown["timing"].values()), {"unknown"})
        role["candidates"][0]["started_on"] = "2022-09-03"
        later = sc.role_timing(role, dates)["candidates"][0]
        self.assertEqual([d for d in dates if earlier["timing"][d] != later["timing"][d]], [dates[1]])

    def test_restricted_member_projection(self):
        row = dict(row=27, act_status="Active", cap_uom="Cubic Yards", rem_cap=1,
                   site_name="restricted", swis="restricted", rem_cap_date="6/30/2005 12:00:00 AM")
        self.assertEqual(sc.activity_member(row, {27}), dict(row=27, measured_on="2005-06-30"))
        for change, reason in [(dict(act_status="Closed"), "status"), (dict(rem_cap=None), "missing_remainder"),
                               (dict(cap_uom="Cubic Yards per year"), "unit")]:
            self.assertEqual(sc.activity_member(dict(row, **change), set()), dict(row=27, excluded_for=reason))
        with self.assertRaisesRegex(ValueError, "unaccounted"):
            sc.activity_member(row, set())

    def test_point_refusal_keeps_the_members(self):
        result = dict(sites={"a": sc.compare(6, (2, 4), 5)})
        event = self.envelope(check.payload("site", result, point=True))
        self.assertEqual(event["refusals"][0]["code"], "FWASTE-REF-230")
        self.assertEqual(event["result"], self.envelope(check.payload("site", result))["result"])
        self.assertTrue(event["next_actions"][0]["why"])

    def test_cli_selection_and_safe_errors_without_a_capture(self):
        here = Path(__file__)
        def cli(*args):
            return subprocess.run([sys.executable, "-I", "-B", here.with_name("check.py"), *args],
                                  capture_output=True, text=True, check=False, timeout=10)

        by_id = ["site", "--facility-id", "1000046"]
        for args in (["site"], ["site", "--name", " "], ["site", "--facility-id", "1e00006"],
                     [*by_id, "--name", "x"], [*by_id, "--facility-id", "1000046"], ["texas", "--point"],
                     ["texas-source", "--threshold-st", "5"], [*by_id, "--as-of", "2026-12-01"],
                     [*by_id, "--state", "TX", "--swis-warc", here]):
            self.assertEqual(cli(*args).returncode, 2, args)
        for value in ("+1", "0", "1.5", "1e4", "1"*13, "１２"):
            self.assertEqual(cli(*by_id, "--threshold-st", value).returncode, 2, value)
        for path, exit_code, code in [(here, 8, 530), (here.with_name("private.warc"), 5, 253),
                                      (here.parent, 8, 531)]:
            run = cli(*by_id, "--warc", path, "--point")
            self.assertEqual(run.returncode, exit_code, run.stderr)
            self.assertNotIn(path.name, run.stdout + run.stderr)
            event = self.envelope(run.stdout)
            self.assertNotIn("result", event)
            self.assertEqual(event["refusals"][0]["code"], "FWASTE-REF-" + str(code))
            self.assertTrue(event["next_actions"][0]["why"])


if __name__ == "__main__":
    unittest.main()
