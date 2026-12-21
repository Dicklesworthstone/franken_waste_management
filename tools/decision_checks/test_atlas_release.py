"""Exercise the local edition switch with synthetic, source-separated inventories."""
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import atlas_release as release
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
