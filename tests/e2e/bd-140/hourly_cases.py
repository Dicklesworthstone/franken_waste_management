"""Exercise the private hourly command against real archive, gap and storage cases with ADR-VER-04 logs."""
import argparse
import os
from pathlib import Path
import subprocess
import sys
import uuid

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parents[2]/"tools/decision_checks"))
from step_log import parse_step
import hourly
import hourly_drainage
import hourly_model
import hourly_timing


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--study", type=Path, required=True)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    parser.add_argument("--scratch", type=Path, required=True, help="new private directory for rejected copies")
    args = parser.parse_args()
    data = hourly.load(args.study, args.pin, args.as_of)
    args.scratch.mkdir(mode=0o700)
    env = dict(os.environ, FWASTE_E2E_RUN_ID=os.environ.get("FWASTE_E2E_RUN_ID") or "hourly-"+uuid.uuid4().hex)
    python = [sys.executable, "-I", "-B"]
    model = hourly_model.pin()

    def step(label, action, expected=0, refusal=None, *, study=args.study, pin=args.pin, cut=args.as_of, extra=()):
        result_path = args.scratch/(label+".json")
        program = [hourly.__file__, action]
        if action == "calendar":
            program = [hourly_timing.__file__, "--out", str(result_path)]
        if action == "layer":
            program = [hourly_drainage.__file__, "--out", str(result_path)]
        command = [*python, str(HERE.parent/"harness.py"), "step", "--gate", "GATE-LEACH-02", "--bead", "BD-086b",
                   "--step", label, "--timeout", "240", "--expect", str(expected), "--", *python, *program,
                   "--study", str(study), "--pin", pin, "--as-of", cut, *extra]
        result = subprocess.run(command, check=False, timeout=270, stdout=subprocess.PIPE, env=env)
        sys.stdout.buffer.write(result.stdout)
        sys.stdout.buffer.flush()
        row = parse_step(result.stdout.decode(), label)
        if (result.returncode or row["step"] != label or row["exit_code"] != expected
                or row["refusal_codes"] != ([f"FWASTE-REF-{refusal}"] if refusal else [])):
            raise ValueError("wrong exit or refusal at "+label)
        if action in ("calendar", "layer") and result_path.exists() != (expected == 0):
            raise ValueError("result does not match exit status at "+label)

    denton = ["--id", "hh:1000372", "--year", "2024", "--fleet", "2"]
    compare = [*denton, "--expect-model", model]
    missing = ["--id", "hh:1000046", "--year", "2025"]
    step("not-yet-observed", "inspect", 5, 253, cut="2026-12-20T00:00:00Z")
    step("wrong-study", "inspect", 8, 530, pin="0"*64)
    step("wrong-method", "compare", 8, 530, extra=[*denton, "--expect-model", "0"*64])
    step("missing-group", "inspect", 5, 253, extra=["--id", "hh:9999999"])
    step("explain-gap", "inspect", extra=missing)
    step("cannot-fill-gap", "compare", 5, 253, extra=missing)
    step("measured-shortfall", "compare", 6, 818, extra=[*compare, "--require-feasible"])
    step("same-day-open", "compare", extra=[*compare, "--outage", "none", "--require-feasible"])
    step("paired-ledgers", "compare", extra=[*compare, "--trace"])
    group = ["--id", "hh:1007742", "--year", "2024"]
    calendar = [*group, "--expect-method", hourly_timing.method()]
    step("changed-calendar", "calendar", 8, 530, extra=[*group, "--expect-method", "0"*64, "--date", "2024-06-15"])
    step("no-calendar", "calendar", 5, 253, extra=[*missing, "--date", "2025-06-15"])
    step("partial-outage", "calendar", 5, 253, extra=[*calendar, "--date", "2024-12-29"])
    step("wrong-year", "calendar", 5, 253, extra=[*calendar, "--date", "2025-01-01"])
    step("trace-needs-date", "calendar", 8, 531, extra=[*calendar, "--trace"])
    step("leap-day", "calendar", extra=[*calendar, "--date", "2024-02-29"])
    step("last-whole-outage", "calendar", extra=[*calendar, "--date", "2024-12-28", "--trace"])
    step("reversal-ledgers", "calendar", extra=[*calendar, "--date", "2024-06-15", "--trace"])
    point = ["--id", "hh:1000397", "--year", "2024"]
    local = ["--expect-method", hourly_drainage.method(), "point", *point, "--outage", "pump"]
    step("layer-drift", "layer", 8, 530, extra=["--expect-method", "0"*64, "population"])
    step("layer-no-gauge", "layer", 5, 253, extra=["point", "--id", "hh:1000010", "--year", "2024",
                                                    "--outage", "none", "--k", "1e-4"])
    step("layer-needs-k", "layer", 4, 807, extra=local)
    step("missing-neighbor", "compare", 5, 253, extra=point)
    site = data["records"]["hh:1000397"]["cell"]
    changed = dict(data, records={**data["records"], "hh:1000397": dict(data["records"]["hh:1000397"],
                   cell=dict(site, upslope_m2=site["upslope_m2"]+625))})
    raw = hourly.canonical(changed)
    path = args.scratch/"shifted-catchment.json"
    hourly.assets.private(path, raw)
    step("wrong-catchment", "layer", 8, 531, study=path, pin=hourly.rt.digest(raw), extra=[*local, "--k", "1e-4"])
    step("point-without-group", "layer", extra=[*local, "--k", "1e-4"])
    key = data["links"]["hh:1000372"]["2024"]["eligible"][0][0]
    year = data["catalog"][key]["years"]["2024"]
    tests = [("doubled-hour", year, "wet", [year["wet"][0], *year["wet"]]),
             ("missing-hour", year, "wet", year["wet"][1:]),
             ("changed-coverage", data["support"]["2024"], "hh:1000372", "missing"),
             ("relabelled-rain", data, "onsite_weather", True)]
    for name, target, field, changed in tests:
        before, target[field] = target[field], changed
        raw = hourly.canonical(data)
        target[field] = before
        path = args.scratch/(name+".json")
        hourly.assets.private(path, raw)
        step(name, "inspect", 8, 531, study=path, pin=hourly.rt.digest(raw))
    step("return-to-original", "compare", extra=compare)


if __name__ == "__main__":
    main()
