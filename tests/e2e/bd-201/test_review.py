"""Properties of the independent comparison. No record or signature is generated here."""
from copy import deepcopy
from pathlib import Path
import runpy
import unittest

review = runpy.run_path(str(Path(__file__).with_name("review.py")))
selection, expire, exits = (review[name] for name in ("selection", "expire", "exits"))
CHECKOUT = "c" * 40
EARLY = "GATE-DATA-03"


def lines(rows):
    return b"".join(review["encode"](row) + b"\n" for row in rows)


class Selection(unittest.TestCase):
    def setUp(self):
        self.due = exits()
        self.rows = []
        for gate, rung in self.due.items():
            row = dict(gate=gate, command="gate:" + gate, checkout=CHECKOUT, counts=True,
                       milestone="M0", rung=rung, result={"kind": "pass"}, toolchain="same",
                       record=review["digest"](gate.encode()), closure="test build")
            row["class"] = "exit"
            self.rows.append(dict(result=row, verb="verify.record", ok=True, exit=0,
                                  plan_digest=review["digest"](row["command"].encode())))

    def read(self, data):
        return selection(data, CHECKOUT, self.due)

    def test_complete_set_in_either_order(self):
        self.assertEqual(len(self.due), 22)
        self.assertIn(EARLY, self.due)
        self.assertEqual(self.read(lines(self.rows)), self.read(lines(reversed(self.rows))))
        with self.assertRaisesRegex(ValueError, "line feed"):
            self.read(lines(self.rows)[:-1])

    def test_every_omission_and_repeated_replacement(self):
        for index, row in enumerate(self.rows):
            with self.subTest(gate=row["result"]["gate"]):
                short = self.rows[:index] + self.rows[index + 1:]
                with self.assertRaisesRegex(ValueError, row["result"]["gate"]):
                    self.read(lines(short))
                with self.assertRaisesRegex(ValueError, "repeated"):
                    self.read(lines(short + [short[-1]]))

    def test_wrong_arm_decision_or_build(self):
        for key, value in [("gate", "GATE-OTHER-01"), ("milestone", "M1"),
                           ("command", "e2e:bd-001"), ("counts", False), ("counts", 1),
                           ("result", {"kind": "pass_self_verified"}), ("rung", "FI"),
                           ("checkout", "b" * 40), ("closure", "different"),
                           ("record", ""), ("toolchain", "newer"), ("class", "cap")]:
            rows = deepcopy(self.rows)
            early, = [r for r in rows if r["result"]["gate"] == EARLY]
            with self.subTest(field=key), self.assertRaises(ValueError):
                early["result"][key] = value
                self.read(lines(rows))

    def test_duplicate_json_keys_cannot_override_a_refusal(self):
        data = lines(self.rows).replace(b'"counts":true', b'"counts":false,"counts":true', 1)
        with self.assertRaisesRegex(ValueError, "duplicate"):
            self.read(data)

    def test_false_and_rounded_exits_are_not_zero_status(self):
        for status in (False, 0.0, "0", None):
            with self.subTest(status=status), self.assertRaises(ValueError):
                self.read(lines([dict(self.rows[0], exit=status), *self.rows[1:]]))

    def test_read_must_repeat_every_reviewed_argument_without_effects(self):
        at = "2027-01-01T00:00:00Z"
        pin = review["digest"](b"reviewed")
        plan = dict(milestone="M0", read_pin=pin, selection_checked=True, records_checked=True,
                    closable=True, ready=True, due_exit_rows=22, due_exit_rows_with_record=22,
                    effects=[], commit_supported=False)
        read = ["fwaste", "gate", "status", "--milestone", "M0", "--read-pin", pin, "--records",
                "records", "--selected", "chosen.jsonl", "--trust", "trust.json", "--as-of", at]

        def check(argv=read, **edits):
            preview = dict(result=dict(plan=dict(plan, **edits)), next_actions=[dict(kind="cmd", argv=argv)])
            return review["read_action"](preview, at)

        self.assertEqual(check(), read)
        for pos, arg in enumerate(read):
            with self.subTest(position=pos), self.assertRaises(ValueError):
                check(read[:pos] + [arg + ".changed"] + read[pos + 1:])
        with self.assertRaises(ValueError):
            check(read + ["--commit"])
        for field, value in [("effects", ["write"]), ("commit_supported", None), ("ready", False),
                             ("read_pin", review["digest"](b"substitute")), ("records_checked", False),
                             ("selection_checked", False), ("closable", False), ("due_exit_rows", 21)]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                check(**{field: value})

    def test_a_duplicate_exit_or_substituted_id_cannot_hide_behind_a_correct_total(self):
        chosen = self.read(lines(self.rows))
        wanted = {gate: dict(candidate=row["plan_digest"], record=row["result"]["record"])
                  for gate, row in chosen.items()}
        rows = [{"class": "exit", "gate": gate, "records": [pins["record"]]} for gate, pins in wanted.items()]
        view = dict(milestone="M0", records_checked=True, due_exit_rows=22, due_exit_rows_with_record=22,
                    rejected=[], closable=True, gates=[r for r in rows if r["gate"] != EARLY],
                    early_exits=[r for r in rows if r["gate"] == EARLY],
                    selection=dict(requested=wanted, outside=[], missing=[]),
                    candidates=[dict(checkout=CHECKOUT, closure="test build", toolchain="same", missing=[])])
        review["inspect_view"](view, chosen, set())
        for replacement in (view["gates"][0], dict(view["early_exits"][0], records=[]),
                            dict(view["early_exits"][0], records=view["gates"][0]["records"])):
            with self.subTest(replacement=replacement), self.assertRaises(ValueError):
                review["inspect_view"](dict(view, early_exits=[replacement]), chosen, set())

    def test_expiry_at_the_selected_second_preserves_earlier_and_unrelated_grants(self):
        t = [f"2027-01-01T00:00:0{i}Z" for i in range(6)]
        selected = {"g" + str(i): {"result": dict(at=t[at], runner=who)}
                    for i, (at, who) in enumerate([(1, "a"), (2, "b"), (3, "a"), (3, "a")])}

        def rule(runner, key, start, end):
            return {"runner": runner, "key": key, "from": t[start], "until": t[end]}

        prior = rule("a", "prior", 0, 2)
        other = rule("b", "other", 0, 5)
        policy = {"runners": [prior, other, rule("a", "active", 1, 4),
                              rule("a", "new", 3, 5), rule("a", "later", 4, 5)]}
        original = deepcopy(policy)
        changed, missing = expire(policy, selected)
        self.assertEqual(policy, original)
        self.assertEqual(missing, {"g2", "g3"})
        self.assertEqual(changed["runners"], [prior, other, rule("a", "active", 1, 3)])

    def test_selection_and_policy_pins_are_not_interchangeable(self):
        here = Path(__file__)
        self.assertEqual(review["pinned"](here, review["digest"](here.read_bytes()), "audit"), here.read_bytes())
        with self.assertRaisesRegex(ValueError, "independent policy pin"):
            review["pinned"](here, review["digest"](lines(self.rows)), "policy")


if __name__ == "__main__":
    unittest.main()
