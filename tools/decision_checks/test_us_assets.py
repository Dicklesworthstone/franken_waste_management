"""Synthetic cases for the US inventory. No local capture needed."""
import argparse
import hashlib
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import us_assets as assets
from us_assets import src, payload, canonical


def row(key, **kw):
    return src.record(key, "Synthetic", kw.pop("state", "TX"), ["msw_landfill", "transfer"], "test", 1,
                      city="First", **kw)


class Assets(unittest.TestCase):
    def test_links_are_direct_symmetric_and_order_independent(self):
        def example():
            return [row("hh:1", address="100 North Test ROAD", reporter="1000001"),
                    row("lmop:2", address="100 N Test Rd.", reporter="1000001", frs="123456789012"),
                    row("ddrt:3", frs="123456789012", point=[-96, 32]),
                    row("efom:4", point=[-96, 32])]
        rows, rev = example(), example()[::-1]
        self.assertEqual(assets.connect(rows), 2)
        self.assertEqual(assets.connect(rev), 2)
        self.assertEqual(rows, rev[::-1])
        self.assertEqual(rows[0]["links"], [dict(to="lmop:2", via=["address", "ghgrp"], meters=None)])
        self.assertEqual([v["to"] for v in rows[1]["links"]], ["ddrt:3", "hh:1"])
        self.assertFalse(rows[3]["links"])
        self.assertEqual(assets.coverage(rows)["landfill_records"], 4)
        with self.assertRaises(payload.Refusal):
            assets.connect(rows + rows)

    def test_two_candidates_and_distance_are_visible(self):
        rows = [row("hh:1", reporter="1000031", point=[-96, 32]),
                row("lmop:2", reporter="1000031", point=[-96, 32]),
                row("lmop:3", reporter="1000031", point=[-100, 30])]
        self.assertEqual(assets.connect(rows), 2)
        self.assertEqual(rows[0]["links"][0]["meters"], 0)
        self.assertIn("Multiple candidates in one source", rows[0]["issues"])
        self.assertIn("Candidate over 10 km away", rows[0]["issues"])
        self.assertFalse(assets.street(row("a", address="P.O. Box 22")))
        self.assertFalse(assets.street(row("a", address="123 First Street", state="??")))
        self.assertFalse(row("a", frs="123")["frs"])

    def test_annual_method_totals_are_not_additive(self):
        def values(*amounts):
            return src.same_year([("p", n, s) for n, s in enumerate(amounts, 1)])
        self.assertEqual(values("12.34", "12.3400"), ("12.34", "reported"))
        self.assertEqual(values("0"), ("0", "reported"))
        self.assertEqual(values(), (None, "no_row"))
        self.assertEqual(values(None), (None, "blank"))
        self.assertEqual(values(None, "0"), (None, "conflict"))
        self.assertEqual(values("10", "10.000001"), (None, "conflict"))
        with self.assertRaises(ValueError):
            values("-3")

    def test_status_unknown_and_blank_are_separate_from_closed_and_zero(self):
        a = dict(source="hh", point=None, open=None, gas="N", annual_status="blank", annual_t=None)
        b = dict(source="tt", point=[-90, 31], open="N", gas="Y")
        stats = assets.reporting([a, b])
        self.assertEqual((stats["unknown_open"], stats["closed"], stats["open"]), (1, 1, 0))
        self.assertIsNone(stats["hh_reported_t"])
        measured = [dict(a, annual_status="reported", annual_t=t) for t in ["0", ".1", ".2"]]
        self.assertEqual(assets.reporting(measured)["hh_reported_t"], "0.3")
        self.assertEqual(assets.reporting(measured[:1])["hh_reported_t"], "0")

    def test_county_holes_unknowns_and_double_coverage(self):
        def square(lo, hi):
            return [(lo,lo), (lo,hi), (hi,hi), (hi,lo), (lo,lo)]
        shape = {"TX": [square(0, 5)]}
        counties = {"48001": dict(state="TX", rings=[square(0, 5), square(1, 2)]),
                    "48003": dict(state="TX", rings=[square(3, 4)])}
        rows = [row(str(i), point=[x, x]) for i, x in enumerate([.5, 1.5, 3.5, 8])]
        rows.extend([row("missing"), row("wrong", state="AK", point=[.5, .5])])
        result = assets.check_points(rows, shape, counties)
        self.assertEqual([r["map_county"] for r in rows], ["48001", None, None, None, None, None])
        self.assertEqual(result["mapped_records"], 1)
        self.assertEqual(result["without_records"], ["48003"])
        self.assertIn("Outside generalized state outline", rows[3]["issues"])
        assets.check_points([row("historic", point=[.6, .6])], shape, counties, count=False)
        self.assertEqual(counties["48001"]["records"], 1)

    def test_unmapped_county_leads_are_neither_points_nor_guesses(self):
        areas = {"01001": dict(state="AL", name="North County"), "01003": dict(state="AL", name="New City"),
                 "01005": dict(state="AL", name="New County")}
        rows = [dict(row("lmop:1", state="AL", county="NORTH"), map_county=None),
                dict(row("lmop:2", state="AL", county="New"), map_county=None),
                dict(row("x", state="AL"), kinds=["transfer"], map_county="01003")]
        result = assets.county_gaps(rows, areas, "AL", "landfill")
        self.assertEqual(result["without_matching_points"], 3)
        self.assertEqual(result["gaps_with_name_leads"], 1)
        self.assertEqual(result["gaps"][0]["geoid"], "01003")
        self.assertEqual(result["gaps"][1]["reported_county_leads"][0]["id"], "lmop:1")
        self.assertEqual(result["matching_records_without_county"], {"AL": 2})
        self.assertEqual(assets.county_gaps(rows, areas, "AS", None)["no_outline"], ["AS"])

    def test_radius_missing_points_and_exact_program_ids(self):
        rows = [row("hh:1000090", reporter="1000090", point=[-97, 31]),
                row("ddrt:2", frs="110010000900"), row("ddrt:3", state="FM", point=[-97, 31])]
        for r in rows:
            r["map_county"] = None
        args = argparse.Namespace(state=None, county=None, kind=None, source=None, query="1000090",
                                  near=None, flagged=False, offset=0, limit=50)
        self.assertEqual(assets.search(rows, args)["matches"], 1)
        args.near, args.query = assets.near("31,-97,1"), ""
        result = assets.search(rows, args)
        self.assertEqual((result["in_scope"], result["skipped_missing_points"], result["matches"]), (2, 1, 1))
        self.assertEqual(result["hits"][0]["meters"], 0)
        self.assertLess(assets.meters([179.999, 45], [-179.999, 45]), 160)
        for coords in ["0,nan,1", "1,2,-5", "91,0,2", "1,2", "1,181,1"]:
            with self.assertRaises(argparse.ArgumentTypeError):
                assets.near(coords)

    def test_pin_claim_cutoff_and_script_escaping(self):
        cut = "2026-12-20T12:00:00Z"
        base = dict(format=assets.FORMAT, bootstrap_report=payload.REPORT, known_from=cut,
                    counties={}, records=[dict(name="</script><img onerror='alert(1)'>", state="??")], **assets.CLAIMS)
        with tempfile.TemporaryDirectory() as parent:
            path = Path(parent) / "data.json"
            raw = canonical(base)
            assets.private(path, raw)
            pin = hashlib.sha256(raw).hexdigest()
            self.assertEqual(assets.load(path, pin, cut), base)
            for digest, stamp, code in [(pin, "2026-12-20T11:59:59Z", 253), ("0"*64, cut, 530)]:
                with self.assertRaises(payload.Refusal) as refused:
                    assets.load(path, digest, stamp)
                self.assertEqual(refused.exception.code, code)
            target = Path(parent) / "map.html"
            args = argparse.Namespace(command="atlas", index=path, pin=pin, as_of=cut, out=target)
            assets.run(args)
            self.assertIn(b"\\u003c/script>\\u003cimg", target.read_bytes())
            self.assertFalse(target.stat().st_mode & 0o077)
            with self.assertRaises(FileExistsError):
                assets.run(args)
            for i, claim in enumerate([True, 0, None]):
                invalid = Path(parent) / str(i)
                raw = canonical(dict(base, decision_grade=claim))
                assets.private(invalid, raw)
                with self.assertRaises(payload.Refusal):
                    assets.load(invalid, hashlib.sha256(raw).hexdigest(), cut)
