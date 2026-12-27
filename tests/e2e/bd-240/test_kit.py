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
from rebuild import REPO, git, public_source, read_report


def sha(data):
    return sha256(data).hexdigest()


def rows(aerials=1846):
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

    def test_reject_unknown_repeated_and_partial_names_even_under_a_new_pin(self):
        chosen = rows()
        self.assertEqual(len(inventory(b"".join(chosen), sha(b"".join(chosen)))), 1925)
        for wrong in (chosen[1:], chosen[:-1], chosen[:5], chosen + chosen[:1], rows(1464), rows(1845), rows(1847)):
            raw = b"".join(wrong)
            with self.assertRaises(ValueError):
                inventory(raw, sha(raw))
        for name in ("../unlisted", "/tmp/unlisted", "illustrated/aerial/../unlisted.webp",
                     "illustrated/aerial/UNLISTED.json", "illustrated/media/share/plan/a.js", "decision/script"):
            raw = b"".join(chosen + [sha(b"x").encode() + b"  " + name.encode() + b"\n"])
            with self.assertRaisesRegex(ValueError, "^(Invalid release manifest row|Unrecognized release input).$"):
                inventory(raw, sha(raw))

    def test_aerial_selection_ignores_row_order_but_binds_names_and_digests(self):
        names = sorted(f"{i}.ground" for i in range(1846))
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
            for changed in (original.replace(b"/10.ground", b"/other.ground"),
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
