"""Contract tests. The small parser vectors are not evidence of a runtime run."""
from copy import deepcopy
from pathlib import Path
import re
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
sys.path.insert(0, str(HERE.parent / "gate-sub-stable-01"))
import admission
import stable


class Admission(unittest.TestCase):
    def test_case_list_requires_actual_tests_in_the_requested_targets(self):
        self.assertIn("effect_status_and_replay_diff_end_to_end", admission.CASES.read_text())
        suites = []
        for target in admission.SUITES:
            path, = admission.ROOT.glob(f"crates/*/tests/{target}.rs")
            tests = re.findall(r"(?m)^#\[test\]\s+fn (\w+)\(\)", path.read_text("utf-8"))
            self.assertTrue(tests)
            suites.append(tests)
        # Generate positive and negative parser inputs from the real functions.
        def vector(groups):
            return "".join(
                "".join(f"test {case} ... ok\n" for case in tests)
                + f"test result: ok. {len(tests)} passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s\n"
                for tests in groups).encode("ascii")
        full = vector(suites)
        self.assertEqual(admission.observed(full), admission.CASES.read_bytes())
        for name in admission.CASES.read_text().splitlines():
            missing = [[test for test in tests if test != name] for tests in suites]
            duplicate = deepcopy(suites)
            duplicate[0].append(name)
            for changed in (missing, duplicate):
                with self.subTest(name=name), self.assertRaises(ValueError):
                    admission.observed(vector(changed))
        for changed in (b"", full + full, vector(suites[:-1]), full.replace(b"0 ignored", b"1 ignored"),
                        full.replace(b"0 filtered", b"4 filtered"), full.replace(b"... ok", b"... FAILED")):
            with self.assertRaises(ValueError):
                admission.observed(changed)

    def test_package_identity_uses_resolved_nodes_and_real_owner(self):
        args = ["cargo", "metadata", "--format-version", "1", "--offline", "--locked"]
        graph = stable.json.loads(stable.call(args))
        runtime = stable.check_graph(graph, "main", "0.7.0")
        self.assertIn("asupersync", runtime)
        with self.assertRaises(ValueError):
            stable.check_graph(graph, "main", "0.6.2")
        extra = deepcopy(graph)
        user = next(n for n in extra["resolve"]["nodes"] if n["id"] in extra["workspace_members"]
                    and runtime not in n["dependencies"])
        user["dependencies"].append(runtime)
        with self.assertRaises(ValueError):
            stable.check_graph(extra, "main", "0.7.0")
        extra = deepcopy(graph)
        duplicate = next(p for p in extra["packages"] if p["id"] == runtime).copy()
        duplicate["id"] += "-other-source"
        extra["packages"].append(duplicate)
        extra["resolve"]["nodes"].append({"id": duplicate["id"], "dependencies": []})
        with self.assertRaises(ValueError):
            stable.check_graph(extra, "main", "0.7.0")
        graph["resolve"]["nodes"] = [n for n in graph["resolve"]["nodes"] if n["id"] != runtime]
        with self.assertRaises(ValueError):
            stable.check_graph(graph, "main", "0.7.0")

    def test_missing_workspace_binaries_and_empty_build_output_do_not_qualify(self):
        for data in (b"", b'{"reason":"build-finished","success":true}\n',
                     b'{"reason":"build-finished","success":false}\n'):
            with self.assertRaises(ValueError):
                stable.artifacts(data)


if __name__ == "__main__":
    unittest.main()
