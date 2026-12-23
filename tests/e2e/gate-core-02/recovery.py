"""Follow emitted W0 remedies outside the checkout, then retry the affected operations.

This covers four incident types. It does not certify the entire Appendix I catalog.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shlex
import sys
import time
import uuid

E2E = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(E2E))
import harness

CUT = "2026-12-02T00:00:00Z"
CONTEXT = ["--world", "shadow", "--principal", "reviewer", "--as-of", CUT]
CHECK = ["wastedb", "bundle", "check"]
REFERENCE = [*CHECK, "--reference"]
QUERY = ["wastedb", "query", "--closure"]
DENSITY = ["units", "convert", "--from", "133.5 kg", "--to", "m3 loose",
           "--density", "bd.msw.loose"]


def require(ok, message):
    if not ok:
        raise ValueError(message)


def exercise(binary, work):
    run = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
    require(run.strip(), "missing run id")
    work.mkdir()
    empty = work / "empty"
    empty.mkdir()
    os.chdir(empty)
    for key in list(os.environ):
        if key.startswith("FWASTE_"):
            del os.environ[key]
    os.environ.update(HOME=str(empty), TMPDIR=str(empty))
    missing = work / "absent"
    active = work / "W0 copy"
    last = None

    def call(name, args, root=missing, *, pin=None, expect=0, refusal=None):
        nonlocal last
        env_vars = [f"FWASTE_WASTEDB_ROOT={root}"]
        if pin:
            env_vars.append("FWASTE_WASTEDB_EXPECTED_" + pin + "=sha256:" + "0" * 64)
        argv = ["env", *env_vars, str(binary), *args]
        start = time.monotonic_ns()
        status, out, err, expired = harness.run(argv, 45, input_bytes=b"")
        duration = (time.monotonic_ns() - start) // 1_000_000
        last = None
        last, printed = harness.envelope_of(out)
        require(not expired and last and out == (printed + "\n").encode(),
                f"{name} expected one complete envelope, exit {status}, stderr {err[-300:]!r}")
        codes, actions = harness.evidence(last)
        row = dict(log="ADR-VER-04", gate="GATE-CORE-02", bead="BD-014", run_id=run, step=name,
                   command=shlex.join(argv), exit_code=status, duration_ms=duration,
                   envelope_digest="sha256:" + hashlib.sha256(out).hexdigest(),
                   refusal_codes=codes, next_actions=actions)
        print(json.dumps(row, separators=(",", ":")), flush=True)
        require(last["fmt"] == "FMT-ENV-1" and not harness.status_error(last, status, codes)
                and status == expect and codes == ([f"FWASTE-REF-{refusal}"] if refusal else []),
                f"{name} wrong exit or refusal {status} {codes}")
        require((last["world"], last["principal"], last["as_of"]) == ("shadow", "reviewer", CUT)
                and len(last["no_claim"]) == 8 and all(v is False for v in last["no_claim"].values()),
                f"{name} lost context or elevated a claim")
        if refusal:
            item = last["refusals"][0]
            require(item["exit"] == expect and item["cause"] and actions == [item["next"]]
                    and actions[0]["why"].strip(), f"{name} inconsistent recovery")
        return last

    def follow(name, args, refusal, root=missing, pin=None):
        env = call(name, [*CONTEXT, *args], root, pin=pin, expect=3 if refusal == 105 else 8,
                   refusal=refusal)
        require(args == ["doctor"] or env["result"] is None, f"{name} leaked a result")
        next_step = env["refusals"][0]["next"]
        require(next_step["kind"] == "cmd" and next_step["argv"] == ["fwaste", *CONTEXT, *REFERENCE],
                f"{name} unexpected remedy {next_step}")
        # Only the executable path is supplied by the runner. No appended arguments or pin changes.
        r = call(name + "-follow", next_step["argv"][1:], root, pin=pin)["result"]
        require(r["source"] == "packaged_w0_reference" and r["active_root_checked"] is False
                and r["written_root"] is None and r["matches_configured_pins"] is (pin is None)
                and r["total_claims"] == 97 and r["sidecar_share_bps"] == 2680 and r["recovery"],
                f"{name} no usable reference or pin diagnosis")
        return r

    try:
        reference = follow("missing-doctor", ["doctor"], 205)
        for name, args in [("missing-bundle", CHECK), ("missing-density", DENSITY)]:
            require(follow(name, args, 205) == reference, f"{name} reference changed")
        extract = [*CONTEXT, *REFERENCE, "--out", str(active)]
        call("plan-new-copy", ["--plan", *extract])
        require(not missing.exists() and not active.exists(), "diagnostics wrote a pack")
        report = call("write-new-copy", extract)["result"]
        require(report["written_root"] == str(active), "wrong extraction path")
        original = E2E.parents[1] / "wastedb"
        files = [*sorted((original / "packs/waste-v1").glob("*.tsv")),
                 original / "sidecar/wastedb-ext.json"]
        expected = {p.relative_to(original): p.read_bytes() for p in files}
        actual = {p.relative_to(active): p.read_bytes() for p in active.rglob("*") if p.is_file()}
        require(len(expected) == 6 and actual == expected, "wrong pack or sidecar bytes")
        selected = call("selected-copy", [*CONTEXT, *CHECK], active)["result"]
        require(all(selected[key] == reference[key] == report[key]
                    for key in ["pack_root_digest", "bundle_digest", "sidecar_root_digest"]),
                "reference and active copy disagree")
        doctor = call("retry-doctor", [*CONTEXT, "doctor"], active)["result"]
        require(doctor["healthy"] and doctor["checks"]["pins"]["wastedb"] == selected,
                "doctor did not verify the recovered release")
        density = call("retry-density", [*CONTEXT, *DENSITY], active)["result"]
        require(density["representation"]["value"]["amount"] == "1", "unexpected conversion")
        for pin in ("BUNDLE", "SIDECAR"):
            name = pin.lower()
            follow(name + "-density", DENSITY, 513, active, pin)
            follow(name + "-query", QUERY, 513, active, pin)
            target = work / ("reject-" + name)
            refused = call(name + "-write", [*CONTEXT, *REFERENCE, "--out", str(target)],
                           active, pin=pin, expect=8, refusal=513)
            require(not target.exists() and refused["next_actions"][0]["kind"] == "human",
                    f"{name} wrong pin allowed extraction or loops back to itself")

        table = active / "packs/waste-v1/msw_composition_2018.tsv"
        data = table.read_bytes()
        require(data.count(b"\t0.231\t") == 1, "expected the 2018 paper fraction")
        damaged = data.replace(b"\t0.231\t", b"\t0.232\t")
        table.write_bytes(damaged)
        require(follow("unclosed", QUERY, 105, active) == reference, "wrong closure recovery")
        call("no-overwrite", extract, expect=8, refusal=513)
        require(table.read_bytes() == damaged, "existing pack overwritten")
        clean = work / "recovered"
        call("extract-clean", [*CONTEXT, *REFERENCE, "--out", str(clean)])
        r = call("retry-closure", [*CONTEXT, *QUERY], clean)["result"]
        require(r["bundle_digest"] == selected["bundle_digest"] and r["closure_groups"]
                and all(g["exact_sum"] == "1" and g["allow_renormalization"] is False
                        for g in r["closure_groups"]), "recovery failed to restore exact closure")

        approved = E2E / "gate-decide-01-m0-arm/e124.json"
        profile = json.loads(approved.read_bytes())
        del profile["determination"]
        unsigned = work / "unapproved.json"
        unsigned.write_text(json.dumps(profile), encoding="utf-8")
        quote = [*CONTEXT, "quote", "special", "--profile"]
        refused = call("unapproved", [*quote, str(unsigned)], expect=3, refusal=808)
        action = refused["next_actions"][0]
        require(action["kind"] == "human" and not action["argv"] and "authorized" in action["why"]
                and refused["result"] is None, "quote must defer to an authorized reviewer")
        # Positive control only. The gate cannot grant a determination.
        card = call("approved-fixture", [*quote, str(approved)])["result"]
        require(card["verdict"] == "indeterminate", "lost the E124 uncertainty")
        require(not missing.exists() and not any(empty.iterdir()), "unrequested writes")
    except (ValueError, KeyError, IndexError, TypeError, OSError):
        if last:
            print("last envelope", json.dumps(last), file=sys.stderr)
            print("next actions", last.get("next_actions"), file=sys.stderr)
        raise


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path, help="new scratch directory")
    parser.add_argument("--binary", required=True, type=Path)
    options = parser.parse_args()
    try:
        exercise(options.binary.resolve(strict=True), options.work.absolute())
    except (ValueError, KeyError, IndexError, TypeError, OSError) as error:
        print("recovery check failed", error, file=sys.stderr)
        sys.exit(8)
