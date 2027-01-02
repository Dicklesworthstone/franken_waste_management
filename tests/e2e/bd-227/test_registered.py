"""Use the independent F3 calculation to exercise the registered wire interface."""
import json
from hashlib import sha256
from pathlib import Path
import subprocess
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import reference
import registered
import f3
import native


class RegisteredF3(unittest.TestCase):
    def test_stdin_sequence_cannot_repeat_a_valid_answer_for_another_draw(self):
        rows = f3.wire.parse((HERE / "markets.json").read_bytes())
        requests = []

        def record(name, case):
            payload = json.dumps(case, ensure_ascii=False).encode()
            requests.append((name, sha256(payload).digest()))

        for n, order in enumerate(native.reorderings(rows), 1):
            record(f"order-{n:03}", order)
        self.assertEqual(len({pin for _, pin in requests}), 226)
        for name, case in native.boundaries(rows):
            record(name, case)
            record(name + "-reverse", list(reversed(case)))
        for n, invalid in enumerate(native.invalid(rows), 1):
            record(f"invalid-{n}", invalid)
        record("restore-roster", rows)
        native.verify_inputs(requests)
        self.assertEqual(len(requests), 254)
        self.assertEqual(requests[0][1], requests[-1][1])
        with self.assertRaisesRegex(ValueError, "request sequence"):
            native.verify_inputs(requests[:-1])
        with self.assertRaisesRegex(ValueError, "request sequence"):
            native.verify_inputs([requests[0], (requests[1][0], requests[0][1]), *requests[2:]])
        with self.assertRaisesRegex(ValueError, "request sequence"):
            native.verify_inputs([requests[1], requests[0], *requests[2:]])

    def test_inventory_covers_every_order_and_both_sides_of_the_threshold(self):
        plan = registered.registration()
        self.assertEqual(plan["argv"], ["bash", "tests/e2e/bd-227/run.sh", "--registered"])
        self.assertEqual(plan["inputs"][-1], "bin/fwaste-mirror")
        self.assertEqual(len(plan["inputs"]), len(set(plan["inputs"])))
        self.assertTrue(all((HERE.parents[2] / p).is_file() for p in plan["inputs"][:-1]))
        pins = reference.digests()
        self.assertEqual(len(pins), 257)
        self.assertEqual([s["step"] for s in plan["steps"]], list(pins))
        self.assertEqual([s["exit_code"] for s in plan["steps"]], [0] * 246 + [2] * 7 + [0, 0, 8, 0])
        self.assertEqual(len({pins[k] for k in pins if k.startswith("order-")}), 1)
        self.assertEqual(pins["order-001"], pins["restore-roster"])
        self.assertEqual(pins["compare"], pins["recover"])
        self.assertNotEqual(pins["compare"], pins["altered-bound"])
        self.assertNotEqual(pins["changed_labels"], pins["tied_margin"])
        for name in pins:
            if name.endswith("-reverse"):
                self.assertEqual(pins[name], pins[name.removesuffix("-reverse")])

    def test_both_entry_points_verify_report_before_digest(self):
        rows = f3.wire.parse((HERE / "markets.json").read_bytes())
        raw = reference.expected(rows)
        changed = raw.replace(b'"wrong_robust_ub95":"0.0517"', b'"wrong_robust_ub95":"0.0500"')
        self.assertNotEqual(changed, raw)
        for report, pin, status, code in [
            (raw, registered.PIN, 0, None),
            (changed, registered.PIN, 8, "FWASTE-REF-531"),
            (changed, "0" * 64, 8, "FWASTE-REF-531"),
            (raw, "0" * 64, 8, "FWASTE-REF-530"),
            (raw + raw, registered.PIN, 8, "FWASTE-REF-531"),
        ]:
            outputs = []
            for name in ("check", "diagnostic"):
                argv = [sys.executable, "-I", "-B", f"tools/decision_checks/{name}.py",
                        *registered.CHECK[4:-1], pin]
                run = subprocess.run(argv, cwd=HERE.parents[2], input=report, capture_output=True, timeout=35)
                self.assertEqual(run.returncode, status, run.stderr)
                outputs.append(run.stdout)
            self.assertEqual(*outputs)
            env = json.loads(outputs[0])
            self.assertEqual((env["exit"], env["ok"], env["world"]), (status, not status, "sim"))
            self.assertTrue(all(x is False for x in env["no_claim"].values()))
            self.assertIs(env["result"]["diagnostic_only"], True)
            if code:
                self.assertEqual([r["code"] for r in env["refusals"]], [code])
                self.assertEqual(env["next_actions"], [env["refusals"][0]["next"]])
                self.assertNotIn("result", env["result"])
            else:
                self.assertEqual(env["result"]["observed_sha256"], pin)
                result = env["result"]["result"]
                self.assertEqual((result["registered_draws"], result["wrong_robust_ub95"]), (200, "3/58"))
                self.assertFalse(result["publication_authorized"])
                self.assertFalse(result["execution_authorized"])


if __name__ == "__main__":
    unittest.main()
