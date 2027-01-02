"""Price boundaries and provenance checks against the actual reviewed M0 inputs."""
import copy
from fractions import Fraction
import json
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
from offers import ROOT, PROFILE, canonical, check_fixtures, check_trace, e124, known_answers, offers
from tour import PACK, change_density, installation_parent


class Installation(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.register = (ROOT / "registries/ka.toml").read_text()
        cls.lock = (ROOT / "registries/ka.lock").read_text()
        cls.cards = offers()

    def test_worker_tempdir_under_checkout_cannot_supply_a_preinstalled_pack(self):
        with tempfile.TemporaryDirectory(dir=installation_parent(tempfile.gettempdir())) as directory:
            base = Path(directory).resolve()
            for name in ("packs", "sidecar"):
                with self.subTest(part=name):
                    workspace = base / name
                    child = workspace / "target" / "tmp"
                    child.mkdir(parents=True)
                    self.assertEqual(installation_parent(child), child)
                    (workspace / "wastedb" / name).mkdir(parents=True)
                    self.assertFalse(installation_parent(child).is_relative_to(workspace))
        self.assertFalse(installation_parent(ROOT).is_relative_to(ROOT))

    def test_swap_and_restore_only_the_exact_installed_table(self):
        original = (ROOT / PACK).read_bytes()
        changed = original.replace(b"\t593.3\tkg/m3\t", b"\t593.4\tkg/m3\t")
        with tempfile.TemporaryDirectory() as directory:
            table = Path(directory) / PACK.name
            table.write_bytes(original)
            change_density(table, restore=False)
            self.assertEqual(table.read_bytes(), changed)
            change_density(table, restore=True)
            self.assertEqual(table.read_bytes(), original)
            link = table.with_suffix(".link")
            link.symlink_to(table)
            with self.assertRaises(ValueError):
                change_density(link, restore=False)
            self.assertEqual(table.read_bytes(), original)
            for restore, wrong in ((True, original), (False, changed), (False, original + b"\n"),
                                   (True, changed + b"\n"), (False, original * 2), (True, changed * 2)):
                table.write_bytes(wrong)
                with self.subTest(restore=restore, size=len(wrong)), self.assertRaises(ValueError):
                    change_density(table, restore=restore)
                self.assertEqual(table.read_bytes(), wrong)

    def test_different_revision_or_changed_units_do_not_match_the_reviewed_prices(self):
        target = self.register.index('id = "KA-WST-61"')
        first, rest = self.register[:target], self.register[target:]
        for original, changed in [('revision = 2', 'revision = 3'), ('units = "st/yr', 'units = "t/yr'),
                                  ('offer_pv = "16400790"', 'offer_pv = "16400791"')]:
            edited = first + rest.replace(original, changed, 1)
            self.assertNotEqual(edited, self.register)
            with self.subTest(original=original), self.assertRaises(ValueError):
                known_answers(edited, self.lock)

    def test_quote_and_ticket_only_share_the_offer_and_point_assumptions(self):
        ticket = json.loads((ROOT / check_trace.PATH).read_bytes())
        ka = known_answers(self.register, self.lock)
        check_fixtures(PROFILE.read_bytes(), ticket, ka)
        for key, field, wrong in [
                ("offer", "st", "500001"), ("offer", "years", "6"), ("offer", "price_usd_per_st", "44.99"),
                ("auf", "point_st_per_cy", "0.41"), ("airspace_cy", "lo", "1190476.20"),
                ("airspace_cy", "hi", "1315789.47"), ("e124_point", "revenue_usd_per_cy", "16.00"),
                ("lambda", "certified", True), ("lambda", "hi_usd_per_cy", "31")]:
            modified = copy.deepcopy(ticket)
            modified[key][field] = wrong
            with self.subTest(key=key, field=field), self.assertRaises(ValueError):
                check_fixtures(PROFILE.read_bytes(), modified, ka)

    def test_cent_neighbors_and_a_displayed_endpoint_are_distinct_from_a_tie(self):
        for year, cents in ((8, 6177), (20, 3021)):
            # Derive the adjacent prices from the two cash flows in present dollars.
            rate = Fraction(107, 100)
            annuity = sum(rate ** -k for k in range(1, 6))
            for price in (cents, cents + 1):
                exact = (price - 500) * 1000 * annuity - 40000000 / rate ** year
                terms = e124.valuation(self.cards[f"normal-{price}"])
                self.assertEqual(exact, terms[4][year])
                self.assertEqual(exact < 0, price == cents)
                self.assertEqual(exact > 0, price > cents)
                if year == 8:
                    self.assertEqual(e124.rounded_life(terms[1], Fraction(2, 5), 20, terms[-1]), "8.00")
        for name, net in (("flat-8499", -5000), ("flat-8500", 0), ("flat-8501", 5000), ("common-8500", 0)):
            terms = e124.valuation(self.cards[name])
            self.assertEqual(set(terms[4].values()), {net})
            self.assertEqual(terms[0]["first_strictly_positive_price_cents_per_st"], 8501)
            self.assertEqual(terms[0]["first_nonnegative_price_cents_per_st"], 8500)
        density = e124.valuation(self.cards["density-7000"])
        self.assertIn("density", e124.quote_actions(density)[0]["why"])
        self.assertNotIn("life", e124.quote_actions(density)[0]["why"])

    def test_missing_determination_is_the_only_change_before_review(self):
        unapproved = json.loads(self.cards["unapproved"])
        profile = json.loads(self.cards["approved"])
        unapproved["determination"] = profile["determination"]
        self.assertEqual(canonical(profile), canonical(unapproved))
        self.assertEqual(self.cards["example"], self.cards["approved"])


if __name__ == "__main__":
    unittest.main()
