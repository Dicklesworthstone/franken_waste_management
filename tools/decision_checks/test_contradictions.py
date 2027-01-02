"""P02 source checks and synthetic wire examples for a ranked mirror response."""
from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import contradictions as audit


class Source(unittest.TestCase):
    def test_rate_identity_from_frozen_permits(self):
        rows = audit.tx.read_csv(audit.tx.STATE)
        low = {r["permit"] for r in rows if audit.decimal(r["rate_lb_cy"]) <= 200}
        self.assertEqual(low, {"1193", "1164", "1604B", "673"})
        matched = audit.tx.read_csv(audit.tx.texas.SOURCE)
        self.assertEqual([(r["facility_id"], r["permits"], r["s_rate_lb_cy"])
                          for r in matched if audit.decimal(r["s_rate_lb_cy"]) <= 200],
                         [("1002514", "1193", "70.0")])

    def test_open_federal_inventory_before_state_filter_and_without_extension(self):
        def row(key, amount):
            return dict(facility_id=key, table="annual", year=2023, tons=amount,
                        reporting_vintage=2023, t3_isolated=False)
        sites, reference = {}, []
        for i, amount in enumerate(["12", "10", "8", None, "13"]):
            key = str(i)
            facts = dict(state="TX" if i < 2 else "CA", facility_name=key, capacity_t="10",
                         is_open="N" if i == 4 else "Y")
            annual = [row(key, amount)] * 2 if amount else []
            sites[key] = dict(facts, annual=annual, historic=[])
            reference.append(dict(facts, facility_id=key, cum_total_t=amount,
                                  rem_full_t=str(10-int(amount)) if amount else None))
        counts, neg, missing = audit.negative_balances(sites, reference)
        self.assertEqual(counts, {"TX": 2, "CA": 2})
        self.assertEqual(list(neg), ["0"])
        self.assertEqual(neg["0"]["signed_remaining_t"], "-2.000000")
        self.assertEqual(missing, {"3": dict(p02_row=5, last_annual_year=None)})
        for altered in (reference[:-1], reference + reference[:1], [dict(reference[0], state="CA"), *reference[1:]],
                        [dict(reference[0], rem_full_t="0"), *reference[1:]]):
            with self.assertRaises(ValueError):
                audit.negative_balances(sites, altered)
        sites["0"]["annual"].append(row("0", "13"))
        with self.assertRaisesRegex(ValueError, "disagreeing"):
            audit.negative_balances(sites, reference)


def wire(value):
    return json.dumps(value).encode()


class Queue(unittest.TestCase):
    def setUp(self):
        self.findings = []
        self.items = []
        for i in range(21):
            kind = "negative_remaining" if i < 9 else "unit_as_rate_field" if i == 19 else "owner_mismatch"
            identity = dict(id=f"task-{i}", kind=kind, sites=[f"site:ghgrp-{1000000+i}"])
            if i < 9 or i == 19:
                self.findings.append(deepcopy(identity))
            task = dict(identity, resolver="survey", delay_days=3, cost_lo_usd="10", cost_hi_usd="20",
                        value=dict(kind="procurement_priority", score=str(21-i)))
            self.items.append(dict(task=task, market_id="market", decision_impact="none", affected_decisions=[],
                                   latent_id="latent", market_annual_tons_st="1000"))

    def envelope(self):
        # Independent expected order: input scores descend from 21 to 1.
        rows = [dict(rank=i+1, tier=0, ranking_score=f"{21-i}.0000", item=item)
                for i, item in enumerate(self.items)]
        return dict(fmt="FMT-ENV-1", ok=True, exit=0, verb="mirror.twin-tasks", world="sim", mandate=None,
                    principal=None, plan_digest=None, as_of="2026-12-02T00:00:00Z", determinism="bitwise",
                    result=dict(kind="report", task_count=len(rows), tasks=rows), refusals=[], next_actions=[], receipts=[],
                    # Pin the wire contract independently of the reader under test.
                    no_claim={
                        "execution_authorized": False,
                        "regulatory_compliance_claim": False,
                        "engineering_signoff": False,
                        "capacity_disclosure_claim": False,
                        "emissions_report_claim": False,
                        "waste_acceptance_determination": False,
                        "competition_law_clearance_claim": False,
                        "billing_entitlement_determination": False,
                    })

    def check(self, report):
        return audit.audit_queue(self.findings, wire(self.items[::-1]), wire(report))

    def test_rank_twenty_counts_but_twenty_one_does_not(self):
        out = self.check(self.envelope())
        self.assertEqual(out["count"], 21)
        self.assertEqual(out["source_ranks"], {f"task-{i}": i+1 for i in [*range(9), 19]})
        self.items[19]["task"], self.items[20]["task"] = self.items[20]["task"], self.items[19]["task"]
        for i in (19, 20):
            self.items[i]["task"]["value"]["score"] = str(21-i)
        with self.assertRaisesRegex(audit.Refusal, "missing from the first 20"):
            self.check(self.envelope())

    def test_even_a_consistent_ranked_substitution_cannot_replace_a_required_site(self):
        for i, change in ((0, dict(id="task-other")), (1, dict(sites=self.items[0]["task"]["sites"])),
                          (1, dict(sites=["site:other", "site:ghgrp-1000001"])),
                          (19, dict(sites=["site:other"])), (19, dict(kind="coordinate_defect"))):
            original = self.items[i]["task"]
            self.items[i]["task"] = dict(original, **change)
            with self.assertRaises(audit.Refusal) as error:
                self.check(self.envelope())
            self.assertEqual((error.exception.code, error.exception.status), (531, 8))
            self.items[i]["task"] = original
        self.items[-1]["task"]["id"] = "task-1"
        with self.assertRaisesRegex(ValueError, "duplicate"):
            self.check(self.envelope())

    def test_rank_gap_forged_score_and_foreign_envelope(self):
        for changes in (dict(rank=True), dict(rank=2), dict(tier=False), dict(ranking_score="21.0001")):
            sample = self.envelope()
            sample["result"]["tasks"][0].update(changes)
            with self.assertRaises(ValueError):
                self.check(sample)
        report = self.envelope()
        report["result"]["tasks"].pop()
        report["result"]["task_count"] -= 1
        for sample in (report, dict(self.envelope(), ok=1), dict(self.envelope(), exit=False),
                       dict(self.envelope(), verb="other"), dict(self.envelope(), receipts=["foreign"])):
            with self.assertRaises(ValueError):
                self.check(sample)

    def test_cost_normalization_and_r07_before_display_rounding(self):
        a, b, inactive = self.items[:3]
        for item in (a, b):
            item.update(decision_impact="liability_or_acceptance", affected_decisions=["dec:one"])
            item["task"]["value"] = dict(kind="net_evsi", usd="5")
        b["task"]["value"]["usd"] = "5.000001"
        inactive.update(market_annual_tons_st="9999999999")
        self.assertEqual(sorted([inactive, a, b], key=audit.priority), [b, a, inactive])
        b["task"]["cost_hi_usd"] = "21"
        self.assertLess(audit.priority(a), audit.priority(b))
        a["task"]["value"] = dict(kind="regret_reduction", lo_usd="50", hi_usd="51")
        self.assertLess(audit.priority(b), audit.priority(a))
        self.assertLess(audit.priority(a), audit.priority(inactive))
        a["task"]["value"]["hi_usd"] = "49"
        with self.assertRaises(ValueError):
            audit.priority(a)

    def test_queue_syntax_and_cli_boundaries(self):
        for raw in (b'{"id":"a","id":"a"}', b'-0', b'1.0', b'NaN', b'[]'+b' '*audit.LIMIT,
                    b'{"task":', b'\xff', b'['*2000+b']'*2000):
            with self.assertRaises(ValueError):
                audit.parse(raw)
        for s in ("1e4", "00", "-0.0", "0."+"0"*19, str(2**127)):
            with self.assertRaises(ValueError):
                audit.decimal(s)
        here = Path(__file__)
        for args, status in [(["contradictions", "--queue", "-"], 2), (["contradictions", "--report", "-"], 2),
                             (["contradictions", "--queue", "-", "--report", "-"], 2), (["texas", "--queue", "-"], 2),
                             (["contradictions", "--warc", here], 8),
                             (["contradictions", "--queue", here.parent, "--report", here], 5)]:
            proc = subprocess.run([sys.executable, "-I", "-B", here.with_name("check.py"), *args],
                                  text=True, capture_output=True, timeout=10, check=False)
            self.assertEqual(proc.returncode, status, proc.stderr)
            self.assertNotIn(here.name, proc.stdout)
            if status != 2:
                self.assertTrue(audit.parse(proc.stdout.encode())["next_actions"][0]["why"])


if __name__ == "__main__":
    unittest.main()
