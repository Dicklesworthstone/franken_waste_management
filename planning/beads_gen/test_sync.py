"""Exercise the real loader and synchronizer in a separate, retained br workspace."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
from tempfile import mkdtemp
import unittest


class Tracker(unittest.TestCase):
    def setUp(self):
        self.root = Path(mkdtemp(prefix="fwaste-sync-")).resolve()
        print("Isolated tracker", self.root)
        self.gen = self.root / "planning/beads_gen"
        desc = self.gen / "desc"
        desc.mkdir(parents=True)
        for script in ("load.py", "sync.py"):
            shutil.copyfile(Path(__file__).with_name(script), self.gen / script)
        self.command("br", "init", "--prefix", "review")
        self.assertTrue((self.root / ".beads").is_dir())
        self.tasks = [
            dict(id=k, title=k + " dependency check", priority=1, labels=["integration"],
                 wps=["WP-01"], acceptance=["Check the resulting links."], deps=[], est=60)
            for k in ("BD-001", "BD-002", "BD-003")
        ]
        self.tasks[0]["deps"] = ["BD-002"]
        self.spec = dict(beads=self.tasks, epics=[dict(id="WP-01", title="Test package")], milestones=[])
        for item in self.tasks + self.spec["epics"]:
            (desc / (item["id"] + ".md")).write_text(item["title"] + "\n", encoding="utf-8")
        self.write("spec", self.spec)
        self.command(sys.executable, "-I", "-B", "planning/beads_gen/load.py")
        self.ids = self.read("idmap")
        self.sync()
        self.assert_links("BD-002")

    def command(self, *args, success=True):
        env = {k: v for k, v in os.environ.items() if not k.startswith(("BEADS_", "BR_"))}
        run = subprocess.run(args, cwd=self.root, env=env, capture_output=True, text=True,
                             timeout=40, check=False)
        self.assertEqual(run.returncode, 0 if success else 1, run.stdout + run.stderr)
        return run.stdout

    def write(self, name, value):
        (self.gen / (name + ".json")).write_text(json.dumps(value), encoding="utf-8")

    def read(self, name):
        return json.loads((self.gen / (name + ".json")).read_text(encoding="utf-8"))

    def sync(self, success=True):
        return self.command(sys.executable, "-I", "-B", "planning/beads_gen/sync.py", success=success)

    def assert_links(self, *wanted):
        issue, = json.loads(self.command("br", "show", self.ids["BD-001"], "--json"))
        self.assertEqual([d["id"] for d in issue["dependencies"] if d["dependency_type"] == "blocks"],
                         [self.ids[k] for k in wanted])
        self.assertEqual(self.read("deps_done"), [["BD-001", k] for k in wanted])

    def test_missing_replacement_does_not_release_previous_blocker(self):
        self.tasks[0]["deps"] = ["BD-003"]
        self.write("spec", self.spec)
        self.write("idmap", {**self.ids, "BD-003": "review-nonexistent"})
        self.sync(success=False)
        self.assert_links("BD-002")
        self.write("idmap", self.ids)
        self.sync()
        self.assert_links("BD-003")
        self.sync()
        self.assert_links("BD-003")

    def test_rejected_edge_and_stale_cache_do_not_release_the_task(self):
        self.tasks[0]["deps"] = ["BD-003"]
        self.write("spec", self.spec)
        # A concurrent link makes the replacement cyclic. The cached success
        # is stale, and an attempted add must fail before removing BD-002.
        self.command("br", "dep", "add", self.ids["BD-003"], self.ids["BD-001"])
        self.write("deps_done", [["BD-001", "BD-002"], ["BD-001", "BD-003"]])
        self.assertIn("FAILS 1", self.sync(success=False))
        self.assert_links("BD-002")
        self.command("br", "dep", "remove", self.ids["BD-003"], self.ids["BD-001"])
        self.sync()
        self.assert_links("BD-003")

    def test_swapped_ids_cannot_redirect_content_or_dependencies(self):
        self.write("idmap", {**self.ids, "BD-001": self.ids["BD-003"], "BD-003": self.ids["BD-001"]})
        self.tasks[0]["title"] = "This must never reach the wrong task"
        self.write("spec", self.spec)
        self.sync(success=False)
        self.assert_links("BD-002")
        issue, = json.loads(self.command("br", "show", self.ids["BD-003"], "--json"))
        self.assertEqual(issue["title"], self.tasks[2]["title"])

    def test_cached_content_cannot_hide_a_changed_replacement(self):
        self.command("br", "update", self.ids["BD-003"], "--title", "Changed outside the compiler")
        self.tasks[0]["deps"] = ["BD-003"]
        self.write("spec", self.spec)
        self.sync(success=False)
        self.assert_links("BD-002")
        self.command("br", "update", self.ids["BD-003"], "--title", self.tasks[2]["title"])
        self.sync()
        self.assert_links("BD-003")


if __name__ == "__main__":
    unittest.main()
