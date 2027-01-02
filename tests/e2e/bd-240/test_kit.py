"""Checks for the second builder. All inputs here are deliberately synthetic."""
import json
import os
import subprocess
import sys
import unittest
from hashlib import sha256
from pathlib import Path
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from kit import DECISION, MACHINE, Kit, SelectionError, inventory
from rebuild import REPO, git, public_source, read_report, suite_counts


def sha(data):
    return sha256(data).hexdigest()


def rows(aerials=9767):
    names = [*DECISION, *MACHINE]
    names.extend(f"illustrated/aerial/{i}.ground" for i in range(aerials))
    names.extend(f"illustrated/media/share/plan/{i}.jpg" for i in range(74))
    return [f"{sha(name.encode())}  {name}\n".encode() for name in names]


class Selection(unittest.TestCase):
    def test_full_checkout_keeps_research_out_and_rejects_local_inputs(self):
        parent = Path(os.environ.get("CARGO_TARGET_TMPDIR", REPO / "target/tmp"))
        parent.mkdir(parents=True, exist_ok=True)
        with TemporaryDirectory(dir=parent) as tmp:
            base = Path(tmp).resolve()
            repo, work = base / "full", base / "build"
            repo.mkdir()
            work.mkdir()
            git("init", "--initial-branch=main", cwd=repo)
            for rel in ("web/package.json", ".mor/repro/record.csv", "tests/e2e/bd-240/run.sh",
                        "README.md", "docs/us-waste-twin.md"):
                file = repo / rel
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_text(rel)
            (repo / ".gitignore").write_text("*.local\n")
            git("add", ".gitignore", ".mor", "web", "tests", "README.md", "docs", cwd=repo)
            git("-c", "user.name=Test", "-c", "user.email=test@example.invalid", "commit", "-m", "Inputs", cwd=repo)
            revision = git("rev-parse", "HEAD", cwd=repo).decode("ascii")
            source, selected = public_source(repo, work)
            self.assertEqual(selected, revision)
            self.assertEqual(git("rev-parse", "HEAD", cwd=source).decode("ascii"), revision)
            self.assertEqual((source / "web/package.json").read_text(), "web/package.json")
            self.assertTrue((source / "tests/e2e/bd-240/run.sh").is_file())
            self.assertEqual((source / "docs/us-waste-twin.md").read_bytes(),
                             (repo / "docs/us-waste-twin.md").read_bytes())
            self.assertFalse((source / ".mor").exists())
            self.assertTrue((repo / ".mor/repro/record.csv").is_file())
            self.assertFalse(git("status", "--porcelain", cwd=repo))
            with self.assertRaisesRegex(SelectionError, "new build directory"):
                public_source(repo, work)
            for name in (".mor/unreviewed.local", "web/package.json", "data/private"):
                with self.subTest(name=name):
                    other = base / ("dirty-" + Path(name).name)
                    git("clone", "--local", "--no-hardlinks", str(repo), str(other), cwd=base)
                    extra = other / name
                    extra.parent.mkdir(parents=True, exist_ok=True)
                    extra.write_text("synthetic")
                    failed = base / extra.name
                    failed.mkdir()
                    with self.assertRaises(SelectionError) as caught:
                        public_source(other, failed)
                    self.assertNotIn(name, str(caught.exception))
                    self.assertFalse((failed / "source").exists())

    def test_ambiguous_or_invalid_records_do_not_disclose_the_bad_key(self):
        for raw in (b'{"a":{"private":0,"private":1}}', b'{"private":}', b'\xffprivate'):
            with self.assertRaises(SelectionError) as caught:
                read_report(raw)
            self.assertNotIn("private", str(caught.exception))

    def test_engine_mismatch_and_incomplete_kit_stop_before_checkout(self):
        manifest = rows()
        images = [[f"{i}.ground", sha(f"illustrated/aerial/{i}.ground".encode())] for i in range(9767)]
        pin = sha(json.dumps(sorted(images), separators=(",", ":")).encode())
        with TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            work = root / "site-check.test"
            work.mkdir()
            kit = root / "kit"
            for name in DECISION + MACHINE:
                (kit / name).parent.mkdir(parents=True, exist_ok=True)
                (kit / name).write_bytes(name.encode())
            for defect, cause in (
                ("decision", "Crossed decision pair."),
                ("script", "Crossed machine pair."),
                ("module", "Crossed machine pair."),
                ("revision", "Missing decision revision or build digest."),
                ("inputs", "Missing decision revision or build digest."),
                ("missing-image", "missing public build input or tool"),
            ):
                with self.subTest(defect=defect):
                    source = dict(engine=dict(file="engine.wasm", sha256=sha(DECISION[1].encode())),
                                  revision="a" * 40, build=dict(inputs="b" * 64))
                    files = {Path(n).name: sha(n.encode()) for n in MACHINE[1:]}
                    if defect == "decision":
                        source["engine"]["sha256"] = files["landfill.wasm"]
                    elif defect == "script":
                        files["landfill.js"] = files["landfill.wasm"]
                    elif defect == "module":
                        files["landfill.wasm"] = source["engine"]["sha256"]
                    elif defect == "revision":
                        source["revision"] = "private"
                    elif defect == "inputs":
                        source["build"]["inputs"] = "private"
                    for index, record in ((0, source), (2, dict(files=files))):
                        name = (DECISION + MACHINE)[index]
                        raw = json.dumps(record).encode()
                        (kit / name).write_bytes(raw)
                        manifest[index] = f"{sha(raw)}  {name}\n".encode()
                    selected = b"".join(manifest)
                    (kit / "MANIFEST.sha256").write_bytes(selected)
                    result = subprocess.run(
                        [sys.executable, "-I", "-B", "-S", str(REPO / "tests/e2e/bd-240/rebuild.py"), "inputs"],
                        env=dict(PATH=os.environ["PATH"], FWASTE_SITE_KIT=str(kit), FWASTE_RELEASE="1",
                                 FWASTE_SITE_WORK=str(work), FWASTE_SITE_MANIFEST_SHA256=sha(selected),
                                 FWASTE_AERIAL_SHA256=pin),
                        cwd=root, timeout=60, capture_output=True, check=False,
                    )
                    missing = defect == "missing-image"
                    self.assertEqual(result.returncode, 5 if missing else 8, result.stderr)
                    self.assertEqual(result.stderr, b"")
                    self.assertNotIn(b"private", result.stdout)
                    env = read_report(result.stdout)
                    # Step digests cover the original bytes, including the order of the flags.
                    self.assertEqual(result.stdout, (json.dumps(env, sort_keys=True) + "\n").encode())
                    self.assertIsNone(env["result"])
                    self.assertEqual(env["refusals"][0]["cause"], cause)
                    self.assertEqual(env["refusals"][0]["code"], "FWASTE-REF-253" if missing else "FWASTE-REF-531")
                    self.assertEqual(env["refusals"][0]["next"], env["next_actions"][0])
                    self.assertFalse(list(work.iterdir()))

    def test_current_suite_requires_its_full_count_and_the_named_skip(self):
        files = {b"src/a.test.ts", b"src/models/b.test.ts"}
        skip = b"(skip) the model stands where FrankenSim's machine puts it\n"
        passed = [f"(pass) example {i} [{i}.01ms]\n".encode() for i in range(440)]
        summary = b" 440 pass\n 1 skip\n 0 fail\n"
        end = b"Ran 441 tests across 2 files. [19.55s]\n"
        first, second = [path + b":\n" for path in sorted(files)]
        heading = b"1 tests skipped:\n"
        footer = b"\n" + heading + skip + b"\n" + summary + b" 1000 expect() calls\n" + end
        left = first + passed[0]
        right = second + b"".join(passed[1:]) + skip
        raw = left + right + footer
        self.assertEqual(suite_counts(raw, files), {"pass": 440, "skip": 1, "fail": 0})
        # Bun can visit the files in either order. A nested test's own output is not a result.
        other_order = right + first + b"model diagnostic\n" + passed[0] + footer
        self.assertEqual(suite_counts(other_order, files), {"pass": 440, "skip": 1, "fail": 0})
        shorter = raw.replace(passed[-1], b"").replace(b"440 pass", b"439 pass").replace(b"Ran 441", b"Ran 440")
        cases = {
            "shorter run": shorter,
            "repeated count": raw.replace(summary, summary + b" 440 pass\n"),
            "reported failure": raw.replace(b"0 fail", b"1 fail"),
            "oversized count": raw.replace(b"440 pass", b"9" * 5000 + b" pass"),
            "different skip": raw.replace(skip, b"(skip) unrelated\n", 1),
            "missing skips": raw.replace(skip, b""),
            "longer skip": raw.replace(skip, skip[:-1] + b" extra\n"),
            "extra skip": raw.replace(skip, skip * 2, 1),
            "missing skip": raw.replace(skip, b"", 1),
            "missing pass": raw.replace(passed[0], b""),
            "empty name": raw.replace(passed[0], b"(pass) \n"),
            "repeated test": raw.replace(passed[1], b"(pass) example 0 [0.02ms]\n"),
            "repeated slow test": raw.replace(passed[1], b"(pass) example 0 [1.2s]\n"),
            "padded repeat": raw.replace(passed[1], b"(pass) example 0  [0.15ms]\n"),
            "padding after timing": raw.replace(passed[1], b"(pass) example 0 [0.25ms] \n"),
            "orphan result": raw.replace(first + passed[0], passed[0] + first),
            "empty file": raw.replace(first + passed[0] + second, first + second + passed[0]),
            "empty last file": left + right.removeprefix(second) + second + footer,
            "pass in totals": raw.replace(passed[1], b"").replace(summary, passed[1] + summary),
            "skip only in totals": raw.replace(skip, b"", 1).replace(summary, skip + summary),
            "skip only in tests": left + right + skip + footer.replace(skip, b""),
            "no skip heading": raw.replace(heading, b""),
            "repeated skip heading": raw.replace(heading, heading * 2),
            "failure before totals": raw.replace(end, b"(fail) example\n" + end),
            "missing file": raw.replace(first, b""),
            "repeated file": raw.replace(first, second),
            "other file": raw.replace(first, b"src/other.test.ts:\n"),
            "missing totals": raw.replace(end, b""),
            "truncated totals": raw[:-2],
            "extra totals": raw + end,
            "different test count": raw.replace(b"Ran 441", b"Ran 440"),
            "different file count": raw.replace(b"across 2", b"across 3"),
            "failure after totals": raw + b"(fail) example\n",
        }
        for case, changed in cases.items():
            with self.subTest(case=case), self.assertRaises(SelectionError):
                suite_counts(changed, files)

    def test_missing_release_is_logged_before_any_installation(self):
        with TemporaryDirectory() as tmp:
            scratch = Path(tmp).resolve()
            env = {"PATH": os.environ["PATH"], "TMPDIR": str(scratch), "FWASTE_E2E_RUN_ID": "no-public-input"}
            result = subprocess.run(
                ["bash", str(Path(__file__).resolve().parent / "run.sh")], cwd=scratch, env=env,
                capture_output=True, timeout=60, check=False,
            )
            self.assertEqual(result.returncode, 8, result.stderr)
            self.assertNotIn(str(scratch), result.stderr.decode())
            row = json.loads(result.stdout)
            self.assertEqual((row["run_id"], row["step"], row["exit_code"]), ("no-public-input", "inputs", 5))
            self.assertEqual(row["refusal_codes"], ["FWASTE-REF-253"])
            self.assertIn("release kit", row["next_actions"][0]["why"])
            (work,) = scratch.glob("site-check.*")
            self.assertEqual({p.name for p in work.iterdir()}, {"outputs"})
            (capture,) = (work / "outputs").iterdir()
            self.assertEqual(capture.name, sha(b"inputs"))
            data = capture.read_bytes()
            self.assertTrue(data.startswith(result.stdout))
            original = data[len(result.stdout):]
            self.assertEqual("sha256:" + sha(original), row["envelope_digest"])
            self.assertIsNone(json.loads(original)["result"])

    def test_aerial_names_keep_the_public_identifiers_and_their_case(self):
        chosen = rows()
        names = ("1002471.trees", "L1.ground", "D113300.webp", "T1004874.ground", "RARD006354161.webp",
                 "nation.json", "nation.ground", "nation.webp", "nation-small.webp",
                 "flown-before.ground", "flown-after.ground", "flown.webp", "flown.trees")
        for i, name in enumerate(names, len(DECISION) + len(MACHINE)):
            path = f"illustrated/aerial/{name}"
            chosen[i] = f"{sha(path.encode())}  {path}\n".encode()
        raw = b"".join(chosen)
        files = inventory(raw, sha(raw))
        for name in names:
            self.assertIn(f"illustrated/aerial/{name}", files)
        for other in (b"l1.ground", b"LA.ground", b"T.ground", b"R.ground", b"Ra2.ground",
                      b"X1.ground", b"other.ground", b"L1.json", b"L1.WEBP", b"nation.trees"):
            changed = raw.replace(b"/L1.ground", b"/" + other)
            self.assertNotEqual(changed, raw)
            with self.assertRaises(SelectionError):
                inventory(changed, sha(changed))

    def test_reject_unknown_repeated_and_partial_names_even_under_a_new_pin(self):
        chosen = rows()
        self.assertEqual(len(inventory(b"".join(chosen), sha(b"".join(chosen)))), 9846)
        for wrong in (chosen[1:], chosen[:-1], chosen[:5], chosen + chosen[:1], rows(1464), rows(1846), rows(9766), rows(9768), rows(9852), rows(9868)):
            raw = b"".join(wrong)
            with self.assertRaises(ValueError):
                inventory(raw, sha(raw))
        for name in ("../unlisted", "/tmp/unlisted", "illustrated/aerial/../unlisted.webp",
                     "illustrated/aerial/UNLISTED.json", "illustrated/media/share/plan/a.js", "decision/script"):
            raw = b"".join(chosen + [sha(b"x").encode() + b"  " + name.encode() + b"\n"])
            with self.assertRaisesRegex(ValueError, "^(Invalid release manifest row|Unrecognized release input).$"):
                inventory(raw, sha(raw))

    def test_aerial_selection_ignores_row_order_but_binds_names_and_digests(self):
        names = sorted(f"{i}.ground" for i in range(9767))
        pairs = [[name, sha(f"illustrated/aerial/{name}".encode())] for name in names]
        pin = sha(json.dumps(pairs, separators=(",", ":")).encode())
        original = b"".join(reversed(rows()))
        with TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            manifest = root / "MANIFEST.sha256"
            manifest.write_bytes(original)
            kit = Kit(root, sha(original))
            kit.check_aerial(pin)
            with self.assertRaisesRegex(SelectionError, "Different aerial selection"):
                kit.check_aerial(sha(original))
            for changed in (original.replace(b"/10.ground", b"/L10.ground"),
                            original.replace(pairs[0][1].encode(), sha(b"new").encode())):
                self.assertNotEqual(changed, original)
                manifest.write_bytes(changed)
                with self.assertRaisesRegex(SelectionError, "Different aerial selection"):
                    Kit(root, sha(changed)).check_aerial(pin)

    def test_the_manifest_cannot_select_itself(self):
        raw = b"".join(rows())
        changed = raw.replace(sha(DECISION[0].encode()).encode(), sha(b"replacement").encode())
        self.assertNotEqual(changed, raw)
        with self.assertRaisesRegex(ValueError, "selection"):
            inventory(changed, sha(raw))
        with self.assertRaisesRegex(ValueError, "selection"):
            inventory(b"\xff", sha(raw))

    def test_missing_files_links_and_late_substitution_withhold_new_output(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            raw = b"".join(rows())
            (root / "MANIFEST.sha256").write_bytes(raw)
            kit = Kit(root, sha(raw))
            name = DECISION[0]
            file = root / name
            file.parent.mkdir()
            file.write_bytes(name.encode())
            kit.stage(name, root / "original")
            self.assertEqual((root / "original").read_bytes(), name.encode())
            with self.assertRaises(FileExistsError):
                kit.stage(name, root / "original")
            file.write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "changed"):
                kit.stage(name, root / "late")
            self.assertFalse((root / "late").exists())
            with self.assertRaises(FileNotFoundError):
                kit.read(DECISION[1])
            (root / DECISION[1]).symlink_to(root / "original")
            with self.assertRaises(OSError):
                kit.read(DECISION[1])
            (root / "machine").symlink_to(file.parent, target_is_directory=True)
            (file.parent / "landfill.js").write_bytes(MACHINE[1].encode())
            with self.assertRaises(OSError):
                kit.read(MACHINE[1])


if __name__ == "__main__":
    unittest.main()
