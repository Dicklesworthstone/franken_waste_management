"""Exercise the acquisition contract without fetching or copying any EPD records."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import georgia_epd as ga


def index():
    rows = []
    for key, url in ga.LINKS.items():
        label = "Regulated Solid Waste Facilities searchable"
        if key != "ga-facilities":
            _, kind, year = key.split("-")
            label = year + (" Landfill Remaining Capacity" if kind == "cap" else " Tonnage Totals by Quarter")
        rows.append(f'<a href="{url}" data-text="{label}">file</a>')
    return "\n".join(rows).encode()


class GeorgiaCapture(unittest.TestCase):
    def test_reviewed_listing_and_years(self):
        self.assertEqual(set(ga.FILES), {f"ga-cap-{n}" for n in range(2013, 2026)}
                         | {f"ga-tons-{n}" for n in range(2003, 2026)})
        self.assertEqual((len(ga.URLS), len(ga.NAMES)), (39, 78))
        self.assertEqual(len(set(ga.URLS.values())), 39)
        self.assertEqual(len(set(v[1] for v in ga.FILES.values())), 36)
        ga.listing(index())

    def test_repeated_missing_changed_or_unreviewed_link(self):
        raw = index()
        for invalid in (raw + raw, raw.split(b"\n", 1)[1], raw.replace(b'/download', b'/copy', 1),
                        raw + raw.replace(b'2025 ', b'2026 ').split(b"\n")[1],
                        raw.replace(b'<a href=', b'<a href="/duplicate" href=', 1)):
            with self.assertRaises(ga.payload.Refusal) as why:
                ga.listing(invalid)
            self.assertEqual((why.exception.code, why.exception.status), (254, 4))
            self.assertTrue(why.exception.remedy)

    def test_receipt_is_local_and_contents_and_cut_are_bound(self):
        first = ga.receipt({"file": "a"*64}, "2026-01-02T01:00:00Z")
        self.assertIn(b'"tier":"T3"', first)
        self.assertIn(b'"export_authorized":false', first)
        self.assertNotEqual(first, ga.receipt({"file": "a"*64}, "2026-01-02T01:00:01Z"))
        self.assertNotEqual(first, ga.receipt({"file": "b"*64}, "2026-01-02T01:00:00Z"))

    def test_no_receipt_from_incomplete_directory(self):
        with self.assertRaises(ga.payload.Refusal):
            ga.seal(Path(__file__))


if __name__ == "__main__":
    unittest.main()
