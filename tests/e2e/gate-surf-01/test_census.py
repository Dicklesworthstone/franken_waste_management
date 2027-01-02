"""The census must notice a verb that never worked, a handler that is missing and a command that went stale."""
import json
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import census

VERBS = [
    {"id": "triage", "words": [], "milestone": "M0", "section": "44.3"},
    {"id": "doctor", "words": ["doctor"], "milestone": "M0", "section": "44.3"},
    {"id": "replay", "words": ["replay"], "milestone": "M0", "section": "42.1"},
    {"id": "replay.diff", "words": ["replay", "diff"], "milestone": "M0", "section": "42.1"},
    {"id": "world.open", "words": ["world", "open"], "milestone": "M1", "section": "40.1"},
]
BUILT = {"triage", "doctor", "replay", "replay.diff"}


def step(args, code=0, refusal=None, program="fwaste"):
    """One logged call. Several are wrong on purpose, so `args` leaves out the program: the docs test parses every
    whole command it finds in these scripts."""
    command = f"{program} {args}".strip()
    return json.dumps({
        "log": "ADR-VER-04", "gate": "GATE-SURF-01", "bead": "BD-031", "run_id": "t", "step": command,
        "command": command, "exit_code": code, "envelope_digest": "sha256:" + "0" * 64, "duration_ms": 1,
        "refusal_codes": [refusal] if refusal else [], "next_actions": [],
    }, separators=(",", ":"))


GOOD = [
    step(""),
    step("--as-of 2026-01-01T00:00:00Z doctor", program="env FWASTE_WASTEDB_ROOT=/x /build/fwaste"),
    step("--principal=--commit replay r1 --json", 4),
    step("replay diff --a 'run one' --b two"),
    step("--world sim world open w1", 2, "FWASTE-REF-535"),
]


def run(lines, built=BUILT):
    return census.census(lines, VERBS, built)


class Census(unittest.TestCase):
    def test_a_complete_log_counts_every_milestone(self):
        # Cargo puts its own text before and between the steps.
        report = run(["running 2 tests", *GOOD, "test a ... ok"])
        self.assertEqual(report["problems"], [])
        self.assertEqual(report["milestones"], {
            "M0": dict(registered=4, built=4, worked=4, refused=0),
            "M1": dict(registered=1, built=0, worked=0, refused=1),
        })

    def test_help_plans_and_failures_are_not_work(self):
        for args, code, refusal in [
            ("doctor --help", 0, None),
            ("help doctor", 0, None),
            ("--plan doctor", 0, None),
            ("doctor", 2, None),                      # a usage error
            ("doctor", 5, "FWASTE-REF-253"),          # a broken data path
            ("robot-docs schema --verb doctor", 2, None),
        ]:
            with self.subTest(args=args, code=code):
                problems = run([GOOD[0], step(args, code, refusal), *GOOD[2:]])["problems"]
                self.assertEqual(len(problems), 1, problems)
                self.assertTrue(problems[0].startswith("doctor (plan §44.3) is built, and no logged call"))

    def test_a_longer_verb_does_not_credit_the_shorter_one(self):
        problems = run([*GOOD[:2], *GOOD[3:]])["problems"]
        self.assertEqual([p.split()[0] for p in problems], ["replay"])

    def test_a_missing_handler_and_an_early_one_both_show(self):
        problems = run(GOOD, BUILT - {"doctor"})["problems"]
        self.assertEqual(len(problems), 2, problems)
        self.assertIn("is not built, yet", problems[0])
        self.assertIn("no logged call shows its refusal", problems[1])
        early = run([*GOOD, step("world open w1")])["problems"]
        self.assertEqual(len(early), 1)
        self.assertRegex(early[0], r"^world\.open \(plan §40\.1\) is not built, yet `\w+ world open w1` succeeded")

    def test_a_usage_error_is_not_a_refusal(self):
        problems = run([*GOOD[:4], step("world open", 2)])["problems"]
        self.assertEqual(len(problems), 1)
        self.assertIn("no logged call shows its refusal", problems[0])

    def test_a_stale_command_that_succeeds_is_reported(self):
        problems = run([*GOOD, step("check-up now")])["problems"]
        self.assertEqual(len(problems), 1, problems)
        self.assertRegex(problems[0], r"^`\w+ check-up now` succeeded under no registered verb$")
        self.assertEqual(run([*GOOD, step("bundle .", program="fwaste-verify")])["problems"], [])

    def test_an_empty_or_damaged_log_is_no_census(self):
        for lines, why in [(["no steps here"], "no ADR-VER-04 steps"), ([GOOD[0][:-9]], "malformed")]:
            with self.assertRaisesRegex(ValueError, why):
                run(lines)
        with self.assertRaisesRegex(ValueError, "built but not registered"):
            run(GOOD, BUILT | {"gone"})

    def test_the_checked_in_table_matches_the_register(self):
        verbs = census.registered()
        self.assertEqual(census.built(), {v["id"] for v in verbs if v["milestone"] == "M0"})


if __name__ == "__main__":
    unittest.main()
