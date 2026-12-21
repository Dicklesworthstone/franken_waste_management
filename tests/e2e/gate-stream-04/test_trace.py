"""Attack the accounting oracle with altered, rehashed outputs from the actual native runner."""
from copy import deepcopy
from datetime import datetime
from pathlib import Path
import unittest

import check as c


def rebind(env):
    frame = env["result"]
    preflight = frame["preflight"]
    reading = preflight["reading"]
    report = reading["report"]
    report["report_digest"] = c.digest(c.encoded({k: v for k, v in report.items() if k != "report_digest"}))
    reading["replay_digest"] = c.digest(c.encoded([
        "fwaste.ticket_month.v1", reading["scope"], int(datetime.fromisoformat(reading["as_of"]).timestamp()),
        reading["visible_rows"], reading["corrections_applied"], reading["visible_digest"], report["report_digest"],
    ]))
    frame["preflight_digest"] = c.digest(c.encoded(preflight))


class Trace(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.program = c.native("ticket_month")
        cls.rows = c.fixture()
        status, cls.original, _ = c.invoke(cls.program, [c.FIRST], c.request("original", cls.rows, c.SCOPE))
        c.check(status == 0, "native fixture did not run")
        c.verify("original", c.FIRST, cls.rows, 0, 0, cls.original)

    def test_rehashed_false_claims(self):
        edits = [
            ("no_claim.billing_entitlement_determination", True),
            ("validates_financial_lift", True),
            ("collection", "operator"),
            ("unsupported.0.decision", "site_mass_only"),
            ("reading.scope.source.class", "reported"),
            ("reading.as_of", c.FIX),
            ("reading.visible_rows", 201),
            ("reading.corrections_applied", 1),
            ("reading.visible_digest", c.digest(b"missing-history")),
            ("reading.report.selected_digest", c.digest(b"changed-tickets")),
            ("reading.report.no_claim.capacity_disclosure_claim", True),
            ("reading.report.daily_balances.13.signed_residual_ug", "0"),
            ("reading.report.leakages.0.ticket_id", "T-202703-0045"),
            ("reading.report.leakages.1.contrast_note", "bill immediately"),
            ("reading.report.site_id", "another-site"),
            ("reading.report.monitor_events", []),
            ("reading.report.auf_kind", "total_load"),
            ("reading.report.airspace_burn_cy_hi", "4027.49"),
        ]
        for path, value in edits:
            with self.subTest(path=path):
                env = deepcopy(self.original)
                node = env["result"]["preflight"]
                *keys, final = path.split(".")
                for key in keys:
                    node = node[int(key) if key.isdigit() else key]
                self.assertNotEqual(node[final], value)
                node[final] = value
                rebind(env)
                with self.assertRaises(ValueError):
                    c.verify("original", c.FIRST, self.rows, 0, 0, env)

    def test_redistribution_preserves_month(self):
        name, cut, rows, scope, code, refusal = next(x for x in c.cases() if x[0] == "shifted")
        status, env, _ = c.invoke(self.program, [cut], c.request(name, rows, scope))
        self.assertEqual(status, code)
        c.verify(name, cut, rows, code, refusal, env)
        for key in ("total_scaled_in_ug", "total_placed_out_ug", "total_signed_residual_ug"):
            self.assertEqual(env["result"]["preflight"]["reading"]["report"][key],
                             self.original["result"]["preflight"]["reading"]["report"][key])
        with self.assertRaisesRegex(ValueError, "day 1 allocation"):
            c.verify("original", cut, self.rows, 0, 0, env)

    def test_refusal_cannot_lose_its_action(self):
        name, cut, rows, scope, code, refusal = next(x for x in c.cases() if x[0] == "no-band")
        status, env, _ = c.invoke(self.program, [cut], c.request(name, rows, scope))
        self.assertEqual(status, code)
        c.verify(name, cut, rows, code, refusal, env)
        env["next_actions"] = []
        with self.assertRaises(ValueError):
            c.verify(name, cut, rows, code, refusal, env)

    def test_digest_is_not_a_path(self):
        with self.assertRaisesRegex(ValueError, "bad evidence name"):
            c.read_evidence(Path.cwd(), "../replay.json")
        with self.assertRaisesRegex(ValueError, "bad evidence name"):
            c.read_evidence(Path.cwd(), "0"*63+"X")
