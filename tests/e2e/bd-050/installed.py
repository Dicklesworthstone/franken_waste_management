"""Exercise all seven installed W0 verbs against this checkout's public release in Sim."""
import argparse
import csv
import json
import os
import shlex
import sys
import time
import uuid
from collections import Counter
from fractions import Fraction
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
from check import BUILD, MRF, ROOT, binding_mismatch, canonical, digest, distinct, expected, require
import harness
from step_log import capture_steps

CUT = "2026-01-01T00:00:00Z"
CONTEXT = ["--world", "sim", "--as-of", CUT]
REFERENCE = [*CONTEXT, "wastedb", "bundle", "check", "--reference"]
WRONG = "sha256:" + "0" * 64
FLAGS = {"billing_entitlement_determination", "capacity_disclosure_claim", "competition_law_clearance_claim",
         "emissions_report_claim", "engineering_signoff", "execution_authorized", "regulatory_compliance_claim",
         "waste_acceptance_determination"}


def select(row, fields):
    return {key: row[key] for key in fields.split()}


def reports():
    """Project the source tables directly, including every exposed claim and index link."""
    source = expected()
    build = source[BUILD]
    claims = {}
    for name in build["pack_files"]:
        with (ROOT / "wastedb/packs/waste-v1" / name).open(encoding="utf-8", newline="") as stream:
            for row in csv.DictReader(stream, delimiter="\t"):
                claims[row["claim_id"]] = row
    ext = json.loads((ROOT / "wastedb/sidecar/wastedb-ext.json").read_bytes(), object_pairs_hook=distinct)
    fields = "claim_id material_id family property basis axis value unit evidence_class licence_tier"
    catalog = [select(claims[k], fields) for k in sorted(claims)]
    families = Counter(c["family"] for c in catalog)
    links = [dict(select(claims[e["claim_id"]], "claim_id material_id basis"), payload=e["payload"])
             for e in ext["entries"] if e["kind"] == "market_index_link"]
    group, = ext["closure_groups"]
    members = [select(claims[k], "claim_id material_id value unit basis") for k in group["member_claim_ids"]]
    require(sum(Fraction(c["value"]) for c in members) == 1, "the public mix must close exactly")
    closure = dict(select(group, "group_id basis other_member_claim_id allow_renormalization"),
                   members=members, exact_sum="1")
    removal = dict(source[MRF])
    removal.pop("bundle_digest")
    residual = {c["material_id"]: c["residual_kg"] for c in removal["components"]}
    removal.update(evidence_class="Estimated", gas_stp="273.15K,101.325kPa", paper_capture_fraction="3/5",
                   other_residual_kg=residual["msw_other"],
                   paper_residual_fraction=str(Fraction(residual["msw_paper"]) / Fraction(removal["residual_total_kg"])))
    report = dict(kind="report", bundle_digest=build["bundle_digest"])
    files = dict(report, **select(build, "pack_files pack_root_digest sidecar_root_digest"))
    inventory = select(build, "total_claims total_sidecar_items sidecar_share_bps")
    return {
        "pack": dict(files, **inventory, families=families, **select(ext, "schema_version evaluator_version")),
        "parity": dict(files, total_claims=len(claims), passes=2, deterministic=True),
        "bundle check": dict(files, total_claims=len(claims), sidecar_entries=len(ext["entries"]),
                             closure_groups=1, sidecar_share_bps=build["sidecar_share_bps"],
                             deterministic=True, binding_verified=True, within_sidecar_cap=True,
                             max_w0_sidecar_share_bps=4000),
        "sidecar-share": dict(report, **inventory, max_w0_sidecar_share_bps=4000, within_cap=True),
        "links": dict(report, link_count=len(links), links=links, prices_in_packs=0),
        "query": dict(report, mode="catalog", claim_count=len(claims), claims=catalog),
        "query --closure": dict(report, mode="closure", closure_groups=[closure], mrf_paper_removal_oracle=removal),
        "upstream-diff": dict(files, families=families, clean=True, scope="local_pack_schema", upstream_compared=False,
                              schema_conformance="matdb-tsv-13col-si-only", evidence_ceiling="Estimated",
                              json_manifests_found=0, prices_in_packs=0),
    }


def exercise(call):
    wanted = reports()
    binding = wanted["bundle check"]
    pins = {"FWASTE_WASTEDB_EXPECTED_BUNDLE": binding["bundle_digest"],
            "FWASTE_WASTEDB_EXPECTED_SIDECAR": binding["sidecar_root_digest"]}
    for command, report in wanted.items():
        step = command.replace(" --", "-").replace(" ", "-")
        args = [*CONTEXT, "wastedb", *command.split()]
        reply = call(step, args, pins, 0)
        require(canonical(reply["result"]) == canonical(report), f"{step} disagrees with the public W0 tables")

    for key, command in (("FWASTE_WASTEDB_EXPECTED_BUNDLE", "links"),
                         ("FWASTE_WASTEDB_EXPECTED_SIDECAR", "query --closure")):
        label = "wrong-" + key.rsplit("_", 1)[1].lower()
        changed = dict(pins, **{key: WRONG})
        reply = call(label, [*CONTEXT, "wastedb", *command.split()], changed, 8)
        # Both variants contain all three digests. Check the position of each pin.
        cause = binding_mismatch(binding, changed["FWASTE_WASTEDB_EXPECTED_BUNDLE"],
                                 changed["FWASTE_WASTEDB_EXPECTED_SIDECAR"])
        action = dict(kind="cmd", argv=["fwaste", *REFERENCE],
                      why="Verify the packaged W0 reference and compare the configured pins. Set FWASTE_WASTEDB_ROOT "
                          "to the verified directory containing packs and sidecar before retrying.")
        refusal = dict(code="FWASTE-REF-513", exit=8, cause=cause, next=action, retry="after_input_change", evidence=[])
        require(reply["result"] is None and canonical(reply["refusals"]) == canonical([refusal])
                and reply["next_actions"] == [action], f"{label} failed to withhold or offer a safe read")
        # Follow the exact remedy under the same mismatched pins, with no output destination.
        ref = call(label + "-reference", reply["next_actions"][0]["argv"][1:], changed, 0)["result"]
        expected_ref = dict(binding, source="packaged_w0_reference", matches_configured_pins=False,
                            active_root_checked=False, written_root=None, root_variable="FWASTE_WASTEDB_ROOT",
                            pack_directory="packs/waste-v1", sidecar_file="sidecar/wastedb-ext.json",
                            recovery="This release differs from the configured pins. Obtain the matching packs "
                                     "and sidecar from the release owner. Keep the original pins.")
        require(canonical(ref) == canonical(expected_ref), f"{label} changed the release, pins or recovery")


def command(binary, args, pins):
    # Record both pins, including the deliberately incorrect one in each negative control.
    return ["env", "FWASTE_WASTEDB_ROOT=wastedb", *(f"{k}={v}" for k, v in pins.items()), str(binary), *args]


def response(name, args, status, rc, out):
    env, line = harness.envelope_of(out)
    require(env and out == (line + "\n").encode(), f"{name} expected one envelope")
    codes, actions = harness.evidence(env)
    verb = ".".join(a for a in args[len(CONTEXT):] if not a.startswith("--"))
    metadata = {k: v for k, v in env.items() if k not in {"result", "refusals", "next_actions"}}
    expected_meta = dict(fmt="FMT-ENV-1", verb=verb, exit=status, ok=status == 0, as_of=CUT, world="sim",
                         principal=None, mandate=None, receipts=[], determinism="bitwise", plan_digest=None,
                         no_claim=dict.fromkeys(FLAGS, False))
    require(rc == status and not harness.status_error(env, rc, codes)
            and canonical(metadata) == canonical(expected_meta)
            and (status != 0 or env["next_actions"] == env["refusals"] == []),
            f"{name} changed status, context or claim scope")
    return env, codes, actions


def main(binary, run_id):
    require(run_id.strip(), "run id must not be blank")
    # The runner owns captures. No operator root, authorization or private files are needed.
    capture = os.environ.get("FWASTE_E2E_CAPTURE")
    for key in list(os.environ):
        if key.startswith("FWASTE_"):
            del os.environ[key]
    os.chdir(ROOT)
    lines, outputs = [], {}

    def call(name, args, pins, status):
        argv = command(binary, args, pins)
        start = time.monotonic_ns()
        rc, out, err, late = harness.run(argv, 20, input_bytes=b"")
        ms = (time.monotonic_ns() - start) // 1_000_000
        outputs[name] = out
        require(not late and not err, f"{name} exit {rc}, stderr {err[-160:]!r}")
        env, codes, actions = response(name, args, status, rc, out)
        lines.append(canonical(dict(log="ADR-VER-04", gate="GATE-MAT-01", bead="BD-050", run_id=run_id,
                                    step=name, command=shlex.join(argv), exit_code=rc, duration_ms=ms,
                                    envelope_digest=digest(out), refusal_codes=codes, next_actions=actions)).decode())
        return env

    try:
        exercise(call)
        if capture is not None:
            os.environ["FWASTE_E2E_CAPTURE"] = capture
        capture_steps(lines, outputs)
    except (ValueError, KeyError, TypeError, OSError, ArithmeticError, AttributeError, RecursionError):
        if outputs:
            print(next(reversed(outputs.values())).decode(errors="replace"), file=sys.stderr)
        raise
    print(*lines, sep="\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, required=True, help="path to an installed fwaste executable")
    try:
        main(parser.parse_args().binary.resolve(), os.environ.get("FWASTE_E2E_RUN_ID", "w0-" + uuid.uuid4().hex))
    except (ValueError, KeyError, TypeError, OSError, ArithmeticError, AttributeError, RecursionError) as exc:
        print(f"W0 installation check failed. {exc}. Check the binary and rerun against the same release.",
              file=sys.stderr)
        sys.exit(8)
