"""Synthetic adversarial checks for the public capture verifier. No private files required."""
import hashlib
import io
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import admission
import payload


class Admission(unittest.TestCase):
    def setUp(self):
        self.cut = "2026-12-01T01:02:03Z"
        self.record = dict(url="https://example.org/page", date="2026-12-01T01:02:01Z",
                           status=200, headers={"content-length": "3"}, bytes=3, body=b"abc",
                           sha256=hashlib.sha256(b"abc").hexdigest(), record_id="<urn:uuid:1>")
        self.one = self.snapshot()
        self.two = self.snapshot(record_id="<urn:uuid:2>", status=302, date=self.cut,
                                 body=b"xyz", sha256=hashlib.sha256(b"xyz").hexdigest())
        self.rows = [self.one, self.two]

    def snapshot(self, **changes):
        return admission.snapshot("epa.sample-fetch", "epa.sample", self.record | changes, self.cut)

    def verify(self, rows, **changes):
        result = dict(as_known_at=self.cut, count=len(rows), snapshots=rows)
        return admission.verify(result | changes, self.rows, self.cut)

    def test_refresh_uses_its_own_observation_and_never_inherits_baseline_rights(self):
        later = "2026-12-02T01:00:00Z"
        with self.assertRaises(payload.Refusal):
            admission.snapshot("record", "epa.sample", self.record, later)
        new = admission.snapshot("record", "epa.sample", self.record, later, refresh_pin="a" * 64)
        self.assertEqual(new["rights_ref"], "bd-002:" + "a" * 64 + "#epa.sample")
        self.assertFalse(new["baseline_immutable"])
        self.assertEqual(new["valid_from"], self.one["valid_from"])
        self.assertNotEqual(new["id"], self.one["id"])
        self.assertEqual(new["cas_digest"], self.one["cas_digest"])

    def test_identity_and_transport_status_do_not_merge_by_url(self):
        self.assertEqual(self.one["id"], "snap:87e6df684c74b704fe786573")
        self.assertEqual(self.one["valid_from"], "2026-12-01")
        self.assertEqual(self.one["known_from"], self.cut)
        self.assertNotEqual(self.one["retrieval_time"], self.cut)
        self.assertEqual(self.two["status"], "fetch_failed")
        self.assertNotEqual(self.one["id"], self.two["id"])
        receipt = self.verify(self.rows)
        self.assertEqual((receipt["snapshots"], receipt["failed_fetches"], receipt["bytes"]), (2, 1, 6))
        self.assertIs(receipt["export_authorized"], False)
        self.assertNotIn(b"example.org", admission.canonical(receipt))
        self.assertNotIn(b"content-length", admission.canonical(receipt))

    def test_full_metadata_is_bound_even_when_the_native_id_would_be_unchanged(self):
        for field in self.one:
            value = self.one[field]
            altered = 1 if value is True else str(value) + "!"
            with self.subTest(field=field), self.assertRaises(payload.Refusal) as caught:
                self.verify([self.one | {field: altered}, self.two])
            self.assertEqual(caught.exception.code, 531)
            self.assertNotIn("example.org", str(caught.exception))
            self.assertTrue(caught.exception.remedy)
        different = self.snapshot(headers={"set-cookie": "hidden"})
        self.assertEqual(self.one["id"], different["id"])
        self.assertNotEqual(admission.prefix([self.one]), admission.prefix([different]))

    def test_equal_body_sets_cannot_conceal_swapped_citations_or_multiplicity(self):
        def body(row):
            return {key: row[key] for key in ("payload_sha256", "cas_digest", "byte_len")}

        swapped = [self.one | body(self.two), self.two | body(self.one)]
        for rows in (swapped, self.rows[::-1], [self.one, self.one], self.rows[:1], self.rows * 2, []):
            with self.assertRaises(payload.Refusal):
                self.verify(rows)

    def test_time_and_count_types(self):
        for changes in (dict(count=2.0), dict(count=1), dict(as_known_at=self.record["date"])):
            with self.assertRaises(payload.Refusal):
                self.verify(self.rows, **changes)
        for date in ("2026-11-30T23:59:59Z", "2026-12-01T01:02:04Z"):
            with self.assertRaises(payload.Refusal):
                self.snapshot(date=date)

    def test_public_inventory_excludes_every_restricted_family(self):
        all_files = admission.public_sources()
        self.assertEqual(len(all_files), 9)
        self.assertEqual(admission.archives(True), {admission.COUNTS: "epa.ghgrp_hh_tt"})
        self.assertTrue(all(name.startswith("epa.") for name in all_files))
        self.assertEqual(set(payload.inventory()) - set(all_files),
                         {name for name, (_, item) in payload.inventory().items() if item["tier"] == "T3"})

    def test_citation_checks_identity_time_digest_and_response(self):
        page = dict(url=self.one["url"], captured_at=self.one["retrieval_time"], sha256=self.one["payload_sha256"])
        self.assertEqual(admission.locate([self.one], page), self.one)
        self.assertEqual(admission.locate(self.rows, page | {"record_id": "<urn:uuid:1>"}), self.one)
        for changes, code in (({}, 531), ({"record_id": "<wrong>"}, 253),
                              ({"record_id": "<urn:uuid:1>", "captured_at": self.cut}, 531),
                              ({"record_id": "<urn:uuid:1>", "sha256": "0" * 64}, 530),
                              ({"record_id": "<urn:uuid:2>", "captured_at": self.cut,
                                "sha256": self.two["payload_sha256"]}, 531)):
            with self.subTest(changes=changes), self.assertRaises(payload.Refusal) as caught:
                admission.locate(self.rows, page | changes)
            self.assertEqual(caught.exception.code, code)
            self.assertTrue(caught.exception.remedy)

    def test_rejects_elevated_claims_and_numeric_false(self):
        flags = dict.fromkeys(admission.FLAGS, False)
        context = dict(fmt="FMT-ENV-1", world="sim", determinism="bitwise", receipts=[],
                       verb="mirror.snapshots", ok=True, exit=0, as_of="2026-12-02T00:00:00Z",
                       result={"kind": "report", "count": 3},
                       next_actions=[], refusals=[],
                       mandate=None, principal=None, plan_digest=None, no_claim=flags)
        self.assertEqual(admission.check_context(context), {"count": 3})
        self.assertEqual(context["result"]["kind"], "report")
        for changes in (dict(world="live"), dict(mandate="yes"), dict(receipts=["ok"]), dict(no_claim={}),
                        dict(as_of=""), dict(export_authorized=True), dict(verb="mirror snapshots"),
                        dict(as_of="2026-12-02"), dict(as_of="2026-02-29T00:00:00Z"),
                        dict(as_of="2026-12-2T00:00:00Z"), dict(result=None), dict(result={}),
                        dict(result={"kind": "value"}), dict(verb=42),
                        dict(no_claim=flags | {"capacity_disclosure_claim": True}),
                        dict(no_claim=flags | {"execution_authorized": 0})):
            with self.assertRaises(payload.Refusal):
                admission.check_context(context | changes)

    def test_malformed_or_failed_envelopes_refuse_before_opening_a_capture(self):
        for data in (b"", b"{}", b"null\n", b"[]\n", b'{"ok":false}\n', b'{"ok":false,"ok":true}\n',
                     b"{}\n{}\n", b'{"ok":true,"result":NaN}\n', b"x" * ((8 << 20) + 1)):
            with self.assertRaises(payload.Refusal) as caught:
                admission.check(io.BytesIO(data), True)
            self.assertEqual((caught.exception.code, caught.exception.status), (531, 8))
