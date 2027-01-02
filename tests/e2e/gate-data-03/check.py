"""Validate the nine dialect decisions and the actual state-adapter responses."""
from hashlib import sha256
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "tools/week1_capture"), str(ROOT / "tests/e2e")]
from admission import canonical, check_context, require
from step_log import capture_steps, distinct, parse_step, step_candidate, worker_outputs


GATE = "GATE-DATA-03"
CLOCK = "2026-12-02T00:00:00Z"
PARSE = ("twin-parse-ca --swis activity.bin --source-snapshot snap:example"
         " --valid-from 2026-12-01 --known-from " + CLOCK)
RULES = (
    "swis_utf16le_shifted_header", "npri_cp1252", "bc_ams_positive_lon_and_excel_date",
    "ga_placeholder_coords_and_dup_capacity", "tx_two_dp_coordinates", "ny_mixed_crs",
    "closure_year_extrapolation_sentinel", "indiana_60k_truncation_check", "ghgrp_duplicate_method_rows_e609",
)
STEPS = ("swis-rules", "swis-joined", "swis-misplaced", "swis-duplicate", "swis-corrected")
CAUSES = {
    "swis-misplaced": "SWIS unexpected character after a closing quote",
    "swis-duplicate": "SWIS missing, repeated or unrecognized header",
}
REPAIR = dict(kind="human", argv=[], why=(
    "Check the original SWIS activity export and any RDRS file. Verify column names, ZIP Code "
    "boundaries and row widths before rerunning fwaste-mirror twin-parse-ca."))


def report(name):
    if name == "swis-rules":
        return dict(gate=GATE, rule_count=len(RULES), all_passed=True,
                    rules=[dict(rule=r, strict_failed=True, dialect_passed=True) for r in RULES])
    if name in CAUSES:
        return None
    activity = dict(swis_number="test-01", site_name="Example, Inc.", activity="Landfill",
                    status="Active", county="Example", frs_id="00111", remaining_capacity_cy="12.75",
                    measured_on="2026-01-31", permitted_capacity_cy="20", closure_year=2080,
                    closure_basis="Estimated", location=dict(lat_e6=35123456, lon_e6=-119250000),
                    header_shift_repaired=name == "swis-joined", valid_from="2026-12-01",
                    known_from=CLOCK, source_snapshot="snap:example")
    return dict(adapter="ca.calrecycle_swis_rdrs", swis_count=1, with_capacity=1,
                swis_records=[activity], rdrs_years=None)


def check(stream, run):
    lines = list(stream)
    header = "---- cli_end_to_end_bd_005_swis_dialects stdout ----\n"
    marker = "BD005-OUTPUT"
    require(lines.count(header) == 1, "expected one SWIS test transcript")
    start = lines.index(header) + 1
    end = next((i for i in range(start, len(lines))
                if lines[i].startswith("---- ") or lines[i] == "successes:\n"), len(lines))
    require(not any(marker in line for line in lines[:start] + lines[end:]), "misplaced SWIS output")
    lines, originals = worker_outputs(lines[start:end], marker, STEPS)
    logs = [line.rstrip("\n") for line in lines if step_candidate(line)]
    require(run.strip() and tuple(originals) == STEPS and len(logs) == len(STEPS),
            "expected the full dialect and activity run in order")
    for name, line in zip(STEPS, logs, strict=True):
        raw = originals[name]
        env = json.loads(raw, object_pairs_hook=distinct)
        result = check_context(env)
        command = "check-gate-data-03" if name == "swis-rules" else PARSE
        status = 4 if name in CAUSES else 0
        refusals, actions = [], []
        if status:
            actions.append(REPAIR)
            refusals.append(dict(code="FWASTE-REF-254", exit=status, cause=CAUSES[name],
                                 evidence=[], retry="after_input_change", next=REPAIR))
        require(raw == canonical(env) + b"\n" and env["as_of"] == CLOCK
                and env["verb"] == "mirror." + command.split()[0]
                and type(env["exit"]) is int and env["exit"] == status and env["ok"] is (status == 0)
                and canonical(env["refusals"]) == canonical(refusals) and env["next_actions"] == actions
                and canonical(result) == canonical(report(name)), "wrong dialect response at " + name)
        require(parse_step(line, name) == dict(
            log="ADR-VER-04", run_id=run, gate=GATE, bead="BD-005", step=name, exit_code=status,
            command="fwaste-mirror " + command, envelope_digest="sha256:" + sha256(raw).hexdigest(),
            refusal_codes=[r["code"] for r in refusals], next_actions=actions), "wrong step at " + name)
    return logs, originals


if __name__ == "__main__":
    try:
        run_id, = sys.argv[1:]
        logs, outputs = check(sys.stdin, run_id)
        capture_steps(logs, outputs)
        print(*logs, sep="\n")
    except (KeyError, TypeError, ValueError, OSError, RecursionError) as error:
        sys.exit(f"bd-005: {error}. Check the original dialect and SWIS worker responses and retry.")
