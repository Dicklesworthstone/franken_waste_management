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

    def test_registry_permit_chain_is_distinct_from_spatial_or_missing_support(self):
        programs = sc.tx.read_csv(sc.tx.FRS)
        def check(key, other):
            pair = dict(hh=dict(frs_id=self.sites[key]["frs_id"]), echo=dict(frs_id=other))
            sc.texas_support(pair, programs, self.permits)
            return pair["hh"]["tx_permit_links"], pair["echo"]["tx_permit_links"]
        old, new = check("1006899", self.sites["1005894"]["frs_id"])
        self.assertEqual(old, {"1149B": dict(as187_row=153, frs_rows=[445]),
                               "261B": dict(as187_row=156, frs_rows=[446])})
        self.assertEqual(new, {})
        self.assertEqual(check("1005894", "110072141646"), ({}, None))
        # No substring or empty-ID matches, even with a multi-RN permit.
        pair = dict(hh=dict(frs_id="old"), echo=dict(frs_id=None))
        rows = [dict(frs_id="old", pgm_sys_acrnm="TX-TCEQ ACR", pgm_sys_id=rn) for rn in ("RN1", "", "rn2")]
        sc.texas_support(pair, rows, [dict(rn="RN10||RN2|RN2", permit="P")])
        self.assertEqual(pair["hh"]["tx_permit_links"], {"P": dict(as187_row=2, frs_rows=[4])})
        self.assertIsNone(pair["echo"]["tx_permit_links"])

    def test_california_id_switch_keeps_unknowns_and_hides_state_identifiers(self):
        pair = dict(hh=dict(frs_id="old"), echo=dict(frs_id="new"))
        activities = [dict(row=i, frs_id=rid, act_status=status) for i, (rid, status) in enumerate(
            [("old", "Inactive"), ("new", "Closing"), ("private", "Active"), ("", "Active"), ("old", "Closed")], 2)]
        sc.california_support(pair, activities)
        self.assertEqual(pair["hh"]["swis_activity_rows"], dict(same=[2], different=[3, 4], unknown=[5]))
        self.assertEqual(pair["echo"]["swis_activity_rows"], dict(same=[3], different=[2, 4], unknown=[5]))
        self.assertNotIn("private", json.dumps(pair))
        pair["hh"]["frs_id"] = None
        sc.california_support(pair, activities)
        self.assertEqual(pair["hh"]["swis_activity_rows"]["unknown"], [2, 3, 4, 5])

    def test_multiple_echo_joins_reuse_state_evidence_without_changing_the_original_card(self):
        def link(ident, old):
            return dict(hh=dict(frs_id=old), echo=dict(frs_id=ident))

        cards = {"tx": dict(state="TX", registry=link("a", "a"), grade="B", capacity_t="12"),
                 "ca": dict(state="CA", registry=link("c", "c"), excluded_for=["age"])}
        result = dict(sites=cards, known_from=sc.frs.CAPTURED)
        stamps = ["2026-12-10T01:00:00Z", "2026-12-20T01:00:00Z", "2026-12-30T01:00:00Z"]
        later = dict(tx=link("b", "a"), ca=link("d", "c"), unselected=link("d", "d"))
        returned = dict(tx=link("a", "a"), ca=link("d", "c"))
        releases = [(dict(known_from=stamp), rows)
                    for stamp, rows in zip(stamps, (later, later, returned), strict=True)]
        sc.attach_registry_history(result, releases, stamps[-1])
        for registry in sc.registries(result, "tx"):
            sc.texas_support(registry, [dict(frs_id="a", pgm_sys_acrnm="TX-TCEQ ACR", pgm_sys_id="RN1")],
                             [dict(rn="RN1", permit="P")])
        for registry in sc.registries(result, "ca"):
            sc.california_support(registry, [dict(row=2, frs_id="c", act_status="Active"),
                                             dict(row=4, frs_id="d", act_status="Closing")])
        sc.review_registries(result)
        self.assertEqual(result["known_from"], stamps[-1])
        self.assertEqual(result["registry_review"], {})
        first, again, last = result["registry_history"]
        self.assertEqual(set(first["sites"]), {"ca", "tx"})
        self.assertNotIn("unselected", json.dumps(result))
        self.assertNotIn("tx_permit_links", later["tx"]["echo"])
        self.assertEqual(first["previous_known_from"], sc.frs.CAPTURED)
        self.assertEqual(first["newly_flagged"], ["ca", "tx"])
        self.assertEqual(first["registry_review"]["tx"], dict(reason="check_echo_permits", permits=["P"]))
        self.assertEqual(first["registry_review"]["ca"],
                         dict(reason="different_swis_support", hh_only=[2], echo_only=[4]))
        self.assertIsNot(first["sites"]["ca"]["registry"]["hh"], again["sites"]["ca"]["registry"]["hh"])
        self.assertEqual(again["sites"], first["sites"])
        self.assertEqual(again["newly_flagged"], [])
        self.assertEqual(again["changed_ids"], [])
        self.assertEqual(last["no_longer_flagged"], ["tx"])
        self.assertEqual(last["changed_ids"], ["tx"])
        self.assertEqual(last["previous_known_from"], stamps[1])
        self.assertEqual(cards["tx"]["registry"]["echo"]["frs_id"], "a")
        self.assertEqual((cards["tx"]["grade"], cards["tx"]["capacity_t"]), ("B", "12"))
        self.assertEqual(cards["ca"]["excluded_for"], ["age"])

    def test_unavailable_release_does_not_leave_a_partial_history(self):
        row = dict(hh=dict(frs_id="a"), echo=dict(frs_id="a"))
        first = (dict(known_from="2026-12-03T00:00:00Z"), {"tx": row})
        second = (dict(known_from="2026-12-04T00:00:00Z"), {"tx": row})
        for later, cut, code in ((first, second[0]["known_from"], 208), (second, first[0]["known_from"], 253)):
            report = dict(sites={"tx": dict(state="TX", registry=row)}, known_from=sc.frs.CAPTURED)
            with self.assertRaises(sc.Refusal) as caught:
                sc.attach_registry_history(report, [first, later], cut)
            self.assertEqual(caught.exception.code, code)
            self.assertTrue(caught.exception.remedy)
            self.assertNotIn("registry_history", report)
            self.assertEqual(report["known_from"], sc.frs.CAPTURED)

    def test_registry_cut_before_archive_never_reads_future_member(self):
        key = "1000090"
        site = dict(self.sites[key], pages=[dict(captured_at="2026-12-01T05:43:00Z")], parent_source={})
        with self.assertRaises(sc.Refusal) as exc:
            sc.investigate({key: site}, [key], None, "2026-12-01T05:48:38Z", None, Path(__file__))
        self.assertEqual((exc.exception.code, exc.exception.status), (253, 5))
        self.assertIn(sc.frs.CAPTURED, exc.exception.remedy)
        with self.assertRaises(sc.Refusal) as exc:
            sc.investigate({key: site}, [key], None, sc.frs.CAPTURED, None, Path(__file__))
        self.assertEqual((exc.exception.code, exc.exception.status), (530, 8))

    def test_review_preserves_uncertainty_and_compares_sets_not_counts(self):
        def tx(old, new):
            return dict(state="TX", registry=dict(hh=dict(tx_permit_links=old), echo=dict(tx_permit_links=new)))
        def ca(old, new):
            return dict(state="CA", registry=dict(hh=dict(swis_activity_rows=dict(same=old)),
                                                  echo=dict(swis_activity_rows=dict(same=new))))
        a, b = {"A": 1}, {"B": 1}
        cards = dict(missing=tx(a, None), reverse=tx(None, b), changed=tx(a, b), none=tx({}, None),
                     same=tx(a, {"A": 2}), unmapped=dict(state="CA", registry=dict(hh={}, echo={})),
                     switch=ca([1, 2], [2, 3]), equal=ca([1, 2], [2, 1]))
        self.assertEqual(sc.registry_review(cards), {
            "missing": dict(reason="check_echo_permits", permits=["A"]),
            "reverse": dict(reason="check_hh_permits", permits=["B"]),
            "changed": dict(reason="different_permits", hh_only=["A"], echo_only=["B"]),
            "switch": dict(reason="different_swis_support", hh_only=[1], echo_only=[3])})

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
    def test_whole_ton_ranges_against_all_thresholds_in_small_fractional_bands(self):
        # Every endpoint and every relative ordering, including equalities.
        quantities = [Fraction(n, 3) for n in range(13)]
        for federal, low, high in product(quantities, repeat=3):
            if low > high:
                continue
            bands = sc.compare(federal, (low, high), None, ranges=True)["threshold_ranges"]
            for threshold in range(1, 6):
                matches = [key for key, span in bands.items() if span and span[0] <= threshold <= span[1]]
                if low < threshold <= high:
                    expected = ["density_sensitive_st"]
                elif high < threshold <= federal:
                    expected = ["federal_only_st"]
                elif federal < threshold <= low:
                    expected = ["state_only_st"]
                else:
                    expected = []
                self.assertEqual(matches, expected, (federal, low, high, threshold))

    def test_ranges_use_exact_values_and_never_screen_a_negative_remainder(self):
        epsilon = Fraction(1, 10**18)
        result = sc.compare(10-epsilon, (8+epsilon, 9-epsilon), 9, ranges=True)
        self.assertEqual(result["state_st"], [8, 9])
        self.assertEqual(result["threshold_ranges"],
                         dict(federal_only_st=[9, 9], state_only_st=None, density_sensitive_st=None))
        self.assertEqual(result["threshold"], dict(federal="at_least", state="below"))
        self.assertEqual(result["review"], "source_disagreement")
        negative = sc.compare(-epsilon, (1, 2), 1, ranges=True)
        self.assertEqual(negative["review"], "negative_remaining")
        self.assertNotIn("threshold_ranges", negative)
        self.assertNotIn("threshold", negative)
        for band in ((2, 1), (-1, 1)):
            with self.assertRaises(ValueError):
                sc.compare(10, band, 1, ranges=True)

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
        observation = ["--echo-observation", here.parent, "a" * 64]
        time = ["--as-of", sc.frs.CAPTURED]
        for args in ([*by_id, *time], [*by_id, "--check-frs"],
                     ["national", "--state", "TX", "--check-frs", *time]):
            self.assertEqual(cli(*args, *observation).returncode, 2)
        absent = cli(*by_id, "--check-frs", *time, *observation)
        self.assertEqual(absent.returncode, 5)
        self.assertNotIn(str(here.parent), absent.stdout + absent.stderr)
        self.assertEqual(self.envelope(absent.stdout)["refusals"][0]["code"], "FWASTE-REF-253")
        for args in (["site"], ["site", "--name", " "], ["site", "--facility-id", "1e00006"],
                     [*by_id, "--name", "x"], [*by_id, "--facility-id", "1000046"], ["texas", "--point"],
                     ["texas-source", "--threshold-st", "5"], [*by_id, "--as-of", "2026-12-01"],
                     [*by_id, "--state", "TX", "--swis-warc", here], ["texas-source", "--check-frs"],
                     ["california-source", "--echo-warc", here], [*by_id, "--echo-warc", here, "--check-frs"]):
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
