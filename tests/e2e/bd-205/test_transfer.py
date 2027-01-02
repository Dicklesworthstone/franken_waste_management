"""Boundary and mutation checks. Run the installed demonstration separately for live proof."""
from copy import deepcopy
import json
from pathlib import Path
import random
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import transfer as demo
import reference as ref


class TransferTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.data = ref.inputs()
        cls.preview = ref.paths(cls.data, "pricing-preview")
        cls.expected = ref.paths(cls.data, "read-as-planned")
        cls.argv = cls.preview["next_actions"][0]["argv"]

    def test_manifest_covers_the_custody_chain_and_all_payloads(self):
        files, bundle, report = ref.ledger()
        self.assertEqual(report["receipts"], 3)
        self.assertEqual(len(files), 4)
        self.assertEqual(demo.digest(bundle[ref.MANIFEST]),
                         "sha256:98838be7ba9f7e5589902d1a1f2017bc856878a491c4e0d78dfbe27ec7604066")
        receipts = list(map(json.loads, bundle["receipts.jsonl"].splitlines()))
        self.assertEqual([r["seq"] for r in receipts], [0, 1, 2])
        self.assertEqual(receipts[-1]["root"], report["head"])
        for line, receipt in zip(bundle["journal.jsonl"].splitlines(), receipts, strict=True):
            event = json.loads(line)
            self.assertEqual(receipt["root"], event["root"])
            self.assertEqual(receipt["key"], event["body"]["occurrence"] + ":" + event["body"]["payload"]["digest"])

    def test_prefix_diagnosis_locates_the_reversal_from_the_verified_rows(self):
        _, bundle, report = ref.ledger()
        previous, agreement, boundary, pin = ref.correction(bundle)
        self.assertEqual(len(previous), 3)
        receipts = [json.loads(line) for line in bundle["receipts.jsonl"].splitlines()]
        self.assertEqual(previous["journal.jsonl"], b"".join(bundle["journal.jsonl"].splitlines(keepends=True)[:2]))
        self.assertEqual(agreement["head"], receipts[1]["root"])
        self.assertEqual(boundary["common"], {"entries": 2, "head": receipts[1]["root"]})
        self.assertFalse(boundary["match"])
        self.assertEqual(boundary["b"]["first_unmatched"]["key"], receipts[2]["key"])
        self.assertEqual(boundary["b"]["head"], report["head"])
        self.assertEqual(boundary["b"]["first_unmatched"]["prior"], receipts[1]["root"])
        self.assertIsNone(boundary["a"]["first_unmatched"])
        self.assertRegex(pin, r"^sha256:[a-f0-9]{64}$")
        for path, raw in previous.items():
            changed = dict(bundle)
            changed[path] = raw if path == "journal.jsonl" else raw + b" "
            with self.subTest(path=path), self.assertRaises(ValueError):
                ref.correction(changed)
        changed = dict(bundle)
        rows = [json.loads(row) for row in bundle["journal.jsonl"].splitlines()]
        rows[1]["root"] = rows[0]["root"]
        changed["journal.jsonl"] = b"".join(ref.encode(r) + b"\n" for r in rows)
        with self.assertRaises(ValueError):
            ref.correction(changed)

    def test_the_second_before_the_new_filing_and_the_exclusion(self):
        first = ref.site_result(self.data, ref.EARLY)[3]
        second = ref.site_result(self.data, ref.LATE)[3]
        self.assertEqual(first["federal_st"], ["946", "947"])
        self.assertEqual(first["state_st"], ["40", "90"])
        self.assertEqual(first["gap_st"], "856")
        self.assertEqual(first["design_error_to_reconcile_bps"], "7769")
        self.assertEqual(second["federal_st"], ["506", "507"])
        self.assertEqual(second["state_st"], ["360", "810"])
        self.assertIsNone(second["contradiction"])
        rng = random.Random(39)
        cards = json.loads(self.data["state_cards"])
        original, revised = cards["sites"]["2000004"]
        for _ in range(80):
            for card in (original, revised):
                card["records"][1]["amount"] = str(rng.randrange(1, 1_000_000))
            revised["records"][0]["amount"] = str(rng.randrange(1, 1_000_000))
            data = dict(self.data, state_cards=ref.encode(cards))
            self.assertEqual(ref.site_result(data, ref.EARLY)[3], first)
            amount = int(revised["records"][0]["amount"])
            self.assertEqual(ref.site_result(data, ref.LATE)[3]["state_st"],
                             [str(2 * amount // 5), str((9 * amount + 9) // 10)])

    def test_the_portable_action_must_be_the_reviewed_one(self):
        original = self.preview["next_actions"][0]
        self.assertEqual(demo.one(self.preview, self.argv), self.argv)
        for index, word in enumerate(self.argv):
            changed = list(self.argv)
            changed[index] = word + "-other"
            with self.subTest(index=index), self.assertRaises(ValueError):
                demo.command(dict(original, argv=changed), self.argv)
        for extra in ([], [original, original], [dict(original, why="")],
                      [dict(original, kind="human")], [dict(original, cwd="/home/sender")],
                      [dict(original, argv=self.argv + ["--principal", "other"])]):
            with self.assertRaises(ValueError):
                demo.one(dict(self.preview, next_actions=extra), self.argv)

    def test_ordered_responses_preserve_context_and_paths(self):
        def inspect(value):
            return demo.frame(demo.encode(value) + b"\n", self.argv, "market.paths", 0, None)

        self.assertEqual(inspect(self.expected), self.expected)
        for field, value in [("principal", "other"), ("world", "shadow"), ("receipts", ["other"]),
                             ("mandate", "grant"), ("verb", "gate.status"), ("as_of", ref.EARLY),
                             ("no_claim", {}), ("exit", False), ("ok", 1), ("result", None),
                             ("extra", True), ("plan_digest", "changed")]:
            with self.subTest(field=field), self.assertRaises(ValueError):
                inspect(dict(self.expected, **{field: value}))
        for path in ("/home/other/paths", "../local", "C:\\temp\\paths", ".."):
            row = deepcopy(self.expected)
            row["next_actions"][0]["argv"].append(path)
            with self.assertRaises(ValueError):
                inspect(row)
        for raw in (b"{}", b"{}\n{}\n", b'{"verb":"one","verb":"two"}\n', b'{"exit":-0}\n'):
            with self.assertRaises(ValueError):
                demo.frame(raw, self.argv, "market.paths", 0, None)
        for duration in (False, -1, 1 << 64, 10.5):
            with self.assertRaises(ValueError):
                demo.record("a", "id", self.argv, duration, b"", self.expected)

    def test_normalization_touches_only_the_run_clock(self):
        self.assertEqual(demo.normalized(self.expected), self.expected)
        for verb in demo.CLOCK:
            sample = dict(self.expected, verb=verb)
            normalized = demo.normalized(sample)
            self.assertEqual(normalized, demo.normalized(dict(sample, as_of=ref.EARLY)))
            self.assertIn("as_of", sample)
            for field in sample.keys() - {"as_of"}:
                altered = dict(sample, **{field: "substituted"})
                self.assertNotEqual(normalized, demo.normalized(altered))

    def test_a_refusal_requires_its_original_recovery(self):
        prior = ref.paths(self.data, "before-pricing")
        argv = self.argv[:-1] + [ref.pilot.ROADS]
        raw = ref.encode(prior) + b"\n"
        self.assertEqual(demo.frame(raw, argv, "market.paths", 5, 253), prior)
        for wrong, code, reason in ((raw, 8, 530), (raw, 5, None),
                                    (ref.encode(dict(prior, next_actions=[])) + b"\n", 5, 253)):
            with self.assertRaises(ValueError):
                demo.frame(wrong, argv, "market.paths", code, reason)

    def test_only_admitted_inputs_and_declared_machine_classes(self):
        self.assertEqual(len(demo.input_pins()), len(demo.INVENTORY))
        tools = {k: ref.digest(k.encode()) for k in demo.TOOLS}
        ctx = demo.settings("linux-x86_64", "f" * 40, tools)
        self.assertEqual([t["cache"] for t in ctx["trials"]], ["cold", "warm"] * 2)
        self.assertEqual(len({t["codeset"] for t in ctx["trials"]}), 2)
        self.assertFalse(ctx["latency_claim"] or ctx["runner_approval"] or ctx["mcp_qualified"])
        for machine, revision, pins in [("personal/path", "f" * 40, tools), ("VM", "HEAD", tools),
                                        ("VM", "f" * 40, {}), ("VM", "f" * 40, dict(tools, fwaste="x"))]:
            with self.assertRaises(ValueError):
                demo.settings(machine, revision, pins)


if __name__ == "__main__":
    unittest.main()
