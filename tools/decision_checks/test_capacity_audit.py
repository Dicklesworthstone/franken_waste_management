"""Small synthetic audit inputs. Only the full replay reads filings and runs offline Chrome."""

import io
import json
import sys
import unittest
from contextlib import redirect_stdout
from hashlib import sha256
from pathlib import Path
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tests/e2e/bd-231"))
import capacity_audit as audit
from capacity_trucks import check_rows

RELEASE = "a" * 64


def observations(role):
    def header():
        return {
            "edition": role,
            "release": RELEASE,
            "export_authorized": False,
            "decision_grade": False,
            "study_pins": {"intake": "b" * 64, "capacity": "c" * 64},
        }

    source = {
        **header(),
        "embedded_studies_checked": True,
        "sweep_sha256": "d" * 64,
        "counts": {"settings": 192, "mode_cases": 1005696, "plans": 40872},
        "trucks": {
            "national": {"schedules": 5238, "days": 157140},
            "closures": {"schedules": 780, "days": 23400},
            "fleet_rows_sha256": "e" * 64,
            "timing_sha256": "f" * 64,
        },
    }
    browser = {
        **header(),
        "full": True,
        "page_errors": 0,
        "external_requests": 0,
        "capacity": {"reporters": 191, "lists": {"1": 52, "2": 1326, "3": 22100}},
        "intake": {
            "settings": 192,
            "mode_cases": 1005696,
            "counts": {"plans": 10218},
            "sweep_sha256": "d" * 64,
            "trucks": {
                "national_schedules": 5238,
                "timing_cases": 390,
                "fleet_rows_sha256": "e" * 64,
                "timing_sha256": "f" * 64,
            },
        },
    }
    return source, browser


class BookingRows(unittest.TestCase):
    def test_every_booking_field_and_the_empty_day(self):
        sites = {"g": {"name": "TEST GATE"}}
        trip = {
            "lane": 0, "truck": 2, "kg": 10500, "since": 3, "loader": 1,
            "start": 48, "arrive": 67, "unload": 70, "bay": 4, "return": 125,
        }
        book = {
            "detail": {"day": 4, "trips": [trip, dict(trip, truck=3)]},
            "hold": 2,
            "lanes": [{"origin": 1, "receiver": "g"}],
        }
        first = ["B2", "Test Gate", "10,500", "3", "1", "00:48", "01:07", "3", "4", "01:10", "02:05", "Yes"]
        second = ["B3", *first[1:-1], "No"]
        check_rows([first, second], book, sites)
        for bad in ([], [first], [second, first], [first, first], [first, second, second], [first[:-1], second]):
            with self.subTest(length=len(bad)), self.assertRaises(audit.payload.Refusal):
                check_rows(bad, book, sites)
        for column in range(len(first)):
            changed = first.copy()
            changed[column] = "wrong"
            with self.subTest(column=column), self.assertRaises(audit.payload.Refusal):
                check_rows([changed, second], book, sites)
        book["detail"] = {"day": 7, "trips": []}
        check_rows([], book, sites)
        with self.assertRaises(audit.payload.Refusal):
            check_rows([first], book, sites)


class CapacityAudit(unittest.TestCase):
    def invoke(self, inputs, role="CANDIDATE", digest=None, code=None):
        # Include the CLI's handling of missing keys and malformed values.
        out = io.StringIO()
        with redirect_stdout(out):
            status = audit.payload.run(
                lambda: audit.src.debris.checked(lambda: audit.reconcile(*inputs, RELEASE, role, digest))
            )
        raw = out.getvalue().encode()
        try:
            result = json.loads(raw)
        except json.JSONDecodeError as exc:
            self.fail(f"{role} did not emit a single JSON report: {exc}")
        self.assertEqual(status, 8 if code else 0, result)
        if code:
            self.assertEqual(result["refusals"][0]["code"], f"FWASTE-REF-{code}")
            self.assertTrue(result["next_actions"][0]["why"])
            self.assertNotIn("source", result)
        return raw, result

    def test_only_edition_can_change_between_full_runs(self):
        raw, candidate = self.invoke(observations("CANDIDATE"))
        self.assertEqual(raw, audit.encoded(candidate))
        digest = "sha256:" + sha256(raw).hexdigest()
        current = observations("CURRENT")
        wrong = "sha256:" + sha256(raw.rstrip()).hexdigest()
        self.invoke(current, "CURRENT", wrong, code=530)
        current[1]["capacity"]["widths"] = 6
        self.invoke(current, "CURRENT", digest, code=530)
        installed_bytes, actual = self.invoke(observations("CURRENT"), "CURRENT", digest)
        self.assertEqual(installed_bytes, audit.encoded(actual))
        self.assertEqual(actual, dict(candidate, edition="CURRENT"))

    def test_refuse_mixed_or_incomplete_comparisons(self):
        for side, key, change in (
            (0, "edition", "CURRENT"),
            (1, "release", "0" * 64),
            (0, "study_pins.capacity", "1" * 64),
            (1, "study_pins.intake", "2" * 64),
            (0, "export_authorized", 0),
            (1, "decision_grade", True),
            (0, "embedded_studies_checked", False),
            (1, "full", False),
            (1, "external_requests", 1),
            (1, "page_errors", False),
            (1, "capacity", None),
            (1, "capacity.reporters", 190),
            (1, "capacity.lists.3", 22099),
            (0, "counts.plans", None),
            (1, "intake.counts.plans", 40872),
            (1, "intake.settings", 192.0),
            (0, "counts.mode_cases", 1005695),
            (1, "intake.sweep_sha256", "0" * 64),
            (0, "trucks.national.days", 157139),
            (1, "intake.trucks.national_schedules", 5237),
            (0, "trucks.closures.schedules", 390),
            (1, "intake.trucks.timing_cases", 780),
            (0, "trucks.fleet_rows_sha256", "0" * 64),
            (1, "intake.trucks.timing_sha256", "0" * 64),
        ):
            with self.subTest(side=side, key=key):
                inputs = observations("CANDIDATE")
                row = inputs[side]
                *fields, name = key.split(".")
                for field in fields:
                    row = row[field]
                if change is None:
                    del row[name]
                else:
                    row[name] = change
                self.invoke(inputs, code=531)

    def test_only_this_checkout_can_be_audited_as_current(self):
        opts = SimpleNamespace(role="CURRENT", root=ROOT / "other/data/atlas", report=ROOT / "audit.json")
        with self.assertRaisesRegex(audit.payload.Refusal, "this checkout"):
            audit.check_paths(opts)
        opts.role = "CANDIDATE"
        with self.assertRaisesRegex(audit.payload.Refusal, "separate candidate"):
            audit.check_paths(opts)
        opts.root = ROOT / "tests"
        for path, message in (
            ("tests/in-store.json", "outside"),
            ("web/report.json", "outside"),
            (Path(__file__).resolve(), "new private report"),
            (Path(__file__).resolve() / "report.json", "directory first"),
        ):
            with self.subTest(path=path), self.assertRaisesRegex(audit.payload.Refusal, message):
                opts.report = ROOT / path
                audit.check_paths(opts)


if __name__ == "__main__":
    unittest.main()
