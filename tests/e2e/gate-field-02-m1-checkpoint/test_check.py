"""Exercise the BD-136 checker with a freshly collected synthetic log on stdin."""
import json
import os
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check


class Replay(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.run_id = os.environ["FWASTE_E2E_RUN_ID"]
        cls.lines = check.check(sys.stdin, cls.run_id)
        cls.index = {check.parse_step(line, "BD-136")["step"]: i for i, line in enumerate(cls.lines)}
        if len(cls.lines) != 13:
            raise ValueError("expected a thirteen-step replay")

    def reject(self, lines):
        with self.assertRaises(ValueError):
            check.check(lines, self.run_id)

    def source_row(self, i):
        try:
            return json.loads(self.lines[i])
        except json.JSONDecodeError as exc:
            self.fail(f"invalid source row {i} at column {exc.colno}")

    def change(self, step, mutate, *, reseal=True):
        lines = self.lines.copy()
        i = self.index[step]
        row = self.source_row(i)
        mutate(row)
        if reseal:
            row["envelope_digest"] = check.digest(row["evidence"])
        lines[i] = json.dumps(row)
        self.reject(lines)

    def test_population(self):
        for i in range(len(self.lines)):
            self.reject(self.lines[:i] + self.lines[i+1:])
        self.reject(self.lines + self.lines[:1])
        self.reject(self.lines + ['{"run_id":'])
        self.reject(self.lines + ['{"\\u0073tep":'])
        self.reject(self.lines + ['{"step":"x","step":"x"}'])
        self.change(check.CONTRACT, lambda row: row.update(run_id="previous"))
        self.change(check.CONTRACT, lambda row: row.update(command="echo ok"))
        self.change(check.CONTRACT, lambda row: row.update(duration_ms=False))
        self.change(check.CONTRACT, lambda row: row.update(exit_code=1))
        self.change(check.KILL, lambda row: row.update(envelope_digest="sha256:"+"0"*64), reseal=False)

    def test_rehashed_inferences(self):
        name = check.CLI+"contract_ok"
        self.change(name, lambda row: row["evidence"].update(world="shadow"))
        self.change(name, lambda row: row["evidence"].update(verb="mirror field-join-report"))
        self.change(name, lambda row: row["evidence"].update(as_of="2027-04-11"))
        self.change(name, lambda row: row["evidence"]["result"].update(kind="set"))
        self.change(name, lambda row: row["evidence"]["no_claim"].update(execution_authorized=True))
        self.change(name, lambda row: row["evidence"]["result"].update(owner_consent_verified=True))
        self.change(name, lambda row: row["evidence"]["result"].update(point_mass_tons="17.500000"))
        self.change(name, lambda row: row["evidence"]["result"]["shadow_claim"].update(claim_kind="causal_lift"))
        self.change(check.CONTRACT, lambda row: row["evidence"]["join_report"].update(sample_id="altered"))

        def claim(row):
            result = row["evidence"]
            data = result["data_contract"]
            data["first_useful_result"]["validates_financial_lift"] = True
            data.pop("contract_digest")
            data["contract_digest"] = check.digest(dict(data, join_report_digest=result["join_report"]["report_digest"]))

        self.change(check.CONTRACT, claim)

    def change_contract(self, mutate):
        def alter(row):
            result = row["evidence"].get("result", row["evidence"])
            report, data = result["join_report"], result["data_contract"]
            mutate(report, data)
            report.pop("report_digest")
            report["report_digest"] = check.digest(report)
            data.pop("contract_digest")
            data["contract_digest"] = check.digest(dict(data, join_report_digest=report["report_digest"]))

        for step in (check.CONTRACT, check.CLI+"contract_ok"):
            with self.subTest(step=step):
                self.change(step, alter)

    def test_changed_shared_bounds_with_all_three_digests_recomputed(self):
        self.change_contract(lambda report, _: report["account_mass_claims"][0].update(hi_tons="99.000000"))

    def test_resealed_join_and_residual_tables(self):
        self.change_contract(lambda report, _: report["joins"][0].update(max_fanout_right=9))
        self.change_contract(lambda report, _: report["joins"][1].update(ambiguous_left_count=False))
        self.change_contract(lambda report, _: report["joins"].pop())
        self.change_contract(lambda report, _: report["residuals"][1].update(delta="0"))
        self.change_contract(lambda report, _: report["residuals"][2].update(unit="kg"))
        self.change_contract(lambda report, _: report.update(missing_claims=[]))

    def test_resealed_contract_scope(self):
        def grant(report, data):
            report["supportable"].append("causal_lift")
            data["supportable_decisions"] = report["supportable"]

        self.change_contract(grant)
        self.change_contract(lambda _, data: data.update(prohibited_inferences=[]))
        self.change_contract(lambda report, _: report.update(sample_id="other"))
        self.change_contract(lambda _, data: data.update(consent_ref="outside"))

    def test_unsupported_authority_cannot_be_added_to_a_valid_result(self):
        self.change_contract(lambda _, data: data["first_useful_result"].update(collected_cash="20.00"))
        self.change_contract(lambda report, _: report.update(authorizes_billing=True))
        name = check.CLI+"contract_ok"
        self.change(name, lambda row: row["evidence"].update(receipts=["external-action"]))
        self.change(name, lambda row: row["evidence"].update(mandate="execute"))
        self.change(name, lambda row: row["evidence"]["result"].update(sample_accepted=True))
        self.change(name, lambda row: row["evidence"]["result"]["shadow_claim"].update(validates_financial_lift=True))
        self.change(name, lambda row: row["evidence"]["result"]["shadow_claim"].update(note="causal lift established"))

    def test_resealed_matching_fallbacks_still_have_to_withdraw_operator_claims(self):
        for field in ("withdrawn_claims", "preserved_journeys"):
            lines = self.lines.copy()
            for step in (check.KILL, check.CLI+"kill_wedge_data"):
                i = self.index[step]
                row = self.source_row(i)
                result = row["evidence"].get("result", row["evidence"])
                result[field] = []
                disposition = {k: v for k, v in result.items() if k not in {
                    "disposition_digest", "outcome", "checkpoint_recorded", "owner_consent_verified"}}
                result["disposition_digest"] = check.digest(disposition)
                row["envelope_digest"] = check.digest(row["evidence"])
                lines[i] = json.dumps(row)
            with self.subTest(field=field):
                self.reject(lines)

    def test_bad_next_action_in_all_copies(self):
        def alter(row):
            action = dict(kind="human", why="continue without evidence", argv=[])
            row["next_actions"] = row["evidence"]["next_actions"] = [action]
            if row["evidence"]["refusals"]:
                row["evidence"]["refusals"][0]["next"] = action

        for step in check.FAILURES:
            with self.subTest(step=step):
                self.change(step, alter)

    def test_rehashed_dates(self):
        self.change(check.KILL, lambda row: row["evidence"].update(triggered_on="2027-05-30"))
        self.change(check.CLI+"pending", lambda row: row["evidence"]["result"].update(kill_id="KILL-WEDGE-DATA"))
        self.change(check.CLI+"kill_wedge_data", lambda row: row["evidence"]["result"].update(checkpoint_recorded=True))
        self.change(check.CLI+"future_receipt", lambda row: row["evidence"].update(as_of="2026-12-02"))
        self.change(check.CLI+"changed_deadline", lambda row: row["evidence"]["result"].update(kill_id="KILL-WEDGE-DATA"))

    def test_refusals(self):
        for step, (_, refusal) in check.FAILURES.items():
            if refusal is None:
                self.change(step, lambda row: row.update(next_actions=[]))
                self.change(step, lambda row: row["evidence"].update(result={}))
                continue
            self.change(step, lambda row: row.update(refusal_codes=[]))
            self.change(step, lambda row: row.update(next_actions=[]))
            self.change(step, lambda row: row["evidence"]["refusals"][0].update(exit=0))
            self.change(step, lambda row: row["evidence"].update(result={}))


if __name__ == "__main__":
    unittest.main()
