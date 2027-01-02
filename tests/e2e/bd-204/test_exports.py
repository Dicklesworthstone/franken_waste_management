"""The release allowlist must survive altered fields, notes and output commands."""
from copy import deepcopy
import json
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import decision
from decision import exports

PILOT = HERE.parent / "bd-043"
INDEX = json.loads((PILOT / "pilot-index.json").read_bytes())
CARDS = json.loads((PILOT / "pilot-cards.json").read_bytes())
KEY = "2000004"
FIRST, LATER = (v["known_from"] for v in CARDS["sites"][KEY])


class Redaction(unittest.TestCase):
    def test_a_changed_remedy_identifies_the_operation_without_echoing_the_evidence(self):
        seen = {}
        initial = {"refusals": [], "next_actions": [{"kind": "human", "why": "Keep the existing note."}]}
        exports.check_diagnostics(seen, "note-plan", initial)
        exports.check_diagnostics(seen, "note-plan", deepcopy(initial))
        for field in ("refusals", "kind", "why", "count"):
            changed = deepcopy(initial)
            if field == "refusals":
                changed[field].append({"why": "private-marker"})
            elif field == "count":
                changed["next_actions"] *= 2
            else:
                changed["next_actions"][0][field] = "private-marker hh:2000004"
            with self.subTest(field=field), self.assertRaises(exports.DiagnosticChange) as caught:
                exports.check_diagnostics(seen, "note-plan", changed)
            self.assertIn("note-plan", str(caught.exception))
            self.assertNotIn("private-marker", str(caught.exception))
            self.assertNotIn("2000004", str(caught.exception))
            exports.check_diagnostics(seen, "note-plan", initial)

    def test_only_the_in_force_notices_can_change_the_file(self):
        def card(cut):
            return exports.card(INDEX, CARDS, KEY, cut)

        before = card(decision.previous(FIRST))
        earlier = card(FIRST)
        later = card(LATER)
        self.assertEqual(before["state"]["withheld"], [])
        self.assertEqual(card(decision.previous(LATER))["state"], earlier["state"])
        self.assertNotEqual(later["state"], earlier["state"])
        self.assertEqual(later["federal"], earlier["federal"])
        self.assertEqual(len(later["state"]["withheld"]), 3)
        changed = deepcopy(CARDS)
        edition = changed["sites"][KEY][-1]
        edition["roles"][0]["name"] = "Unpublished Operator"
        edition["records"][0]["amount"] = "777"
        edition["disposed"]["lo_t"] = "5"
        self.assertEqual(exports.card(INDEX, changed, KEY, LATER), later)

    def test_extra_fields_or_altered_preview_are_not_allowed(self):
        folder = Path("data/private")
        dest = folder / "example card.json"
        flags = ["--index", "sites", "--pin", "index-pin", "--cards", "cards", "--cards-pin", "cards-pin"]
        action = exports.reviewed(folder, flags, "hh:" + KEY, dest, LATER)
        card = exports.card(INDEX, CARDS, KEY, LATER)
        expected = exports.report(INDEX, CARDS, flags[7], card, dest, True)
        env = dict(fmt="FMT-ENV-1", world="sim", verb=exports.VERB, principal="reviewer", mandate="mandate.allow",
                   as_of=LATER, ok=True, exit=0, plan_digest=None, receipts=[], result=expected, refusals=[],
                   determinism="bitwise", no_claim=dict.fromkeys(exports.NO_CLAIMS, False),
                   next_actions=[dict(kind="cmd", argv=action, why="local file")])

        def check(data):
            exports.check_reply(data, "allow", LATER, expected, dest, action)

        check(env)
        for field in ("note", "path", "notice", "receipt", "claim", "command", "argument", "diagnostic"):
            wrong = deepcopy(env)
            descriptor = wrong["result"]["plan"]["export"]
            if field == "note":
                wrong["note"] = "extra"
            elif field == "path":
                descriptor["file"] += ".other"
            elif field == "notice":
                descriptor["withheld"].pop()
            elif field == "receipt":
                wrong["receipts"].append("receipt")
            elif field == "claim":
                wrong["no_claim"]["execution_authorized"] = True
            elif field == "command":
                wrong["next_actions"][0]["argv"].remove("absent")
            elif field == "argument":
                wrong["next_actions"].append(dict(kind="human", argv=["unreviewed"], why="inspect"))
            else:
                wrong["next_actions"][0]["why"] = "review-note-do-not-disclose"
            with self.assertRaises(ValueError, msg=field):
                check(wrong)
        for secret in (dest.name, "private-marker.txt", "review-note-do-not-disclose"):
            denied = dict(env, mandate="mandate.deny", ok=False, exit=7, result=None,
                          next_actions=[dict(kind="human", argv=[], why=secret)])
            with self.assertRaises(ValueError):
                exports.check_reply(denied, "deny", LATER, None, dest)


if __name__ == "__main__":
    unittest.main()
