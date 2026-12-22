"""Exercise real page assembly, selection binding and copy safety on small synthetic files."""

import json
import sys
import tempfile
import unittest
from copy import deepcopy
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import atlas_release as atlas
import atlas_watch as watch
import capacity_pages as pages
import capacity_publish as extension
import capacity_review
import intake
from us_assets import canonical, payload, private

STAMP = "2026-12-01T09:00:00Z"


def html(content):
    return b"<html><meta content=\"style-src 'unsafe-inline'\"><body>" + content + b"</body></html>"


def data():
    parents = {
        k: {"pin": atlas.digest(k.encode()), "known_from": STAMP} for k in ("airspace", "national", "dispatch")
    }
    sites = {"1000000": {"name": "</script><set>"}}
    national = dict(
        format=intake.FORMAT,
        known_from=STAMP,
        sites=sites,
        pins={k: parents[k]["pin"] for k in ("national", "airspace")},
        summary={"status": {"active": 1}, "pairs": 0, "filings": 1},
        **intake.CLAIMS,
    )
    state = dict(
        format=capacity_review.FORMAT,
        known_from=STAMP,
        intake_pin=atlas.digest(canonical(national)),
        sites=sites.copy(),
        texas={"edges": []},
        **capacity_review.CLAIMS,
    )
    return parents, {"intake": national, "capacity": state}


class PageBindings(unittest.TestCase):
    def setUp(self):
        self.old, self.studies = data()
        more, self.new = pages.render(self.studies, self.old)
        self.views = self.old | more

    def test_study_template_has_one_protected_payload_and_local_navigation(self):
        for name in pages.NAMES:
            page = self.new[name + ".html"]
            self.assertNotIn(b"</script><set>", page)
            self.assertNotIn(b"__DATA__", page)
            self.assertEqual(page.count(b'id="study"'), 1)
            self.assertIn(b"default-src 'none'", page)
            self.assertIn(b'href="index.html"', page)
            self.assertEqual(atlas.digest(self.new[name + ".json"]), self.views[name]["pin"])
            self.assertEqual(self.studies[name], json.loads(self.new[name + ".json"]))
            self.assertIn(pages.model_pin().encode(), page)

    def test_live_study_starts_with_the_archive_warning_hidden(self):
        # The shared loader reveals this element only on test and snapshot paths.
        for name in pages.NAMES:
            with self.subTest(name=name):
                page = self.new[name + ".html"]
                self.assertEqual(page.count(b'id="archived"'), 1)
                self.assertEqual(page.count(b'<div id="archived" hidden>Saved snapshot.'), 1)

    def test_only_complete_pair_gets_room_and_the_tab_guard(self):
        before = atlas.manifest_limit(self.old)
        self.assertEqual(before, atlas.DISPATCH_LIMIT)
        for missing in ("capacity", "intake", "airspace", "national", "dispatch"):
            reduced = {k: v for k, v in self.views.items() if k != missing}
            with self.subTest(missing=missing), self.assertRaises(ValueError):
                pages.check_inputs(reduced)
            if missing in pages.NAMES:
                self.assertEqual(atlas.manifest_limit(reduced), before)
        self.assertEqual(atlas.manifest_limit(self.views), before + atlas.CAPACITY_EXTRA)
        self.assertEqual(
            atlas.manifest_limit(dict(self.views, hourly={})), atlas.HOURLY_LIMIT + atlas.CAPACITY_EXTRA
        )
        with self.assertRaisesRegex(ValueError, "airspace"):
            atlas.package({}, STAMP, with_capacity=True)

    def test_no_silent_parent_or_qualification_changes(self):
        for name, key, bad in (
            ("intake", "export_authorized", 0),
            ("intake", "spare_capacity_claim", True),
            ("intake", "model", "unrelated"),
            ("capacity", "physical_identity_claim", 0),
            ("capacity", "known_from", "2026-11-30T23:00:00Z"),
            ("capacity", "intake_pin", "abc"),
            ("national", "pin", "changed"),
            ("airspace", "known_from", "2027-01-01T00:00:00Z"),
        ):
            row = deepcopy(self.views)
            row[name][key] = bad
            with self.subTest(key=key), self.assertRaises(ValueError):
                pages.check_inputs(row)
        self.studies["capacity"]["sites"]["extra"] = {}
        with self.assertRaisesRegex(ValueError, "state reporter"):
            pages.render(self.studies, self.old)

    def test_exact_pages_and_typed_metadata_are_required_on_read(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            for name, raw in self.new.items():
                private(root / name, raw)
            hashes = {k: atlas.digest(v) for k, v in self.new.items()}
            pages.verify(root, self.views, hashes, atlas.digest)
            for name in pages.NAMES:
                mutated = dict(hashes)
                mutated[name + ".html"] = atlas.digest(self.new[name + ".html"] + b" ")
                with self.assertRaisesRegex(ValueError, "published evidence"):
                    pages.verify(root, self.views, mutated, atlas.digest)
            altered = deepcopy(self.views)
            altered["intake"]["active"] = True
            with self.assertRaisesRegex(ValueError, "published evidence"):
                pages.verify(root, altered, hashes, atlas.digest)
            with (root / "capacity.json").open("ab") as file:
                file.write(b" ")
            with self.assertRaises(payload.Refusal) as failure:
                pages.verify(root, self.views, hashes, atlas.digest)
            self.assertEqual(failure.exception.code, 530)

    def test_linked_lock_snapshot_target_and_untested_installation_refuse(self):
        with tempfile.TemporaryDirectory() as scratch:
            root = Path(scratch)
            key = "1" * 64
            with self.assertRaisesRegex(ValueError, "tested capacity"):
                atlas.extend_capacity(root, root, key)
            with self.assertRaisesRegex(ValueError, "snapshot cannot"):
                atlas.extend_capacity(root / "releases" / key, root, key)
            (root / ".publish.lock").symlink_to(root / "user.file")
            with self.assertRaisesRegex(ValueError, "lock"):
                atlas.install(root, b"test", self.fail, expect_current=None, expect_release=None)
            self.assertFalse((root / "user.file").exists())


class CopySafety(unittest.TestCase):
    def setUp(self):
        scratch = tempfile.TemporaryDirectory()
        self.addCleanup(scratch.cleanup)
        self.folder = Path(scratch.name)
        self.stage = self.folder / "stage"
        self.stage.mkdir()
        parents, sample = data()
        meta, new = pages.render(sample, parents)
        self.views, self.additions = parents | meta, new | {"index.html": html(b"new")}
        self.raw = {"index.html": html(b"old")}
        for k in parents:
            self.raw[k + ".html"] = html(k.encode())
            self.raw[k + ".json"] = k.encode()
        self.source = self.raw.copy()
        self.key = watch.bind(self.source)
        self.base = {
            "views": parents,
            "selection": self.key,
            "files": {k: atlas.digest(v) for k, v in self.source.items()},
        }
        for name, content in self.source.items():
            private(self.folder / name, content)

    def bind(self):
        return extension.bind(self.folder, self.base, self.views, self.additions)

    def test_rebind_is_byte_identical_to_fresh_assembly_and_files_are_independent(self):
        merged = self.raw | self.additions
        expected = watch.bind(merged)
        manifest, write = self.bind()
        self.assertNotEqual(expected, self.key)
        self.assertEqual(json.loads(manifest)["selection"], expected)
        self.assertEqual(json.loads(manifest)["files"], {k: atlas.digest(v) for k, v in merged.items()})
        write(self.stage)
        self.assertEqual({p.name: p.read_bytes() for p in self.stage.iterdir()}, merged)
        for name, original in self.source.items():
            path = self.stage / name
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)
            self.assertFalse(path.samefile(self.folder / name))
            self.assertEqual((self.folder / name).read_bytes(), original)

    def test_original_requires_one_exact_policy_and_guard(self):
        original = self.source["national.html"]
        raw, offset = extension.original(original, self.key)
        self.assertEqual(atlas.digest(self.raw["national.html"]), raw)
        self.assertEqual(original[offset : offset + 64], self.key.encode())
        for bad in (
            original.replace(b"'self'", b"'changed'"),
            original + self.key.encode(),
            original.replace(self.key.encode(), b"0" * 64),
            original.replace(b"</body>", b"shifted</body>"),
        ):
            with self.assertRaises(ValueError):
                extension.original(bad, self.key)

    def test_even_an_updated_file_digest_cannot_hide_a_changed_parent(self):
        self.base["files"]["airspace.json"] = atlas.digest(b"different")
        with self.assertRaisesRegex(ValueError, "selection does not replay"):
            self.bind()
        self.views["national"] = dict(self.views["national"], other="extra")
        with self.assertRaisesRegex(ValueError, "changed parent"):
            self.bind()

    def test_refuse_extra_output_and_tampering_after_preparation(self):
        _, write = self.bind()
        self.additions["unknown.html"] = b"extra"
        with self.assertRaisesRegex(ValueError, "unexpected capacity"):
            self.bind()
        with (self.folder / "airspace.json").open("ab") as raw:
            raw.write(b" ")
        with self.assertRaises(payload.Refusal) as failure:
            write(self.stage)
        self.assertEqual(failure.exception.code, 530)

    def test_clone_refuses_existing_files_and_symbolic_links(self):
        source = self.folder / "national.html"
        target = self.stage / "copy"
        target.symlink_to(source)
        with self.assertRaises(ValueError):
            extension.clone(source, target)
        with self.assertRaises(ValueError):
            extension.clone(target, self.stage / "new")
        with self.assertRaises(ValueError):
            extension.clone(source, self.folder / "index.html")
        self.assertEqual(source.read_bytes(), self.source[source.name])
