"""Exercise the local edition switch with synthetic, source-separated inventories."""
import base64
import sys
import tempfile
import unittest
from hmac import compare_digest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import atlas_reader as reader
import atlas_release as release
import capacity
from atlas_release import assets, canonical, payload

CUT = "2026-12-19T00:00:00Z"
LATER = "2026-12-20T00:00:00Z"


def fixture(name, cut=CUT):
    state = name == "massachusetts"
    docs = {"states", "counties", "ma-master", "ma-shapes", "ma-mrf"} if state else {"states", "counties"}
    rows = []
    for key in sorted(release.SOURCES[name]):
        doc = "ma-master" if state else "states"
        row = assets.src.record(key+":test", "Synthetic", "MA", ["handling"], doc, 2)
        rows.append(dict(row, map_county=None, links=[]))
    summary = dict(us=assets.coverage(rows))
    if not state:
        summary.update(receiving={"2023": dict(methods={}), "2025": dict(methods={})},
                       power={str(y): {} for y in (2023, 2024, 2025)})
    return dict(format=assets.FORMAT, scope=release.VIEWS[name], isolated=state, known_from=cut,
                bootstrap_report=payload.REPORT, base_pin="a"*64, capture_pin="b"*64, records=rows,
                counties={}, sources={k: dict(captured_at=CUT) for k in docs}, summary=summary, **assets.CLAIMS)


class Editions(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.path = Path(scratch.name)
        self.root = self.path / "atlas"
        self.inputs = {k: self.save(fixture(k)) for k in release.VIEWS}

    def save(self, inventory):
        raw = canonical(inventory)
        pin = release.digest(raw)
        path = self.path / pin
        assets.private(path, raw)
        return path, pin

    def test_one_pointer_two_separate_views_and_idempotent_replay(self):
        first = release.publish(self.root, self.inputs, CUT)
        self.assertEqual(release.publish(self.root, self.inputs, CUT), first)
        self.assertEqual(release.verify(self.root, first["release"]), first)
        self.assertEqual(len(list((self.root / "releases").iterdir())), 1)
        folder = self.root / "current"
        self.assertTrue(folder.is_symlink())
        self.assertIn(b"massachusetts.html", (folder / "index.html").read_bytes())
        self.assertIn(b'"released":true', (folder / "national.html").read_bytes())
        self.assertNotIn(b"ma:test", (folder / "national.html").read_bytes())
        self.assertNotIn(b"eia:test", (folder / "massachusetts.html").read_bytes())
        self.assertFalse(any(p.stat().st_mode & 0o077 for p in folder.iterdir()))
        with self.assertRaises(payload.Refusal):
            release.verify(self.root, "0"*64)

    def test_visible_edition_requires_the_supported_path_and_not_a_parent_named_current(self):
        self.assertEqual(release.edition_label("data/atlas/current/index.html"), "CURRENT")
        self.assertEqual(release.edition_label(self.root / "current/index.html"), "CANDIDATE")
        self.assertEqual(release.edition_label("data/atlas/archive/current/index.html"), "CANDIDATE")
        self.assertEqual(release.edition_label("current/releases/old/national.html"), "SNAPSHOT")
        self.assertEqual(release.edition_label("data/atlas/releases/old/index.html"), "SNAPSHOT")

    def test_reader_large_git_batch_preserves_order_and_duplicate_blobs(self):
        # Both the request and response exceed ordinary pipe capacity. Read
        # the reference blobs individually from the same committed tree.
        revision = reader.git("rev-parse", "--verify", "HEAD^{commit}").decode().strip()
        ids, expected = [], []
        for name in ("atlas_watch.py", "mirror_wire.py"):
            oid = reader.git("rev-parse", "--verify", f"{revision}:tools/decision_checks/{name}").strip()
            raw = reader.git("cat-file", "blob", oid.decode())
            ids.append(oid)
            expected.append(oid + b" blob %d\n" % len(raw) + raw + b"\n")
        self.assertNotEqual(ids[0], ids[1])
        self.assertEqual(reader.read_blobs(ids * 2048), b"".join(expected) * 2048)

    def test_reopen_uses_the_selected_commit_and_a_digest_specific_entry(self):
        workspace = self.path / "saved project"
        root = workspace / "data/atlas"
        original = release.publish(root, self.inputs, CUT)
        saved = workspace / "saved receipt"
        assets.private(saved, canonical(original))
        pin = original["release"]
        release.confirm(workspace, saved, pin)
        # No module from the data directory may take part in verification.
        assets.private(root / "atlas_release.py", b"not a reader")
        revision = reader.git("rev-parse", "--verify", "HEAD^{commit}").decode().strip()
        opened = reader.reopen(workspace, revision, pin)
        entry = root / "releases" / pin / "index.html"
        self.assertEqual(opened["url"], entry.resolve().as_uri())
        self.assertEqual(opened["edition"], "SNAPSHOT")
        self.assertEqual(opened["reader"], revision)
        self.assertIs(opened["export_authorized"], False)
        self.assertEqual(opened["views"], {k: v["pin"] for k, v in original["views"].items()})
        self.assertEqual(release.current(root), pin)
        self.assertEqual((root / "installed.receipt").read_bytes(), saved.read_bytes())

        newer = dict(self.inputs, national=self.save(fixture("national", LATER)))
        selected = release.publish(root, newer, LATER)
        with self.assertRaises(payload.Refusal) as mismatch:
            reader.reopen(workspace, revision, pin)
        self.assertEqual(mismatch.exception.code, 530)
        # An explicit historical receipt permits only its own snapshot.
        prior = reader.reopen(workspace, revision, pin, saved)
        self.assertEqual(prior["url"], opened["url"])
        self.assertEqual(prior["views"], opened["views"])
        self.assertNotEqual(prior["reader_directory"], opened["reader_directory"])
        self.assertEqual(release.current(root), selected["release"])
        for bad in ["HEAD", revision[:8], str(workspace), revision + "\n", "a" * 39 + "z"]:
            with self.assertRaises(payload.Refusal) as invalid:
                reader.reopen(workspace, bad, pin, saved)
            self.assertEqual(invalid.exception.code, 531)
        with self.assertRaises(payload.Refusal) as changed:
            reader.reopen(workspace, revision, selected["release"], saved)
        self.assertEqual(changed.exception.code, 530)
        retained = entry.parent / "national.html"
        retained.write_bytes(retained.read_bytes() + b" ")
        with self.assertRaises(payload.Refusal):
            reader.reopen(workspace, revision, pin, saved)
        self.assertEqual(release.verify(root), selected)

    def test_read_through_use_detects_round_trip_switch_and_receipt_replacement(self):
        root = self.path / "data/atlas"
        saved = self.path / "confirmed"
        original = release.publish(root, self.inputs, CUT)
        pin = original["release"]
        assets.private(saved, canonical(original))
        release.confirm(self.path, saved, pin)
        newer = release.publish(root, dict(self.inputs, national=self.save(fixture("national", LATER))), LATER)
        release.select_release(root, pin)
        with self.assertRaises(payload.Refusal) as changed:
            with reader.reading(self.path, None, current=True):
                release.verify(root, pin)
                release.select_release(root, newer["release"])
                release.select_release(root, pin)
        self.assertEqual(changed.exception.code, 530)
        # The receipt is unchanged byte for byte. Its replacement still
        # breaks the continuity of the reviewed installation.
        with self.assertRaises(payload.Refusal) as changed:
            with reader.reading(self.path, None, current=True):
                copy = self.path / "replacement receipt"
                assets.private(copy, saved.read_bytes())
                copy.replace(root / "installed.receipt")
        self.assertEqual(changed.exception.code, 530)
        with reader.reading(self.path, saved, current=False, expected=pin):
            release.select_release(root, newer["release"])
        self.assertEqual(release.current(root), newer["release"])

    def test_retained_question_never_falls_back_to_another_edition_or_raw_inputs(self):
        root = self.path / "data/atlas"
        original = release.publish(root, self.inputs, CUT)
        saved = self.path / "confirmed"
        assets.private(saved, canonical(original))
        pin = original["release"]
        release.confirm(self.path, saved, pin)
        # A published inventory alone is a valid edition. It has no capacity
        # studies. A module beside the data cannot supply the missing evidence.
        assets.private(root / "capacity.py", b"raise RuntimeError('untrusted module')")
        revision = reader.git("rev-parse", "--verify", "HEAD^{commit}").decode().strip()
        pair = ["--reader", revision, "--expect", pin]
        for flags in ([], pair, [*pair, "--receipt", str(saved)]):
            with self.subTest(flags=flags), self.assertRaisesRegex(payload.Refusal, "capacity studies missing") as err:
                capacity.run(capacity.options([*flags, "check"]), self.path)
            self.assertEqual((err.exception.code, err.exception.status), (531, 8))
        for flags in (pair[:2], pair[2:], [*pair, "--replay"]):
            with self.subTest(flags=flags), self.assertRaises(payload.Refusal) as err:
                capacity.run(capacity.options([*flags, "check"]), self.path)
            self.assertIn("--reader and --expect", err.exception.remedy)
        with self.assertRaises(payload.Refusal) as err:
            capacity.run(capacity.options(["--reader", revision, "--expect", "b" * 64, "check"]), self.path)
        self.assertEqual(err.exception.code, 530)
        self.assertEqual(release.current(root), pin)

    def test_retained_question_carries_typed_arguments_and_exact_task_bytes_without_paths(self):
        pair = ["--reader", "a" * 40, "--expect", "b" * 64, "--receipt", str(self.path / "saved")]
        names = [self.path / name for name in ("saved queue", "unfiltered report")]
        rows = ['["tâche"]\r\n', ' {"number":"1.00"}\n']
        for name, text in zip(names, rows, strict=True):
            assets.private(name, text.encode())
        review = [*pair, "review", "1002514", "1006465"]
        request = capacity.retained_request(capacity.options([
            *review, "--queue", str(names[0]), "--report", str(names[1]),
        ]))
        self.assertEqual(request, {"options": {"action": "review", "ids": review[-2:]}, "tasks": rows})
        for flag in ("--queue", "--report"):
            with self.assertRaisesRegex(payload.Refusal, "supply both"):
                capacity.retained_request(capacity.options([*review, flag, str(names[0])]))
        shifts = capacity.options([*pair, "shifts", "1002514", "--exclude", "1006465", "--day", "2", "--ledger"])
        request = capacity.retained_request(shifts)
        self.assertIsNone(request["tasks"])
        self.assertEqual(request["options"]["exclude"], ["1006465"])
        self.assertIs(request["options"]["ledger"], True)
        self.assertEqual(request["options"]["day"], 2)
        self.assertFalse({"receipt", "reader", "expect", "replay"} & request["options"].keys())

    def test_snapshot_changed_after_inspection_detects_even_identical_replacement(self):
        info = release.publish(self.root, self.inputs, CUT)
        pin = info["release"]
        before = release.snapshot_state(self.root, pin)
        release.inspect(self.root, pin)
        path = self.root / "releases" / pin / "index.html"
        same = self.path / "replacement"
        assets.private(same, path.read_bytes())
        path.rename(self.path / "kept-original")
        same.rename(path)
        with self.assertRaises(payload.Refusal) as error:
            release.unchanged(self.root, pin, before)
        self.assertEqual(error.exception.code, 530)
        self.assertEqual(release.verify(self.root), info)

    def test_install_rechecks_the_expected_selection_after_preparation(self):
        original = release.publish(self.root, self.inputs, CUT)
        later = dict(self.inputs, national=self.save(fixture("national", LATER)))
        next_files, manifest = release.package(later, LATER)
        third = dict(self.inputs, massachusetts=self.save(fixture("massachusetts", LATER)))
        other = release.publish(self.root, third, LATER)
        release.select_release(self.root, original["release"])

        def prepare(stage):
            for name, content in next_files.items():
                assets.private(stage / name, content)
            # A pointer change outside the publisher lock must not be overwritten.
            release.select_release(self.root, other["release"])

        with self.assertRaises(payload.Refusal) as error:
            release.install(self.root, manifest, prepare, expect_current=original["release"],
                            expect_release=release.digest(manifest))
        self.assertIn("during preparation", str(error.exception))
        self.assertEqual(release.verify(self.root), other)
        release.inspect(self.root, original["release"])
        release.inspect(self.root, release.digest(manifest))

    def test_a_first_publish_cannot_displace_an_intervening_installation(self):
        root = self.path / "fresh"
        files, manifest = release.package(self.inputs, CUT)
        later = dict(self.inputs, national=self.save(fixture("national", LATER)))
        other = release.publish(self.root, later, LATER)

        def prepare(stage):
            for name, content in files.items():
                assets.private(stage / name, content)
            # An independent installer just populated what was an empty root.
            target = root / "releases" / other["release"]
            target.mkdir()
            for path in (self.root / "releases" / other["release"]).iterdir():
                assets.private(target / path.name, path.read_bytes())
            release.select_release(root, other["release"])

        with self.assertRaises(payload.Refusal) as error:
            release.install(root, manifest, prepare, expect_current=None, expect_release=None)
        self.assertIn("during preparation", str(error.exception))
        self.assertEqual(release.verify(root)["release"], other["release"])
        release.inspect(root, release.digest(manifest))

    def test_editions_names_one_entry_and_checks_old_bytes_without_promoting_them(self):
        earlier = release.publish(self.root, self.inputs, CUT)
        image = dict(self.inputs, national=self.save(fixture("national", LATER)))
        active = release.publish(self.root, image, LATER)
        self.assertEqual(active["edition"], "CANDIDATE")
        result = release.editions(self.root, active["release"])
        self.assertEqual(result, dict(entry=active["entry"], release=active["release"], edition="CANDIDATE",
                                     views=["massachusetts", "national"], export_authorized=False,
                                     snapshots=[dict(edition="SNAPSHOT", release=earlier["release"], files=5,
                                                     views=2, only_in_selected=[], only_in_snapshot=[],
                                                     selection_marker=False, changed_models=[], changed_templates=[],
                                                     changed_inputs=["national"])]))
        with self.assertRaises(payload.Refusal):
            release.editions(self.root, earlier["release"])
        old = self.root / "releases" / earlier["release"] / "national.html"
        old.write_bytes(old.read_bytes()+b" ")
        with self.assertRaises(payload.Refusal):
            release.editions(self.root, active["release"])
        self.assertEqual(release.verify(self.root), active)

    def test_bookmark_binds_the_receipt_to_the_installed_path_and_all_views(self):
        workspace = self.path / "test project"
        root = workspace / "data/atlas"
        installed = release.publish(root, self.inputs, CUT)
        stage = release.publish(self.root, self.inputs, CUT)
        self.assertEqual(stage["release"], installed["release"])
        self.assertEqual(stage["edition"], "CANDIDATE")
        entry = "data/atlas/current/index.html"
        expected = dict(entry=entry, url=(workspace.resolve() / entry).as_uri(), release=installed["release"],
                        edition="CURRENT", views=["massachusetts", "national"], export_authorized=False)
        alias = self.path / "alias"
        alias.symlink_to(workspace)
        for i, address in enumerate([installed["entry"], entry, str(alias / entry)]):
            saved = self.path / str(i)
            assets.private(saved, canonical(dict(installed, entry=address)))
            self.assertEqual(release.bookmark(workspace, saved), expected)
        for i, problem in enumerate([stage, dict(stage, entry=entry), dict(installed, entry=str((workspace / entry).resolve())),
                                     dict(installed, entry=str(self.path / "other" / entry)),
                                     dict(installed, views={}), dict(installed, export_authorized=0),
                                     dict(installed, edited=False), dict(installed, release="unknown")]):
            saved = self.path / f"wrong{i}"
            assets.private(saved, canonical(problem))
            with self.assertRaises(payload.Refusal) as err:
                release.bookmark(workspace, saved)
            self.assertEqual((err.exception.code, err.exception.status), (531, 8))
        self.assertEqual(release.verify(root), installed)

    def test_bookmark_rejects_missing_ambiguous_and_retired_receipts(self):
        root = self.path / "data/atlas"
        first = release.publish(root, self.inputs, CUT)
        saved = self.path / "saved"
        assets.private(saved, canonical(first))
        link = self.path / "link"
        link.symlink_to(saved)
        broken, large = self.path / "broken", self.path / "large"
        assets.private(broken, b'{"release":"wrong",' + canonical(first)[1:])
        assets.private(large, canonical(first) + b" "*65536)
        for receipt, code in [(self.path / "missing", 253), (link, 531), (broken, 531), (large, 531),
                              (self.path, 531), (root / "current/manifest.json", 531)]:
            with self.assertRaises(payload.Refusal) as err:
                release.bookmark(self.path, receipt)
            self.assertEqual(err.exception.code, code)
        later = dict(self.inputs, national=self.save(fixture("national", LATER)))
        selected = release.publish(root, later, LATER)
        with self.assertRaises(payload.Refusal) as old:
            release.bookmark(self.path, saved)
        self.assertEqual((old.exception.code, old.exception.status), (530, 8))
        self.assertEqual(release.verify(root), selected)

    def test_default_bookmark_never_takes_its_expectation_from_a_changed_pointer(self):
        root = self.path / "data/atlas"
        original = release.publish(root, self.inputs, CUT)
        with self.assertRaises(payload.Refusal) as missing:
            release.bookmark(self.path)
        self.assertEqual(missing.exception.code, 253)
        assets.private(root / "installed.receipt", canonical(original))
        self.assertEqual(release.bookmark(self.path)["release"], original["release"])
        inputs = dict(self.inputs, national=self.save(fixture("national", LATER)))
        selected = release.publish(root, inputs, LATER)
        with self.assertRaises(payload.Refusal) as changed:
            release.bookmark(self.path)
        self.assertEqual((changed.exception.code, changed.exception.status), (530, 8))
        receipt = self.path / "new-receipt"
        assets.private(receipt, canonical(selected))
        self.assertEqual(release.bookmark(self.path, receipt)["release"], selected["release"])
        with self.assertRaises(payload.Refusal):
            release.bookmark(self.path)

    def test_restore_only_the_confirmed_default_after_an_unconfirmed_switch(self):
        root = self.path / "data/atlas"
        original = release.publish(root, self.inputs, CUT)
        first, second, staged = (self.path / f for f in ("first", "second", "candidate"))
        assets.private(first, canonical(original))
        pin = original["release"]
        with self.assertRaises(payload.Refusal) as missing:
            release.restore_default(self.path, first, pin)
        self.assertEqual(missing.exception.code, 253)
        release.confirm(self.path, first, pin)
        default = root / "installed.receipt"
        newer = dict(self.inputs, national=self.save(fixture("national", LATER)))
        attempted = release.publish(root, newer, LATER, expect_current=pin)
        target = attempted["release"]
        assets.private(second, canonical(attempted))
        assets.private(staged, canonical(release.publish(self.root, newer, LATER)))
        broken = self.path / "wrong-views"
        assets.private(broken, canonical(dict(attempted, views={})))
        linked = self.path / "linked-receipt"
        linked.symlink_to(second)
        for receipt, expected, code in [(first, pin, 530), (second, target, 530), (second, "0"*64, 530),
                                         (staged, pin, 531), (broken, pin, 531), (linked, pin, 531)]:
            with self.subTest(receipt=receipt, expected=expected), self.assertRaises(payload.Refusal) as err:
                release.restore_default(self.path, receipt, expected)
            self.assertEqual((err.exception.code, err.exception.status), (code, 8))
            self.assertEqual(release.current(root), target)
            self.assertEqual(default.read_bytes(), first.read_bytes())
        result = release.restore_default(self.path, second, pin)
        self.assertEqual(result, release.bookmark(self.path))
        self.assertEqual(result["release"], pin)
        self.assertEqual(default.read_bytes(), canonical(original))
        self.assertEqual(second.read_bytes(), canonical(attempted))
        self.assertEqual(release.inspect(root, target)["views"], attempted["views"])
        with self.assertRaises(payload.Refusal):
            release.restore_default(self.path, second, pin)
        self.assertEqual(release.current(root), pin)
        # The attempted release remains usable as a tested target. Once
        # confirmed, the old receipt may no longer roll it back.
        release.publish(root, newer, LATER, expect_current=pin, expect_release=target)
        release.confirm(self.path, second, target, pin)
        with self.assertRaises(payload.Refusal):
            release.restore_default(self.path, first, pin)
        self.assertEqual(release.bookmark(self.path)["release"], target)

    def test_restore_refuses_corrupt_confirmed_snapshot_without_moving_current(self):
        root = self.path / "data/atlas"
        original = release.publish(root, self.inputs, CUT)
        first, second = self.path / "first", self.path / "second"
        assets.private(first, canonical(original))
        pin = original["release"]
        release.confirm(self.path, first, pin)
        newer = dict(self.inputs, national=self.save(fixture("national", LATER)))
        attempted = release.publish(root, newer, LATER, expect_current=pin)
        assets.private(second, canonical(attempted))
        with (root / "releases" / pin / "national.json").open("ab") as out:
            out.write(b" ")
        with self.assertRaises((ValueError, payload.Refusal)):
            release.restore_default(self.path, second, pin)
        self.assertEqual(release.current(root), attempted["release"])
        self.assertEqual((root / "installed.receipt").read_bytes(), first.read_bytes())

    def test_confirm_preserves_approved_bytes_and_guards_first_use_and_upgrade(self):
        root = self.path / "data/atlas"
        default = root / "installed.receipt"
        old = release.publish(root, self.inputs, CUT)
        pin = old["release"]
        first = self.path / "first"
        assets.private(first, canonical(dict(old, entry="data/atlas/current/index.html")) + b"\n")
        stage = self.path / "stage"
        assets.private(stage, canonical(release.publish(self.root, self.inputs, CUT)))
        for receipt, tested, prior, code in [(stage, pin, None, 531), (first, "0"*64, None, 530),
                                            (first, pin, "1"*64, 530)]:
            with self.assertRaises(payload.Refusal) as err:
                release.confirm(self.path, receipt, tested, prior)
            self.assertEqual((err.exception.code, err.exception.status), (code, 8))
            self.assertFalse(default.exists())
        result = release.confirm(self.path, first, pin)
        self.assertEqual(release.bookmark(self.path), result)
        self.assertEqual(default.stat().st_mode & 0o777, 0o600)
        self.assertEqual(default.read_bytes(), first.read_bytes())
        self.assertFalse(default.samefile(first))
        inode = default.stat().st_ino
        self.assertEqual(release.confirm(self.path, first, pin), result)
        self.assertEqual(default.stat().st_ino, inode)
        with self.assertRaises(payload.Refusal):
            release.confirm(self.path, default, pin)
        later = dict(self.inputs, national=self.save(fixture("national", LATER)))
        selected = release.publish(root, later, LATER)
        target = selected["release"]
        second = self.path / "second"
        assets.private(second, canonical(selected))
        for receipt, tested, prior in [(first, pin, None), (second, target, None), (second, target, "0"*64)]:
            with self.assertRaises(payload.Refusal) as err:
                release.confirm(self.path, receipt, tested, prior)
            self.assertEqual(err.exception.code, 530)
            self.assertEqual(default.read_bytes(), first.read_bytes())
            self.assertEqual(release.current(root), target)
        result = release.confirm(self.path, second, target, pin)
        self.assertEqual(release.bookmark(self.path), result)
        self.assertEqual(default.read_bytes(), second.read_bytes())
        archived = root / "receipts" / (pin + ".receipt")
        self.assertEqual(archived.read_bytes(), first.read_bytes())
        with self.assertRaises(payload.Refusal):
            release.bookmark(self.path, archived)
        self.assertEqual(release.current(root), target)

    def test_confirm_will_not_discard_unverified_defaults_or_conflicting_history(self):
        later = dict(self.inputs, national=self.save(fixture("national", LATER)))
        for name in ("changed metadata", "history collision", "linked archive", "linked default", "linked lock"):
            with self.subTest(name=name):
                project = self.path / name
                root = project / "data/atlas"
                default = root / "installed.receipt"
                historical = release.publish(root, self.inputs, CUT)
                before = historical["release"]
                first = project / "first"
                assets.private(first, canonical(historical))
                if name == "linked default":
                    default.symlink_to(first)
                else:
                    previous = dict(historical, views={}) if name == "changed metadata" else historical
                    assets.private(default, canonical(previous))
                original = default.read_bytes()
                current = release.publish(root, later, LATER)
                second = project / "second"
                assets.private(second, canonical(current))
                history = root / "receipts"
                if name == "linked archive":
                    history.symlink_to(project)
                elif name == "linked lock":
                    (root / ".publish.lock").rename(root / "earlier.lock")
                    (root / ".publish.lock").symlink_to(root / "earlier.lock")
                elif name == "history collision":
                    history.mkdir()
                    assets.private(history / (before + ".receipt"), canonical(current))
                with self.assertRaises(payload.Refusal) as err:
                    release.confirm(project, second, current["release"], before)
                self.assertEqual(err.exception.code, 531)
                self.assertEqual(default.read_bytes(), original)
                self.assertEqual(release.verify(root), current)
                self.assertFalse((project / (before + ".receipt")).exists())
                if name == "history collision":
                    self.assertEqual((history / (before + ".receipt")).read_bytes(), second.read_bytes())

    def test_rejects_regression_per_scope_and_preserves_both_snapshots(self):
        old = release.publish(self.root, self.inputs, CUT)
        later = dict(self.inputs, national=self.save(fixture("national", LATER)))
        new = release.publish(self.root, later, LATER)
        self.assertNotEqual(old["release"], new["release"])
        self.assertEqual(release.inspect(self.root, old["release"])["views"], old["views"])
        with self.assertRaises(payload.Refusal):
            release.publish(self.root, self.inputs, LATER)
        with self.assertRaises(payload.Refusal):
            release.publish(self.root, later, CUT)
        conflict = dict(fixture("massachusetts"), capture_pin="c"*64)
        with self.assertRaises(payload.Refusal):
            release.publish(self.root, dict(later, massachusetts=self.save(conflict)), LATER)
        self.assertEqual(release.verify(self.root), new)

    def test_base_scope_claim_and_population_drift_cannot_replace_current(self):
        first = release.publish(self.root, self.inputs, CUT)
        for change in (dict(base_pin="f"*64), dict(export_authorized=True), dict(isolated=False),
                       dict(records=[]), dict(scope="eia")):
            with self.subTest(change=change), self.assertRaises(payload.Refusal):
                bad = self.save(dict(fixture("massachusetts", LATER), **change))
                release.publish(self.root, dict(self.inputs, massachusetts=bad), LATER)
            self.assertEqual(release.verify(self.root), first)

    def test_plumes_need_a_pinned_gas_history_to_compare(self):
        previous = release.publish(self.root, self.inputs, CUT)
        with self.assertRaisesRegex(payload.Refusal, "plumes need the pinned gas history"):
            release.publish(self.root, dict(self.inputs, plumes=self.inputs["national"]), CUT)
        self.assertEqual(release.verify(self.root, previous["release"]), previous)

    def test_lidar_without_pinned_airspace_cannot_replace_current(self):
        before = release.publish(self.root, self.inputs, CUT)
        with self.assertRaisesRegex(payload.Refusal, "lidar needs pinned settlement traces"):
            release.publish(self.root, dict(self.inputs, lidar=self.inputs["national"]), CUT)
        self.assertEqual(release.verify(self.root), before)

    def test_expected_candidate_and_installed_pins_both_guard_the_switch(self):
        first = release.publish(self.root, self.inputs, CUT)
        inputs = dict(self.inputs, national=self.save(fixture("national", LATER)))
        candidate = release.publish(self.path / "checked", inputs, LATER)
        a, b = first["release"], candidate["release"]
        for installed, chosen in ((b, b), (a, a)):
            with self.assertRaises(payload.Refusal):
                release.publish(self.root, inputs, LATER, expect_current=installed, expect_release=chosen)
            self.assertEqual(release.verify(self.root, a), first)
        result = release.publish(self.root, inputs, LATER, expect_current=a, expect_release=b)
        self.assertEqual(result["release"], b)
        self.assertEqual(release.verify(self.root, b), result)
        self.assertEqual(release.inspect(self.root, a)["views"], first["views"])

    def test_recover_renderer_rejects_untrusted_and_existing_destinations(self):
        before = release.publish(self.root, self.inputs, CUT)
        for key in (before["release"], "0"*64):
            with self.assertRaises(payload.Refusal):
                release.recover_renderer(self.root, key, self.path / "new")
            self.assertFalse((self.path / "new").exists())
        for output in (self.root / "other", self.path):
            with self.assertRaisesRegex(payload.Refusal, "choose a fresh directory"):
                release.recover_renderer(self.root, before["release"], output)
        self.assertEqual(release.verify(self.root), before)

    def test_renderer_never_accepts_a_partial_or_altered_runtime(self):
        contents = {Path(k).name: base64.b64encode(b"unrelated").decode() for k in release.landfill.RUNTIME}
        def page(items):
            return b'<script type="application/json" id="study">'+canonical(dict(runtime=items))+b"</script>"
        for raw in (page({}), page(dict(contents, extra="")), page(contents), page(contents)*2):
            with self.assertRaises(payload.Refusal):
                release.renderer_files(raw)

    def test_storm_requires_all_pinned_parents_and_rejects_substitutes(self):
        before = release.publish(self.root, self.inputs, CUT)
        for bad in (dict(storm=()), dict(facilities=self.inputs["national"]+(self.path,))):
            with self.assertRaises(payload.Refusal):
                release.publish(self.root, dict(self.inputs, **bad), CUT)
            self.assertEqual(release.verify(self.root), before)
        original = {
            "national": dict(pin="a"*64, known_from=CUT),
            "terrain": dict(solver=release.landfill.SIM),
            "relief": dict(pin="c"*64, known_from=LATER),
            "weather": dict(pin="d"*64, known_from=CUT, solver=release.landfill.SIM),
            "facilities": dict(pin="b"*64, known_from=CUT, national_pin="a"*64, **release.facilities.CLAIMS)
        }
        original["storm"] = dict(pin="e"*64, solver=release.landfill.SIM, known_from=LATER,
                                 pins={k: original[k]["pin"] for k in release.storm.PARENTS}, **release.storm.CLAIMS)
        release.studies.check_inputs(original)
        derived = dict(storm_pin="e"*64, relief_pin="c"*64, known_from=LATER, groups=1, distinct_sets=1,
                       members=3, anchors=4, missing_terrain=1, missing_rain=0, no_pair=2, **release.dispatch.CLAIMS)
        release.studies.check_inputs(dict(original, dispatch=derived))
        parent = dict(original, dispatch=dict(derived, pin="f"*64))
        rain = dict(dispatch_pin="f"*64, known_from=LATER, coverage={"2024": 1, "2025": 0}, **release.hourly.CLAIMS)
        release.studies.check_inputs(dict(parent, hourly=rain))
        self.assertEqual(release.manifest_limit(original), 16384)
        self.assertEqual(release.manifest_limit(parent), 18432)
        self.assertEqual(release.manifest_limit(dict(parent, hourly=rain)), 19456)
        for changes in (dict(dispatch_pin="d"*64), dict(known_from=CUT), dict(coverage={"2024": 1}),
                        dict(coverage={"2024": 1, "2025": 2}), dict(onsite_weather=True), dict(measured_leachate=True),
                        dict(export_authorized=True), dict(decision_grade=0)):
            with self.subTest(changes=changes), self.assertRaises(payload.Refusal):
                release.studies.check_inputs(dict(parent, hourly=dict(rain, **changes)))
        with self.assertRaises(payload.Refusal):
            release.studies.check_inputs(dict(original, hourly=rain))
        for altered in (dict(storm_pin="d"*64), dict(relief_pin="d"*64), dict(known_from=CUT), dict(members=0),
                        dict(groups=2), dict(common_operator=True), dict(known_road_routes=True),
                        dict(receiver_authorized=True), dict(export_authorized=0), dict(decision_grade=True)):
            with self.subTest(altered=altered), self.assertRaises(payload.Refusal):
                release.studies.check_inputs(dict(original, dispatch=dict(derived, **altered)))
        with self.assertRaises(payload.Refusal):
            release.studies.check_inputs(dict(dispatch=derived))
        for scope, changes in (("facilities", {"identity_resolved": True}), ("facilities", {"source_only": 1}),
                               ("facilities", {"national_pin": "f"*64}), ("storm", {"measured_flow": True}),
                               ("storm", {"solver": "d"*64}), ("weather", {"pin": "9"*64}),
                               ("storm", {"known_from": CUT}), ("storm", {"pins": {}})):
            with self.subTest(scope=scope, changes=changes), self.assertRaises(payload.Refusal):
                release.studies.check_inputs({**original, scope: {**original[scope], **changes}})

    def test_georgia_comparison_requires_parent_and_isolation(self):
        before = release.publish(self.root, self.inputs, CUT)
        with self.assertRaisesRegex(payload.Refusal, "Georgia needs the EPA"):
            release.publish(self.root, dict(self.inputs, georgia=()), CUT)
        self.assertEqual(release.verify(self.root), before)
        parents = dict(national=dict(pin="a"*64, known_from=CUT),
                       facilities=dict(pin="b"*64, national_pin="a"*64, known_from=LATER, **release.facilities.CLAIMS))
        view = dict(facilities_pin="b"*64, known_from=LATER, isolated=True, export_authorized=False, decision_grade=False)
        release.studies.check_inputs(dict(parents, georgia=view))
        for altered in (dict(facilities_pin="c"*64), dict(known_from=CUT), dict(isolated=False),
                        dict(isolated=1), dict(export_authorized=0), dict(decision_grade=True)):
            with self.subTest(altered=altered), self.assertRaises(payload.Refusal):
                release.studies.check_inputs(dict(parents, georgia=dict(view, **altered)))
        with self.assertRaises(payload.Refusal):
            release.studies.check_inputs(dict(national=parents["national"], georgia=view))

    def test_embedded_input_cannot_close_its_script_or_shift_a_template_slot(self):
        for name in ("facilities", "storm", "georgia", "dispatch", "hourly"):
            data = dict(text="</script><script id=uninvited>__DATA__")
            html = release.studies.render(name, data)
            self.assertNotIn(b"<script id=uninvited>", html)
            encoded = html.split(b'id="study">', 1)[1].split(b"</script>", 1)[0]
            self.assertEqual(assets.src.debris.decode_json(encoded, "embedded fixture"), data)
            self.assertTrue(compare_digest(release.studies.fingerprint(name),
                                           release.digest(release.studies.template(name))))
            with self.assertRaises(payload.Refusal):
                release.studies.check_software({name: dict(template="0"*64)})
        with self.assertRaisesRegex(payload.Refusal, "assumptions changed"):
            release.studies.check_software({"storm": dict(template=release.studies.fingerprint("storm"),
                                                         model="a"*64)})

    def test_tab_marker_changes_even_when_only_a_different_page_changes(self):
        watch = release.atlas_watch
        header = b"""<meta http-equiv="Content-Security-Policy" content="style-src 'unsafe-inline'">"""
        original = {"index.html": header+b"<body>landing</body></html>",
                    "other.html": header+b"study</html>", "other.json": b"{}"}
        a = original.copy()
        b = dict(original, **{"other.html": header+b"improved</html>"})
        before = watch.bind(a)
        after = watch.bind(b)
        self.assertNotEqual(before, after)
        self.assertEqual(watch.bind(original.copy()), before)
        self.assertNotEqual(a["index.html"], b["index.html"])
        self.assertIn(before.encode(), a["edition.css"])
        self.assertNotIn(after.encode(), a["edition.css"])
        self.assertEqual(a["other.json"], original["other.json"])
        for name in ("index.html", "other.html"):
            self.assertIn(before.encode(), a[name])
            self.assertIn(b"style-src 'unsafe-inline' 'self'", a[name])
            self.assertNotIn(b"script-src 'self'", a[name])
            self.assertLess(a[name].index(before.encode()), a[name].index(b"</html>"))
        with self.assertRaises(payload.Refusal):
            watch.bind(a)
        for broken in ("", "0"*63, "G"*64, None, "x; color:red"):
            with self.subTest(broken=broken), self.assertRaises(payload.Refusal):
                watch.marker(broken)
        with self.assertRaises(payload.Refusal):
            watch.insert(b"no header", before)

    def test_linked_or_unmanaged_destinations_and_tampering_fail_closed(self):
        unmanaged = self.path / "other"
        unmanaged.mkdir()
        (unmanaged / "current").write_text("user content")
        with self.assertRaises(payload.Refusal):
            release.publish(unmanaged, self.inputs, CUT)
        self.assertEqual((unmanaged / "current").read_text(), "user content")
        release.publish(self.root, self.inputs, CUT)
        page = self.root / "current/national.html"
        with page.open("ab") as stream:
            stream.write(b"tampered")
        with self.assertRaises(payload.Refusal):
            release.verify(self.root)
        with self.assertRaises(payload.Refusal):
            release.publish(self.root, self.inputs, CUT)
        linked = self.path / "linked"
        linked.symlink_to(self.root)
        with self.assertRaises(payload.Refusal):
            release.publish(linked, self.inputs, CUT)
