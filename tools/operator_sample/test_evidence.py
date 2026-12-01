"""Synthetic checks for the sample evidence encoding and read boundary."""

from __future__ import annotations

import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parent))

import evidence  # noqa: E402
from contract import ContractError, Dataset, Package  # noqa: E402


class EvidenceHelperTests(unittest.TestCase):
    def setUp(self):
        base = Path(os.environ.get("CARGO_TARGET_TMPDIR", str(
            Path(__file__).resolve().parents[2] / "target" / "test-operator-sample")))
        base.mkdir(parents=True, exist_ok=True)
        # Preserve synthetic scratch files under the repository's no-deletion policy.
        self.root = Path(tempfile.mkdtemp(prefix="evidence-", dir=base))
        self.saved = self.root / "inspection.json"

    def read(self, raw):
        self.saved.write_bytes(raw)
        return evidence.read_evidence(self.saved)

    def refuses(self, function, reason=None):
        with self.assertRaises(ContractError) as caught:
            function()
        self.assertEqual((caught.exception.code, caught.exception.exit_code), ("FWASTE-REF-254", 4))
        if reason is not None:
            self.assertEqual(caught.exception.reason, reason)
        self.assertTrue(caught.exception.next_action)

    def test_canonical_bytes_sort_keys_escape_unicode_and_preserve_json_types(self):
        value = {"b": False, "a": [0, True, None, "é\n😀"]}
        expected = b'{"a":[0,true,null,"\\u00e9\\n\\ud83d\\ude00"],"b":false}'
        self.assertEqual(evidence.canonical_bytes(value), expected)
        self.assertNotEqual(evidence.canonical_bytes({"flag": False}),
                            evidence.canonical_bytes({"flag": 0}))
        self.assertNotEqual(evidence.canonical_bytes({"flag": True}),
                            evidence.canonical_bytes({"flag": 1}))

    def test_canonical_encoding_refuses_floats_coercions_and_surrogates(self):
        for value in (1.0, float("nan"), float("inf"), (1, 2), {1: "integer key"},
                      {False: "boolean key"}, {"value": "\ud800"}, object()):
            with self.subTest(kind=type(value).__name__):
                self.refuses(lambda: evidence.canonical_bytes(value))

    def test_digest_domains_match_independent_sha256_calculation(self):
        value = {"count": 1, "claim": False}
        expected_bytes = b'{"claim":false,"count":1}'
        hashes = []
        for kind in ("report", "derivation", "evidence"):
            domain = b"fwaste-operator-sample-evidence-v1:" + kind.encode("ascii") + b"\0"
            actual = evidence.digest(kind, value)
            self.assertEqual(actual, hashlib.sha256(domain + expected_bytes).hexdigest())
            hashes.append(actual)
        self.assertEqual(len(set(hashes)), 3)
        self.refuses(lambda: evidence.digest("unregistered-kind", value))

    def test_derivation_excludes_only_exact_top_level_execution_fields(self):
        report = {"received_at": "receipt", "authorization_sha256": "grant",
                  "as_known_at": "cut", "claim": False,
                  "nested": {"received_at": "domain observation", "authorization_sha256": "domain evidence"}}
        derived = evidence.derivation_report(report)
        self.assertEqual(derived, {"as_known_at": "cut", "claim": False, "nested": report["nested"]})
        self.assertEqual(set(report), {"received_at", "authorization_sha256", "as_known_at", "claim", "nested"})

    def test_closed_evidence_binds_physical_inventory_and_both_report_views(self):
        datasets = {
            "z-links": Dataset({"kind": "links"}, [{"id": "synthetic-link"}], "1" * 64),
            "a-tickets": Dataset({"kind": "tickets"}, [{"id": "synthetic-ticket"},
                                                          {"id": "synthetic-ticket"}], "2" * 64),
        }
        package = Package({}, "3" * 64, "4" * 64, datasets, "2026-12-01T00:00:00Z")
        report = {"received_at": package.received_at, "authorization_sha256": package.authorization_sha256,
                  "manifest_sha256": package.manifest_sha256, "physical_rows": 3, "claim": False}
        result = evidence.build_evidence(package, report, {"format": "synthetic-test-semantics"})
        self.assertEqual(set(result), {"format", "manifest_sha256", "input_inventory", "semantic_manifest",
                                       "report_sha256", "derivation_sha256", "evidence_sha256"})
        self.assertEqual(result["input_inventory"], [
            {"dataset_id": "a-tickets", "kind": "tickets", "rows": 2, "sha256": "2" * 64},
            {"dataset_id": "z-links", "kind": "links", "rows": 1, "sha256": "1" * 64},
        ])
        for kind, value, field in (
            ("report", report, "report_sha256"),
            ("derivation", {key: value for key, value in report.items()
                            if key not in {"received_at", "authorization_sha256"}}, "derivation_sha256"),
            ("evidence", {key: value for key, value in result.items() if key != "evidence_sha256"}, "evidence_sha256"),
        ):
            raw = json.dumps(value, ensure_ascii=True, sort_keys=True, separators=(",", ":")).encode("ascii")
            expected = hashlib.sha256(b"fwaste-operator-sample-evidence-v1:" + kind.encode("ascii") + b"\0" + raw)
            self.assertEqual(result[field], expected.hexdigest())

    def test_semantic_manifest_hashes_exact_fixed_local_source_bytes(self):
        names = ("analysis.py", "billing.py", "contract.py", "evidence.py",
                 "inspect_sample.py", "placement.py", "replay.py")
        raw = {name: ("synthetic source bytes for " + name + "\r\n").encode("ascii") for name in names}
        for name, value in raw.items():
            (self.root / name).write_bytes(value)
        (self.root / "unlisted.py").write_bytes(b"unlisted synthetic bytes")
        with patch.object(evidence, "CODE_DIRECTORY", self.root):
            result = evidence.semantic_manifest()
        self.assertEqual(set(result), {"format", "canonical_profile", "runtime", "source_files", "derivation_exclusions"})
        self.assertEqual(result["format"], "fwaste-operator-sample-semantics-v1")
        self.assertEqual(result["canonical_profile"], "json-ascii-sorted-compact-integer-v1")
        self.assertEqual(result["runtime"], {"implementation": "cpython", "version": list(sys.version_info)})
        self.assertEqual(result["derivation_exclusions"], ["authorization_sha256", "received_at"])
        self.assertEqual(result["source_files"], [
            {"path": name, "sha256": hashlib.sha256(raw[name]).hexdigest()} for name in names
        ])

    def test_reader_accepts_full_json_object_and_refuses_ambiguous_numbers_or_keys(self):
        result = self.read(b'{"report":{"flag":false,"count":0,"claim":true,"other":1}}\n')
        self.assertIs(result["report"]["flag"], False)
        self.assertIs(type(result["report"]["count"]), int)
        for raw in (b'{"key":1,"key":2}', b'{"nested":{"key":1,"key":2}}',
                    b'{"value":1.0}', b'{"value":1e0}', b'{"value":NaN}',
                    b'{"value":Infinity}', b'{"value":"\\ud800"}', b'[]',
                    b'{} {}', b'{"bad":"\xff"}'):
            with self.subTest(raw=raw):
                self.refuses(lambda: self.read(raw))

    def test_reader_and_encoder_enforce_depth_node_and_integer_bounds(self):
        with patch.object(evidence, "MAX_JSON_DEPTH", 3):
            self.assertEqual(self.read(b'{"x":[[]]}'), {"x": [[]]})
            self.refuses(lambda: self.read(b'{"x":[[[]]]}'), "evidence_depth_limit")
            self.refuses(lambda: evidence.canonical_bytes({"x": [[[]]]}), "evidence_depth_limit")
        with patch.object(evidence, "MAX_JSON_NODES", 5):
            self.assertEqual(self.read(b'{"x":[1,2]}'), {"x": [1, 2]})
            self.refuses(lambda: self.read(b'{"x":[1,2,3]}'), "evidence_node_limit")
            self.refuses(lambda: evidence.canonical_bytes({"x": [1, 2, 3]}), "evidence_node_limit")
        largest = b"9" * 128
        self.assertEqual(self.read(b'{"value":' + largest + b'}')["value"], int(largest))
        self.refuses(lambda: self.read(b'{"value":' + largest + b'9}'), "evidence_integer_limit")
        self.refuses(lambda: evidence.canonical_bytes(10 ** 128), "evidence_integer_limit")

    def test_byte_budget_applies_to_raw_files_and_canonical_escapes(self):
        with patch.object(evidence, "MAX_EVIDENCE_BYTES", 8):
            self.assertEqual(evidence.canonical_bytes("é"), b'"\\u00e9"')
            self.refuses(lambda: evidence.canonical_bytes("😀"), "evidence_byte_limit")
            self.refuses(lambda: self.read(b'{"oversize":true}'), "byte_limit")

    def test_reader_refuses_leaf_and_parent_symlinks_and_nonregular_files(self):
        self.saved.write_bytes(b'{"fixture":true}')
        leaf = self.root / "alias.json"
        leaf.symlink_to(self.saved)
        parent = self.root / "alias-directory"
        parent.symlink_to(self.root, target_is_directory=True)
        fifo = self.root / "pipe.json"
        os.mkfifo(fifo)
        self.refuses(lambda: evidence.read_evidence(leaf), "input_unavailable")
        self.refuses(lambda: evidence.read_evidence(parent / self.saved.name), "input_unavailable")
        self.refuses(lambda: evidence.read_evidence(fifo), "non_regular_file")
        self.refuses(lambda: evidence.read_evidence(self.root), "non_regular_file")


if __name__ == "__main__":
    unittest.main()
