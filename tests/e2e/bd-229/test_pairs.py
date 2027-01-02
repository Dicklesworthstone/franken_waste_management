"""Exercise the installed comparison contract against independent positional answers."""
from copy import deepcopy
from fractions import Fraction
from hashlib import sha256
from pathlib import Path
import subprocess
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import pair_reference
import pair_replay as replay
import f3


class PairReplay(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.expected = dict(pair_reference.responses())
        cls.original = cls.expected["order-00"]
        cls.markets = (HERE.parent / "bd-227/markets.json").read_bytes()

    def test_inputs_are_distinct_and_reach_the_same_answers(self):
        spec = replay.registration()
        self.assertEqual((spec["id"], spec["gate"]), ("e2e:bd-229", "GATE-TWIN-01"))
        self.assertEqual([row["step"] for row in spec["steps"]], list(self.expected))
        self.assertEqual(len(self.expected), 293)
        self.assertEqual(self.expected["compare"], self.expected["recover"])
        requests, checks = [], 0
        for name, _, case in replay.rosters():
            data = f3.canonical(case)
            requests.append((name, sha256(data).digest()))
            raw = self.expected[name]
            result = f3.check(data, raw, compare_pairs=True)
            self.assertFalse(result["execution_authorized"] or result["publication_authorized"])
            self.assertEqual(result["frozen_pair_denominator"], 190)
            draws = f3.wire.parse(raw)["result"]["draws"]
            self.assertEqual(len(draws), 200)
            self.assertEqual(sha256(bytes(n for row in draws for n in row)).hexdigest(), result["draws_sha256"])
            checks += len(draws)
        self.assertEqual(checks, 58000)
        self.assertEqual(len({digest for _, digest in requests}), 290)
        replay.verify_inputs(requests)
        requests[1] = (requests[1][0], requests[0][1])
        with self.assertRaisesRegex(ValueError, "input roster or order"):
            replay.verify_inputs(requests)

    def test_one_wrong_copy_is_not_hidden_by_unchanged_bounds(self):
        def bounds(raw):
            rows = f3.wire.parse(raw)["result"]["draws"]
            return (sorted(Fraction(d - w, d) for _, d, w in rows)[9],
                    sorted(Fraction(w, n) for n, _, w in rows)[190])

        changed = replay.alter(self.original)
        self.assertNotEqual(changed, self.original)
        self.assertEqual(bounds(self.original), (Fraction(55, 58), Fraction(3, 58)))
        self.assertEqual(bounds(self.original), bounds(changed))
        with self.assertRaisesRegex(f3.Refusal, r"draw 17 \(zero based\)") as refused:
            f3.check(self.markets, changed, compare_pairs=True)
        self.assertEqual((refused.exception.code, refused.exception.status), (531, 8))
        self.assertEqual(refused.exception.remedy, f3.PAIR_REMEDY)

    def test_reject_nonintegers_missing_counts_and_foreign_context(self):
        original = f3.wire.parse(self.original)
        self.assertEqual(original["result"]["draws"][17], [181, 181, 0])
        for row in ([181, 181, False], [181, 181], [181, 181, 0, 0], {"wrong": 0}, None):
            altered = deepcopy(original)
            altered["result"]["draws"][17] = row
            with self.assertRaisesRegex(f3.Refusal, "draw 17"):
                f3.check(self.markets, f3.canonical(altered), compare_pairs=True)
        for change in (
            lambda r: r["result"]["draws"].pop(),
            lambda r: r["result"]["draws"].append([0, 0, 0]),
            lambda r: r["result"]["report"].update(wrong_robust_ub95="0.0500"),
            lambda r: r["result"].update(diagnostic_only=1),
            lambda r: r.update(world="live"),
            lambda r: r.update(principal="unapproved"),
            lambda r: r.update(verb="mirror twin-f3-eval"),
            lambda r: r["no_claim"].clear(),
        ):
            altered = deepcopy(original)
            change(altered)
            with self.assertRaises(f3.Refusal) as refused:
                f3.check(self.markets, f3.canonical(altered), compare_pairs=True)
            self.assertEqual((refused.exception.code, refused.exception.status), (531, 8))
        with self.assertRaises(f3.Refusal):
            f3.check(self.markets, self.original)
        with self.assertRaises(f3.Refusal):
            f3.check(self.markets, (HERE.parent / "bd-227/mirror.json").read_bytes(), compare_pairs=True)

    def test_public_commands_refuse_bad_pin_and_recover(self):
        for raw, pin, status, code in [
            (self.original, replay.PIN, 0, None),
            (replay.alter(self.original), replay.PIN, 8, "FWASTE-REF-531"),
            (self.original, "0" * 64, 8, "FWASTE-REF-530"),
            (self.original + self.original, replay.PIN, 8, "FWASTE-REF-531"),
            (self.original, replay.PIN, 0, None),
        ]:
            replies = []
            for tool in ("check", "diagnostic"):
                run = subprocess.run([sys.executable, "-I", "-B", f"tools/decision_checks/{tool}.py",
                                      *replay.CHECK[4:-1], pin],
                                     input=raw, cwd=HERE.parents[2], capture_output=True, timeout=35)
                self.assertEqual(run.returncode, status, run.stderr)
                replies.append(run.stdout)
            self.assertEqual(*replies)
            env = f3.wire.parse(replies[0])
            self.assertEqual((env["ok"], env["exit"], env["world"]), (not status, status, "sim"))
            self.assertTrue(all(v is False for v in env["no_claim"].values()))
            if code:
                self.assertEqual([r["code"] for r in env["refusals"]], [code])
                self.assertEqual(env["next_actions"], [env["refusals"][0]["next"]])
                self.assertNotIn("result", env["result"])
            else:
                self.assertEqual(replies[0], self.expected["compare"])
                self.assertEqual(env["result"]["observed_sha256"], pin)


if __name__ == "__main__":
    unittest.main()
