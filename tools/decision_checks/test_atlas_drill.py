"""Synthetic controls for BD-241. Source and Chrome verification run only in the private exercise."""
import importlib.util
import json
import os
import subprocess
import sys
import unittest
from copy import deepcopy
from hashlib import sha256
from pathlib import Path

HERE = Path(__file__).resolve().parents[2] / "tests/e2e/bd-241"
# Other suites have their own replay.py. Never import a different bead's entry point.
spec = importlib.util.spec_from_file_location("atlas_replay", HERE / "replay.py")
drill = importlib.util.module_from_spec(spec)
spec.loader.exec_module(drill)
from rehearse import compare, payload, producer_failure, tested_candidate


def editions():
    def study(i):
        return {"pin": f"{i:064x}", "known_from": "2026-12-19T00:00:00Z", "export_authorized": False}

    base = {"views": {f"source-{i}": study(i) for i in range(14)}, "selection": "a" * 64}
    old = deepcopy(base)
    old.update(selection="b" * 64, files={})
    for i, name in enumerate(("capacity", "intake"), start=14):
        old["views"][name] = dict(study(i), model="c" * 64)
        old["files"][name + ".html"] = "d" * 64
    new = deepcopy(old)
    new["selection"] = "e" * 64
    for name in ("capacity", "intake"):
        new["views"][name]["model"] = "f" * 64
        new["files"][name + ".html"] = "1" * 64
    return base, old, new


class Pairing(unittest.TestCase):
    def test_distinguish_study_inputs_from_renderer_and_selection(self):
        base, old, new = editions()
        expected = {key: view["pin"] for key, view in old["views"].items()}
        self.assertEqual(compare(base, old, new), expected)
        for key in expected:
            for field, value in (("pin", "9" * 64),
                                 ("known_from", "2026-12-20T00:00:00Z"), ("export_authorized", 0)):
                changed = deepcopy(new)
                changed["views"][key][field] = value
                with self.subTest(view=key, field=field), self.assertRaises(payload.Refusal) as caught:
                    compare(base, old, changed)
                self.assertEqual((caught.exception.code, caught.exception.status), (531, 8))

    def test_both_readers_must_reproduce_the_same_parent(self):
        base, old, new = editions()
        for key in base["views"]:
            earlier = deepcopy(base)
            earlier["views"][key]["pin"] = "f" * 64
            with self.subTest(view=key), self.assertRaises(payload.Refusal):
                compare(earlier, old, new)
        for slot in (base, old):
            with self.assertRaises(payload.Refusal):
                compare(base, old, dict(new, selection=slot["selection"]))
        for key in new["views"]:
            missing = deepcopy(new)
            missing["views"].pop(key)
            with self.subTest(missing=key), self.assertRaises(payload.Refusal):
                compare(base, old, missing)

    def test_both_models_and_both_pages_must_change(self):
        base, old, new = editions()
        for key in ("capacity", "intake"):
            stale = deepcopy(new)
            stale["views"][key] = old["views"][key]
            with self.assertRaises(payload.Refusal):
                compare(base, old, stale)
            stale = deepcopy(new)
            stale["files"][key + ".html"] = old["files"][key + ".html"]
            with self.assertRaises(payload.Refusal):
                compare(base, old, stale)


class RecoveryTranscript(unittest.TestCase):
    def test_retain_the_producer_failure_and_never_treat_a_missing_payload_as_a_view(self):
        why = "Texas review search exceeded its bound. No new comparison is available."
        remedy = "Keep the existing queue and retry the same cut when resources permit."
        raw = json.dumps({"refusals": [{"code": "FWASTE-REF-531", "why": why}],
                          "next_actions": [{"kind": "human", "argv": [], "why": remedy}]}).encode()
        refusal = producer_failure(8, raw)
        self.assertEqual((refusal.status, refusal.code, str(refusal), refusal.remedy), (8, 531, why, remedy))
        for status, body in [(5, raw), (8, b""), (8, b"{}"), (8, b"null"), (8, b"[]")]:
            stop = producer_failure(status, body)
            self.assertEqual((stop.status, stop.code, stop.remedy), (8, 531, drill.reader.RETRY))

    def test_only_the_exact_private_candidate_audit_can_precede_installation(self):
        release = "a" * 64
        report = {"edition": "CANDIDATE", "release": release, "decision_grade": False, "export_authorized": False}
        raw = json.dumps(report).encode()
        digest = "sha256:" + sha256(raw).hexdigest()
        tested_candidate(raw, digest, release)
        with self.assertRaises(payload.Refusal):
            tested_candidate(raw + b" ", digest, release)
        for change in ({"edition": "CURRENT"}, {"release": "b" * 64},
                       {"export_authorized": True}, {"decision_grade": 0}):
            body = json.dumps({**report, **change}).encode()
            with self.subTest(change=change), self.assertRaises(payload.Refusal):
                tested_candidate(body, "sha256:" + sha256(body).hexdigest(), release)

    def test_refuse_unapproved_or_ambiguous_pins_before_accessing_private_data(self):
        env = {k: v for k, v in os.environ.items() if not k.startswith("FWASTE_")}
        for args, status, code in [
            ({}, 5, "253"),
            ({"BASE": "latest"}, 8, "531"),
            ({"BASE": "0" * 64, "OLD_RELEASE": "1" * 64, "NEW_RELEASE": "2" * 64,
              "OLD_READER": "HEAD"}, 8, "531"),
            ({"BASE": "0" * 64, "OLD_RELEASE": "1" * 64, "NEW_RELEASE": "2" * 64,
              "OLD_READER": "a" * 40, "NEW_READER": "a" * 40}, 8, "531"),
            ({"BASE": "0" * 64, "OLD_RELEASE": "1" * 64, "NEW_RELEASE": "2" * 64,
              "OLD_READER": "a" * 40, "NEW_READER": "b" * 40, "SOURCE": "relative"}, 8, "531"),
        ]:
            with self.subTest(fields=sorted(args)):
                values = {"FWASTE_ATLAS_" + k: v for k, v in args.items()}
                process = subprocess.run([sys.executable, "-I", "-B", "-S", str(HERE / "replay.py")],
                                         env=env | values, timeout=30, check=False, capture_output=True, text=True)
                self.assertEqual(process.returncode, status, process.stderr)
                self.assertEqual(process.stdout, "")
                self.assertIn("FWASTE-REF-" + code, process.stderr)
                self.assertNotIn("Private atlas exercise", process.stderr)
                self.assertNotIn("Traceback", process.stderr)

    def test_wrong_refusal_or_remedy_never_counts_as_recovery(self):
        plan = drill.registration()
        self.assertEqual(plan["id"], "e2e:bd-241")
        self.assertEqual([s["step"] for s in plan["steps"]], [
            "rebuild", "CANDIDATE", "switch", "CURRENT", "reject-confirmation", "changed-link",
            "changed-input", "old-on-new", "new-on-old", "restore",
        ])
        self.assertEqual([s["refusal_codes"] for s in plan["steps"] if s["exit_code"]],
                         [[f"FWASTE-REF-{n}"] for n in (530, 531, 530, 531, 531)])
        for item in plan["steps"]:
            settings = dict(item)
            settings.pop("verb")
            digest = "sha256:" + "8" * 64
            row = dict(settings, log="ADR-VER-04", run_id="synthetic", duration_ms=1,
                       gate="GATE-TWIN-06", envelope_digest=digest)
            self.assertEqual(drill.check(json.dumps(row), "synthetic", item), digest)
            for field, value in (("command", "echo"), ("exit_code", 7), ("run_id", "earlier"),
                                 ("step", "other"), ("envelope_digest", "sha256:bad"),
                                 ("refusal_codes", ["FWASTE-REF-253"]), ("next_actions", ["retry"])):
                with self.subTest(step=item["step"], field=field), self.assertRaises(payload.Refusal):
                    drill.check(json.dumps(dict(row, **{field: value})), "synthetic", item)

    def test_private_inputs_never_enter_commands_or_registration(self):
        plan = drill.registration()
        self.assertEqual(plan["inputs"], [
            "tests/e2e/bd-241/replay.py", "tests/e2e/bd-241/rehearse.py", "tests/e2e/bd-241/audit.py",
            "tests/e2e/bd-231/capacity_audit.py", "tests/e2e/bd-231/capacity_browser.py",
            "tests/e2e/bd-231/capacity_parity.py", "tests/e2e/bd-231/capacity_trucks.py",
            "tests/e2e/bd-231/intake_sources.py", "tests/e2e/bd-231/truck_ledger.py",
            "tests/e2e/harness.py", "tests/e2e/step_log.py", "tools/decision_checks/atlas_reader.py",
            "tools/decision_checks/atlas_release.py", "tools/decision_checks/e124.py",
            "tools/week1_capture/payload.py", "registries/refusals.toml",
        ])
        for name in plan["inputs"]:
            source = HERE.parents[2] / name
            self.assertTrue(source.is_file())
            self.assertEqual(source.resolve(strict=True), source)
        proposal = json.dumps(plan)
        self.assertNotIn(str(Path.home()), proposal)
        self.assertNotIn("data/atlas", proposal)
        self.assertNotRegex(proposal, r"[a-f0-9]{40}")


if __name__ == "__main__":
    unittest.main()
