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
        if len(cls.lines) != 11:
            raise ValueError("expected an eleven-step replay")

    def reject(self, lines):
        with self.assertRaises(ValueError):
            check.check(lines, self.run_id)

    def change(self, step, mutate, *, reseal=True):
        lines = self.lines.copy()
        i = self.index[step]
        try:
            row = json.loads(lines[i])
        except json.JSONDecodeError as exc:
            self.fail(f"invalid source row {i} at column {exc.colno}")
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
        self.change(name, lambda row: row["evidence"]["no_claim"].update(execution_authorized=True))
        self.change(name, lambda row: row["evidence"]["result"].update(owner_consent_verified=True))
        self.change(name, lambda row: row["evidence"]["result"].update(point_mass_tons="17.500000"))
        self.change(check.CONTRACT, lambda row: row["evidence"]["join_report"].update(sample_id="altered"))

        def claim(row):
            result = row["evidence"]
            data = result["data_contract"]
            data["first_useful_result"]["validates_financial_lift"] = True
            data.pop("contract_digest")
            data["contract_digest"] = check.digest(dict(data, join_report_digest=result["join_report"]["report_digest"]))

        self.change(check.CONTRACT, claim)

    def test_rehashed_dates(self):
        self.change(check.KILL, lambda row: row["evidence"].update(triggered_on="2027-05-30"))
        self.change(check.CLI+"pending", lambda row: row["evidence"]["result"].update(kill_id="KILL-WEDGE-DATA"))
        self.change(check.CLI+"kill_wedge_data", lambda row: row["evidence"]["result"].update(checkpoint_recorded=True))
        self.change(check.CLI+"future_receipt", lambda row: row["evidence"].update(as_of="2026-12-02"))

    def test_refusals(self):
        for step in check.FAILURES:
            self.change(step, lambda row: row.update(refusal_codes=[]))
            self.change(step, lambda row: row.update(next_actions=[]))
            self.change(step, lambda row: row["evidence"]["refusals"][0].update(exit=0))
            self.change(step, lambda row: row["evidence"].update(result={}))


if __name__ == "__main__":
    unittest.main()
