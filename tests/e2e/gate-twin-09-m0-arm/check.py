"""Check the actual BD-003 mirror responses before publishing the M0 step log."""
from datetime import datetime
from hashlib import sha256
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "tools/week1_capture"), str(ROOT / "tests/e2e")]
from admission import check_context, canonical, prefix
from payload import cas_hex
from step_log import capture_steps, distinct, parse_step, step_candidate, worker_outputs

HERE = "tests/e2e/gate-twin-09-m0-arm"
GATE = "GATE-TWIN-09"
FIRST = "2026-12-01T10:00:00Z"
LATER = "2026-12-01T10:00:01Z"
GRANT = "rights:epa.ghgrp_hh_tt@ry2023"
LINT = "lint-rights --store store --as-known-at "
USE = " --use internal_t1_lane"
PUT = " --file sample.csv --tier T1 --rights-ref " + GRANT + " --parser p1 --valid-from 2026-12-01 --known-from "


def calls():
    for theme in ("places", "transportation"):
        source = "overture." + theme
        yield "check_overture_" + theme, f"check-rights --rights-ref rights:{source}@2026-10 --source {source} --use commercial_internal", 0
    yield "refuse_eip_t1_lane", "check-rights --rights-ref rights:eip.ghgrp_ry2024@foia-2026 --source eip.ghgrp_ry2024" + USE, 252
    yield "refuse_private_aggregate_export", "check-rights --rights-ref rights:tenant.private_rates@v1 --source tenant.private_rates --use aggregate_external_export", 250
    yield "put_t1_snapshot", "put --store store --source epa.ghgrp_hh_tt --url https://epa.gov/ghgrp" + PUT + FIRST, 0
    yield "lint_clean_store", LINT + FIRST + USE, 0
    yield "refuse_crossed_theme", "check-rights --source overture.transportation --rights-ref rights:overture.places@2026-10 --use commercial_internal", 250
    yield "refuse_public_for_private", "check-rights --source tenant.private_rates --rights-ref " + GRANT + " --use aggregate_external_export", 250
    yield "refuse_crossed_release", "check-rights --source ms.building_footprints --rights-ref rights:ms.global_ml_building_footprints@current-cdla2 --use redistribute_derived_database", 250
    yield "stage_unmatched", "put --store store --source epa.lmop --url https://example.invalid/lmop" + PUT + LATER, 0
    yield "lint_unmatched", LINT + LATER, 250
    yield "lint_unmatched_for_use", LINT + LATER + USE, 250
    yield "refuse_mixed_catalog", "export-catalog --store store --as-known-at " + LATER + " --out denied", 250
    yield "earlier_store", LINT + FIRST + USE, 0


def registration():
    return dict(id="gate:" + GATE, gate=GATE, milestone="M0", rung="KA", timeout_secs=4000,
                argv=["bash", HERE + "/bd-003.sh"], **{"class": "exit"},
                inputs=[HERE + "/bd-003.sh", HERE + "/check.py", HERE + "/challenge.py", "tests/e2e/step_log.py",
                        "tools/week1_capture/admission.py", "tools/week1_capture/payload.py",
                        "tools/week1_capture/stage.py", "tools/week1_capture/warcread.py",
                        "tests/e2e/bd-037/fixture.rs", "ingest/crates/fwaste-mirror/src/catalog.rs",
                        "ingest/crates/fwaste-mirror/src/lib.rs",
                        "tests/e2e/bd-027/cargo_wait.sh", "registries/refusals.toml",
                        "crates/fwaste-wire/src/source.rs", "crates/fwaste-core/src/rights.rs",
                        "ingest/crates/fwaste-ingest/src/licence.rs",
                        "ingest/crates/fwaste-ingest/tests/gate_twin_09_m0.rs",
                        "ingest/crates/fwaste-mirror/tests/mirror_cli.rs"])


def require(ok, note):
    if not ok:
        raise ValueError(note)


def expected_failure(verb, command, code, unmatched):
    repair = ("Match the source, release and intended use to the registered grant. "
              "Run fwaste-mirror check-rights before using the data.")
    evidence = []
    if verb == "export-catalog":
        cause = "catalog requires matching registered release, source, tier and permitted local use"
        evidence = ["source=epa.lmop"]
        repair = ("Run fwaste-mirror lint-rights on the same store and cut. Check the source, registered release, "
                  "tier and local use before exporting a new catalog.")
    elif verb == "lint-rights":
        reason = f'rights reference "{GRANT}" does not name source "epa.lmop"'
        cause = "rights lint failed with 1 finding(s): " + reason
        evidence = [f"{unmatched} epa.lmop (FWASTE-REF-250): {reason}"]
    else:
        args = command.split()
        grant = args[args.index("--rights-ref") + 1]
        source = args[args.index("--source") + 1]
        if code == 252:
            cause = (f'source "{source}" release "eip-ghgrp-ry2024-foia-2026" is a T3 isolated copy '
                     '(e.g. FOIA) and cannot enter a T1 lane')
            evidence = ["rights_ref=" + grant]
            repair = ("Keep this release isolated. Check internal_t3_isolated_lane "
                      "with fwaste-mirror check-rights.")
        elif grant == "rights:tenant.private_rates@v1":
            cause = f'release "{grant}" is tenant_confidential; private series stays private even when aggregated'
        else:
            cause = f'rights reference "{grant}" does not name source "{source}"'
    return dict(code=f"FWASTE-REF-{code}", exit=7, cause=cause, evidence=evidence, retry="after_input_change",
                next=dict(kind="human", argv=[], why=repair))


def expected_snapshot(foreign):
    source = "epa.lmop" if foreign else "epa.ghgrp_hh_tt"
    at = LATER if foreign else FIRST
    url = "https://example.invalid/lmop" if foreign else "https://epa.gov/ghgrp"
    content = b"id,val\n1,10\n"
    digest = sha256(content).hexdigest()
    identity = "\0".join(["fwaste", "mirror_snapshot_id", "v1", source, url, digest,
                          "2026-12-01", at, "p1", "admitted", ""])
    return dict(id="snap:" + sha256(identity.encode()).hexdigest()[:24], rights_ref=GRANT,
                source=source, tier="T1", url=url, retrieval_time=at, known_from=at,
                known_from_secs=int(datetime.fromisoformat(at).timestamp()), valid_from="2026-12-01",
                parser_version="p1", byte_len=len(content), payload_sha256=digest, http_status=200,
                status="admitted", cas_digest="sha256:" + cas_hex(content), headers={},
                provenance=None, baseline_immutable=False)


def expected_policy(theme):
    road = theme == "transportation"
    notice = ("Overture Maps Foundation Transportation / OpenStreetMap contributors (ODbL)" if road else
              "Overture Maps Foundation Places (CDLA Permissive 2.0 / Apache 2.0 / CC0)")
    obligations = dict(
        route="isolated_open_road_odbl" if road else "standard_permissive",
        share_alike_odbl=road, open_geo_1_review_required=road,
        attributions=[notice], tenant_confidential=False, t3_isolated_lane=False)
    return dict(release="overture-2026-10", use="commercial_internal", theme=theme,
                licence="odbl" if road else "cdla_permissive_2",
                source="overture." + theme, rights_ref=f"rights:overture.{theme}@2026-10",
                obligations=obligations)


def check(stream, run):
    expected = list(calls())
    lines, outputs = worker_outputs(stream, "BD003-OUTPUT", {name for name, _, _ in expected})
    logs = [line.rstrip("\n") for line in lines if step_candidate(line)]
    require(run.strip() and len(logs) == len(expected) == len(outputs), "expected the complete release and lint run")
    require(list(outputs) == [name for name, _, _ in expected], "out-of-order worker responses")
    snapshots = []
    for line, (name, command, code) in zip(logs, expected, strict=True):
        row = parse_step(line, name)
        original = outputs[name]
        env = json.loads(original, object_pairs_hook=distinct)
        require(original == canonical(env) + b"\n",
                "noncanonical " + name)
        status = 7 if code else 0
        codes = [f"FWASTE-REF-{code}"] if code else []
        action = env["next_actions"]
        require(row == dict(log="ADR-VER-04", run_id=run, gate=GATE, bead="BD-003", step=name,
                            command="fwaste-mirror " + command, exit_code=status, refusal_codes=codes,
                            next_actions=action, envelope_digest="sha256:" + sha256(original).hexdigest()),
                "wrong log or response for " + name)
        verb = command.split()[0]
        result = check_context(env)
        clock = {"put": "2026-12-01T00:00:00Z", "export-catalog": LATER}.get(verb, "2026-12-02T00:00:00Z")
        require(env["verb"] == "mirror." + verb and env["as_of"] == clock
                and type(env["exit"]) is int and env["exit"] == status and env["ok"] is (not code)
                and [ref["code"] for ref in env["refusals"]] == codes,
                "wrong simulation or exit at " + name)
        if code:
            refusal = expected_failure(verb, command, code, snapshots[-1]["id"] if snapshots else None)
            require(result is None and canonical(env["refusals"]) == canonical([refusal])
                    and action == [refusal["next"]], "wrong refusal, grant or recovery at " + name)
            continue
        require(action == [] and result is not None, "missing report at " + name)
        if verb == "check-rights":
            report = expected_policy(name.removeprefix("check_overture_"))
        elif verb == "put":
            snapshots.append(expected_snapshot(name == "stage_unmatched"))
            report = dict(snapshot=snapshots[-1], prefix_digest=prefix(snapshots))
        else:
            report = dict(as_known_at=FIRST, snapshots_checked=1, findings=[])
        require(canonical(result) == canonical(report), "different release, obligations or snapshot at " + name)
    require(outputs["earlier_store"] == outputs["lint_clean_store"], "later data changed the earlier result")
    return logs, outputs


def show_failure(stream):
    """Use only the fixture worker's original response. Never synthesize a missing one."""
    last = None
    for line in stream:
        if line.startswith("BD003-OUTPUT "):
            last = line
    if last:
        try:
            _, name, raw = last.split()
            env = json.loads(bytes.fromhex(raw), object_pairs_hook=distinct)
            print(name, json.dumps(env, ensure_ascii=True, sort_keys=True), file=sys.stderr)
            for action in env["next_actions"]:
                print(json.dumps(action, ensure_ascii=True), file=sys.stderr)
        except (ValueError, TypeError, KeyError, RecursionError):
            print("The last worker response cannot be decoded.", file=sys.stderr)


if __name__ == "__main__":
    if sys.argv[1:] == ["--registration"]:
        print(json.dumps(registration(), indent=2))
    elif sys.argv[1:] == ["--diagnose"]:
        show_failure(sys.stdin)
    else:
        try:
            flag, run_id = sys.argv[1:]
            require(flag == "--check", "use --check RUN_ID or --registration")
            steps, captures = check(sys.stdin, run_id)
            capture_steps(steps, captures)
            print(*steps, sep="\n")
        except (ValueError, TypeError, KeyError, AttributeError, IndexError, OSError, RecursionError) as exc:
            print(f"BD-003 release check failed ({exc}). Repeat the full run with a fresh store.", file=sys.stderr)
            sys.exit(8)
