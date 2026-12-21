"""BD-136 differential replay. Real processes, synthetic source packages only."""
import csv
from hashlib import file_digest, sha256
from hmac import compare_digest
import io
import json
import os
from pathlib import Path
import shlex
import subprocess
import sys
import tempfile
import time

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/e2e"))
from step_log import distinct

OWNER = ROOT / "tools/operator_sample"
FIXTURES = OWNER / "fixtures"
PYTHON = [sys.executable, "-I", "-B"]
TON = 907_184_740_000


def check(ok, reason):
    if not ok:
        raise ValueError(reason)


def encoded(value):
    return json.dumps(value, sort_keys=True, ensure_ascii=True, separators=(",", ":")).encode("ascii")


def sealed_digest(body):
    return sha256(b"fwaste-mapped-comparison-v1:receipt\0" + encoded(body)).hexdigest()


def decoded(raw):
    try:
        return json.loads(raw, object_pairs_hook=distinct)
    except (UnicodeError, json.JSONDecodeError) as exc:
        raise ValueError("invalid JSON in synthetic evidence") from exc


def save(path, raw):
    with path.open("xb") as f:
        f.write(raw)
    return path


def variant(work, name):
    """Derive only synthetic test grants. Never copy an operator package."""
    source = FIXTURES / ("synthetic-billing-window" if name in ("window", "omitted") else "synthetic-month")
    original = source / "package"
    manifest = decoded((original / "manifest.json").read_bytes())
    grant = decoded((source / "authorization.json").read_bytes())
    check(manifest["provenance"] == "synthetic" and grant["tenant_id"] == "synthetic-tenant",
          "expected synthetic source")
    dest = work / name / "package"
    dest.mkdir(mode=0o700, parents=True)
    manifest["extracted_at"] = "2026-12-01T04:00:00Z"
    manifest["sample_id"] = "synthetic-" + name
    if name == "swapped":
        manifest["format"] = "fwaste-operator-sample-v2"
    for spec in manifest["files"]:
        path = original / spec["path"]
        raw = path.read_bytes()
        check(compare_digest(sha256(raw).hexdigest(), spec["sha256"]), "fixture has changed")
        if name == "window" and spec["kind"] == "invoices":
            # Exactly at the exclusive posting end. The second row was
            # known one microsecond too late, despite a November posting.
            raw = raw.rstrip(b"\r\n") + (
                b"\nI-end,other,other,other-1,service,777,2026-12-01T02:00:00Z,2026-12-01T02:00:00Z\n"
                b"I-future,other,other,other-2,service,888,2026-11-20T00:00:00Z,2026-11-30T21:00:00.000001-05:00\n")
            spec["rows"] += 2
        elif name == "omitted" and spec["kind"] == "invoices":
            # A related credit known exactly at the exclusive posting end
            # blocks only the applicable case. Missing agreement is a wildcard.
            raw = raw.rstrip(b"\r\n") + (
                b"\nI-end,account-under,,INV-under,credit,-7,2026-12-01T02:00:00Z,2026-12-01T02:00:00Z\n")
            spec["rows"] += 1
        elif name == "omitted" and spec["kind"] == "stops":
            raw = raw.rstrip(b"\r\n") + b"\nS-extra,account-over,agreement-over,1\n"
            spec["rows"] += 1
        elif name == "swapped" and spec["kind"] == "links":
            rows = list(csv.DictReader(io.StringIO(raw.decode())))
            for row in rows:
                row.update(revision="a", supersedes="", status="active")
            # Exchange two links without changing either degree histogram.
            for old, target in ((rows[0], "T2"), (rows[3], "T1")):
                rows.append(dict(old, revision="b", supersedes="a", right_id=target,
                                 known_at="2026-11-30T19:00:00-05:00"))
            rows.append(dict(rows[1], id="L-repeat", method="attested"))
            rows.append(dict(rows[0], id="L-cut", known_at="2026-12-01T00:00:00.000001Z"))
            rows.append(dict(rows[0], id="L-withdrawn"))
            rows.append(dict(rows[-1], revision="b", supersedes="a", status="void"))
            spec["columns"].update({k: k for k in ("revision", "status", "supersedes")})
            sink = io.StringIO(newline="")
            writer = csv.DictWriter(sink, list(rows[0]), lineterminator="\n")
            writer.writeheader()
            writer.writerows(rows)
            raw = sink.getvalue().encode()
            spec["rows"] = len(rows)
        elif name == "control":
            manifest["controls"][0]["amount"] = "34"
        elif name == "estimated" and spec["kind"] == "tickets":
            spec["defaults"]["scale_class"] = "Estimated"
        spec["sha256"] = sha256(raw).hexdigest()
        if name == "changed" and spec["kind"] == "tickets":
            raw = raw.replace(b",12,2,10", b",13,2,11")
        save(dest / spec["path"], raw)
    if name == "changed":
        # Preserve the original manifest and scope. Only the reviewed bytes changed.
        save(dest / "manifest.json", (original / "manifest.json").read_bytes())
        save(dest.parent / "authorization.json", (source / "authorization.json").read_bytes())
    else:
        raw = encoded(manifest)
        save(dest / "manifest.json", raw)
        grant.update(sample_id=manifest["sample_id"], manifest_sha256=sha256(raw).hexdigest())
        save(dest.parent / "authorization.json", encoded(grant))
    return dest.parent


def assert_result(name, result):
    body = result.copy()
    seal = body.pop("receipt_sha256")
    check(compare_digest(seal, sealed_digest(body)), "incorrect receipt digest")
    check(result["status"] == "agreed" and result["provenance"] == "synthetic"
          and result["scope"] == "tenant_only" and result["controls_reconciled"] is (name != "control")
          and all(result[k] is False for k in ("field_checkpoint_met", "production_admission_performed",
                   "owner_consent_verified", "independent_attestation", "validates_financial_lift"))
          and len(result["no_claim"]) == 8 and all(v is False for v in result["no_claim"].values()),
          "authority or control scope changed")
    check(len(result["compared"]) == 11 and result["unsupported"]["owner_report"] == ["account_mass_intervals"]
          and "billed_lifts_from_line_count" in result["unsupported"]["both"], "comparison scope changed")
    counts = result["row_accounting"]
    if name in ("month", "swapped", "control"):
        check([counts["tickets"][k] for k in ("input", "duplicate", "superseded", "voided", "active")]
              == [7, 1, 2, 1, 3], "ticket revisions")
        check(result["controls"][0]["actual"] == str(35 * TON)
              and result["controls"][0]["residual"] == str(TON if name == "control" else 0)
              and result["controls"][1]["actual"] == "165000000", "native controls")
        check(sorted(int(r["amount_micro"]) for r in result["invoices"]) == [-10_000_000, 25_000_000, 150_000_000],
              "a shared invoice or credit was counted incorrectly")
        joins = {j["kind"]: j for j in result["joins"]}
        links = joins["stop_ticket"]
        check((links["observed_pairs"], links["inferred_pairs"]) == (4, 2)
              and links["left"]["degree_histogram"] == {"0": 1, "1": 2, "2": 1}
              and links["right"]["degree_histogram"] == {"0": 1, "2": 2}
              and joins["service_invoice"]["right"]["unmatched"] == 1, "join population or degrees")
        check([c["difference_ug"] for c in result["placements"]].count("0") == 2
              and {c["mass_basis"] for c in result["placements"]} == {"AsReceived"}
              and [(c["placement_ug"], c["difference_ug"]) for c in result["placements"]
                   if c["status"] == "IncompleteObservations"] == [(None, None)],
              "unmatched placement was treated as zero")
        limits = [20, 30, 10] if name == "swapped" else [10, 30, 20]
        check([(r["account"], r["lo_ug"], r["hi_ug"]) for r in result["intervals"]]
              == [(f"account-{i}", "0", str(t * TON)) for i, t in enumerate(limits, 1)], "wrong shared loads")
        if name == "swapped":
            check((links["duplicate_evidence"], links["future_edges"], counts["links"]["voided"],
                   counts["links"]["superseded"]) == (1, 1, 1, 3), "relationship history")
        return
    native = 223 if name == "billing" else 198
    check(result["controls"][0]["actual"] == str(native * 1_000_000), "wrong posting-month control")
    cases = result["billing"]
    if name == "omitted":
        check([c["blockers"] for c in cases[:2]] ==
              [["unassigned_invoice_evidence"], ["unassigned_service_evidence"]]
              and counts["invoices"]["out_of_scope"] == 1 and counts["stops"]["active"] == 6,
              "an unlinked service or applicable out-of-window credit disappeared")
        first = [("IncompleteEvidence", None), ("IncompleteEvidence", None)]
    else:
        first = [("CustomerOwesCandidate", "-20000000"), ("OperatorOwesCandidate", "15000000")]
    check([(c["status"], c["difference_micro"]) for c in cases] == first + [
        ("Disputed", "20000000"), ("IncompleteEvidence", None), ("IncompleteEvidence", None)],
        "credit, dispute or missing evidence")
    check({(c["currency"], c["price_basis"]) for c in cases} == {("USD", "Contracted")}
          and sum(int(c["net_billed_micro"]) for c in cases if c["net_billed_micro"] is not None) == 223_000_000
          and sum(c["net_billed_micro"] is None for c in cases) == 1
          and sum(c["expected_micro"] is None for c in cases) == 1
          and cases[1]["net_billed_micro"] == "55000000" and len(cases[1]["invoices"]) == 3
          and sum(c["late_postings"] for c in cases) == (0 if name == "billing" else 3),
          "posting window or credit/refund changed")
    if name == "window":
        check([counts["invoices"][k] for k in ("input", "active", "supporting", "future", "out_of_scope")]
              == [8, 3, 3, 1, 1], "window end or subsecond knowledge boundary")


class Run:
    def __init__(self):
        self.run_id = os.environ["FWASTE_E2E_RUN_ID"]
        check(self.run_id.strip() and self.run_id != "local", "use a distinct run ID")
        self.reader = Path(os.environ["FWASTE_MAPPED_SAMPLE"]).resolve(strict=True)
        self.verify = Path(os.environ["FWASTE_KA_SELECT"]).resolve(strict=True)
        with self.reader.open("rb") as f:
            self.pin = file_digest(f, "sha256").hexdigest()
        (ROOT / "data").mkdir(mode=0o700, exist_ok=True)
        self.work = Path(tempfile.mkdtemp(prefix="bd-136-compare-", dir=ROOT / "data"))
        self.log = self.work / "steps.jsonl"
        self.seen = set()
        print("Synthetic evidence", self.work, file=sys.stderr)

    def step(self, name, args, code=0, refusal=None, reason=None):
        check(name not in self.seen, "repeated step")
        self.seen.add(name)
        cmd = [*PYTHON, *map(str, args)]
        start = time.monotonic_ns()
        response = subprocess.run(cmd, capture_output=True, timeout=120, cwd=ROOT, check=False)
        elapsed = (time.monotonic_ns() - start) // 1_000_000
        raw = response.stdout
        save(self.work / (name + ".json"), raw)
        result = decoded(raw)
        refusals = [r["code"] for r in result.get("refusals", [])]
        actions = result.get("next_actions", [])
        row = dict(log="ADR-VER-04", gate="GATE-FIELD-02", bead="BD-136", run_id=self.run_id,
                   step=name, command=shlex.join(cmd), exit_code=response.returncode, duration_ms=elapsed,
                   envelope_digest="sha256:" + sha256(raw).hexdigest(),
                   refusal_codes=refusals, next_actions=actions)
        line = encoded(row) + b"\n"
        with self.log.open("ab") as output:
            output.write(line)
        sys.stdout.buffer.write(line)
        sys.stdout.buffer.flush()
        if response.returncode != code:
            print(f"{name} last synthetic envelope", raw.decode("utf-8", errors="replace"), file=sys.stderr)
            for action in actions:
                print("Next action", action, file=sys.stderr)
        check(response.returncode == code and not response.stderr, f"{name} exit {response.returncode}, expected {code}")
        expected = [f"FWASTE-REF-{refusal}"] if refusal else []
        check(refusals == expected and bool(actions) == bool(expected), name + " refusal or next action")
        if refusal:
            check(result["status"] == "refused" and result["code"] == expected[0] and result["reason"] == reason
                  and result["refusals"][0]["exit"] == code and result["next"] == actions[0]
                  and set(result) == {"status", "reason", "code", "next", "next_actions", "refusals"},
                  name + " exposed data on failure")
        return result

    def compare(self, root, evidence, *, grant=None, pin=None):
        return [OWNER / "compare_readers.py", "--manifest", root / "package/manifest.json",
                "--authorization", grant or root / "authorization.json", "--evidence", evidence,
                "--reader", self.reader, "--reader-sha256", pin or self.pin]

    def examine(self, name, root):
        source = ["--manifest", root / "package/manifest.json", "--authorization", root / "authorization.json"]
        saved = self.step(name + "-inspect", [OWNER / "inspect_sample.py", "inspect", *source])
        evidence = self.work / (name + "-inspect.json")
        verified = self.step(name + "-owner-replay", [OWNER / "inspect_sample.py", "replay", *source,
                                                       "--evidence", evidence])
        check(verified["verification"]["computational_replay_verified"] is True
              and compare_digest(verified["verification"]["evidence_sha256"], saved["evidence"]["evidence_sha256"]),
              "owner inspection did not replay")
        args = self.compare(root, evidence)
        if name == "estimated":
            check(saved["report"]["ticket_quality"]["estimated"] == 3
                  and saved["report"]["ticket_totals"] == [], "estimated mass entered controls")
            self.step(name + "-unsupported", args, 4, 254, "unsupported_comparison")
            return None
        receipt = self.step(name + "-compare", args)
        assert_result(name, receipt)
        check(compare_digest(receipt["original_authorization_sha256"], saved["authorization_sha256"])
              and compare_digest(receipt["authorization_sha256"], saved["authorization_sha256"]),
              "grant changed at first comparison")
        replayed = self.step(name + "-recheck", [*args, "--replay", self.work / (name + "-compare.json")])
        check(encoded(receipt) == encoded(replayed), name + " comparison changed")
        return receipt

    def negatives(self):
        root = FIXTURES / "synthetic-month"
        evidence = self.work / "month-inspect.json"
        previous = self.work / "month-compare.json"
        grant = decoded((root / "authorization.json").read_bytes())
        renewal = encoded(dict(grant, grant_id="synthetic-renewal", reviewed_by="synthetic-new-reviewer"))
        renewed = save(self.work / "renewed-grant.json", renewal)
        result = self.step("renewal", [*self.compare(root, evidence, grant=renewed), "--replay", previous])
        assert_result("month", result)
        original = decoded(previous.read_bytes())
        check(compare_digest(result["original_authorization_sha256"], original["authorization_sha256"])
              and compare_digest(result["authorization_sha256"], sha256(renewal).hexdigest())
              and not compare_digest(result["authorization_sha256"], original["authorization_sha256"])
              and compare_digest(result["comparison_sha256"], original["comparison_sha256"]),
              "renewal changed evidence")
        for name, fields, code, refusal, reason in (
            ("revoked", {"revoked": True}, 7, 250, "authorization_revoked"),
            ("tenant", {"tenant_id": "other-tenant"}, 7, 705, "tenant_mismatch"),
            ("expired", {"expires_at": "2021-01-01T00:00:00Z"}, 5, 511, "authorization_expired"),
            ("write", {"capabilities": ["read_files", "write_files"]}, 7, 303, "write_capability"),
        ):
            path = save(self.work / (name + "-grant.json"), encoded(dict(grant, **fields)))
            # If either historical artifact were opened first, the missing
            # path would prevent the intended authorization refusal.
            args = self.compare(root, self.work / "absent", grant=path)
            self.step(name, [*args, "--replay", self.work / "absent"], code, refusal, reason)
        self.step("revoke-after-success",
                  [*self.compare(root, evidence, grant=self.work / "revoked-grant.json"),
                   "--replay", previous], 7, 250, "authorization_revoked")
        for phase in ("load", "inspection", "handoff", "launch", "final-read"):
            self.step("withdraw-" + phase, [Path(__file__).with_name("withdraw.py"), phase,
                                          self.work, self.reader, self.pin], 7, 250, "authorization_revoked")
        self.step("source-changed", self.compare(variant(self.work, "changed"), evidence),
                  8, 530, "digest_mismatch")
        self.step("reader-changed", self.compare(root, evidence, pin="0" * 64), 8, 530, "reader_pin_mismatch")
        self.step("other-population", [*self.compare(self.work / "swapped", self.work / "swapped-inspect.json"),
                                       "--replay", previous], 8, 530, "comparison_scope_changed")
        # Reseal the inspector's semantic manifest. File integrity alone
        # must not bless a different evaluator.
        saved = decoded(evidence.read_bytes())
        e = saved["evidence"]
        e["semantic_manifest"]["source_files"][0]["sha256"] = "1" * 64
        e.pop("evidence_sha256")
        e["evidence_sha256"] = sha256(b"fwaste-operator-sample-evidence-v1:evidence\0" + encoded(e)).hexdigest()
        altered = save(self.work / "altered-inspection.json", encoded(saved))
        self.step("owner-changed", self.compare(root, altered), 4, 254, "evidence_semantics_mismatch")
        for name in ("bounds", "claim", "fields", "grant", "comparator", "reader", "integrity"):
            receipt = decoded(previous.read_bytes())
            receipt.pop("receipt_sha256")
            reason = "comparison_replay_mismatch"
            if name == "bounds":
                receipt["intervals"][0]["hi_ug"] = str(20 * TON)
            elif name == "claim":
                receipt["field_checkpoint_met"] = True
            elif name == "fields":
                receipt["unsupported"]["both"] = []
            elif name == "grant":
                receipt["original_authorization_sha256"] = "a" * 64
            elif name in ("reader", "comparator"):
                receipt[name + "_sha256"] = "a" * 64
                reason = "comparison_scope_changed"
            else:
                reason = "comparison_integrity"
            # Reseal the full document. Recomputing the checksum alone must
            # never validate different results, scope or unsupported fields.
            receipt["receipt_sha256"] = "0" * 64 if name == "integrity" else sealed_digest(receipt)
            path = save(self.work / (name + "-receipt.json"), encoded(receipt))
            self.step("altered-" + name, [*self.compare(root, evidence), "--replay", path], 8, 530, reason)

    def exercise(self):
        observed = {}
        for name in ("month", "billing", "billing-window", "window", "swapped", "control", "omitted"):
            root = FIXTURES / ("synthetic-" + name) if name in ("month", "billing", "billing-window") \
                else variant(self.work, name)
            observed[name] = self.examine(name, root)
        check(observed["month"]["tickets"] == observed["swapped"]["tickets"]
              and observed["month"]["intervals"] != observed["swapped"]["intervals"],
              "equal native totals masked a changed account allocation")
        self.examine("estimated", variant(self.work, "estimated"))
        self.negatives()
        self.finish(53, "seven comparable populations and one unsupported sample")

    def finish(self, expected, scope):
        count = len(self.seen)
        check(count == expected, "incomplete comparison replay")
        checked = subprocess.run([self.verify, "--check-steps", self.run_id],
                                 input=self.log.read_bytes(), timeout=60, capture_output=True, check=True)
        check(decoded(checked.stdout) == {"steps": count}, "step count mismatch")
        print(f"Verified {count} steps across {scope}.", file=sys.stderr)


if __name__ == "__main__":
    os.umask(0o077)
    try:
        Run().exercise()
    except (KeyError, ValueError, TypeError, OSError, subprocess.SubprocessError) as error:
        print("BD-136 comparison failed.", error, file=sys.stderr)
        sys.exit(8)
