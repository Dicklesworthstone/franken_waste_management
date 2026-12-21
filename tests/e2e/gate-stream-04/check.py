"""Exercise the native simulation runner, then audit the saved bytes against a day-by-day oracle."""
import argparse
from datetime import datetime
from hashlib import sha256
from hmac import compare_digest
import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys
import tempfile
import time

E2E = Path(__file__).resolve().parents[1]
ROOT = E2E.parents[1]
sys.path.insert(0, str(E2E))
import harness
from step_log import distinct, integer

FIRST, FIX = "2027-04-01T00:00:00Z", "2027-04-02T00:00:00Z"
HEADER = ("ticket_id,date,timestamp_minute,lane_id,scale_class,tare_source,vehicle_id,account_token,"
          "source_class,commercial_treatment,profile_id,gross_lb,tare_lb,net_lb,placed_lb,billed_usd,"
          "price_line_count,placement_role,site_id,known_at,corrects_known_at")
SIM = {"class": "synthetic", "world": "ka-wst-91"}
SCOPE = dict(site_id="sim-91", month="2027-03", source=SIM, auf_lo_st_per_cy="0.50", auf_hi_st_per_cy="0.90")
FACTOR = 453_592_370
FLAGS = dict.fromkeys(("execution_authorized", "regulatory_compliance_claim", "engineering_signoff",
                       "capacity_disclosure_claim", "emissions_report_claim", "waste_acceptance_determination",
                       "competition_law_clearance_claim", "billing_entitlement_determination"), False)
CONTRASTS = [("duplicate_ticket_billing", "T-202703-0044", "2027-03-05"),
             ("unbilled_commercial_drop", "T-202703-0103", "2027-03-11"),
             ("tare_drift_underweight", "T-202703-0158", "2027-03-16")]


def check(ok, reason):
    if not ok:
        raise ValueError(reason)


def encoded(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False, ensure_ascii=False).encode()


def digest(raw):
    return "sha256:" + sha256(raw).hexdigest()


def decode(raw):
    def invalid(_):
        raise ValueError("expected integer or decimal string")
    try:
        return json.loads(raw, object_pairs_hook=distinct, parse_int=integer, parse_constant=invalid,
                          parse_float=invalid)
    except json.JSONDecodeError as error:
        raise ValueError("cannot read local evidence") from error


def fixture():
    """Construct the specified loads separately from the Rust fixture writer."""
    rows = []
    for seq in range(1, 201):
        d, slot = divmod(seq-1, 10)
        if seq == 45:
            rows.append(rows[-1])
            continue
        vehicle = 1 + slot % 5
        tare, net = 28000 + 1000*vehicle, 18000 + 500*slot
        if seq == 158:
            tare += 2500
            net -= 2500
        placed = net + (4000 if seq == 140 else 0)
        cents = 0 if seq == 103 else net*55//20
        source = "stored_tare" if seq == 158 else "weighed"
        rows.append(f"T-202703-{seq:04},2027-03-{d+1:02},{420+35*slot},LANE-{1+slot%2},certified_static,"
                    f"{source},VEH-{vehicle:02},acct:comm-{1+slot%6:02},commercial,gate_fee_paid,,"
                    f"{tare+net}.0,{tare}.0,{net}.0,{placed}.0,{cents//100}.{cents%100:02},{int(cents > 0)},"
                    f"waste,sim-91,{FIRST},")
    return rows


def cases():
    rows = fixture()
    corrected = rows[139].split(",")
    corrected[14] = corrected[13]
    corrected[-2:] = [FIX, FIRST]
    history = rows + [",".join(corrected)]
    mixed = rows.copy()
    for i, role in enumerate(["adc", "daily_cover", ""]):
        mixed[i] = mixed[i].replace(",waste,", f",{role},")
    yield "original", FIRST, rows, SCOPE, 0, 0
    yield "reversed", FIRST, list(reversed(rows)), SCOPE, 0, 0
    yield "before", FIRST, history, SCOPE, 0, 0
    yield "after", FIX, history, SCOPE, 0, 0
    yield "after-reversed", FIX, list(reversed(history)), SCOPE, 0, 0
    yield "roles", FIRST, mixed, SCOPE, 0, 0
    shifted = rows.copy()
    for i, change in [(0, 100), (10, -100)]:
        values = shifted[i].split(",")
        for col in (11, 13, 14):
            values[col] = str(int(values[col].split(".")[0])+change) + ".0"
        shifted[i] = ",".join(values)
    yield "shifted", FIRST, shifted, SCOPE, 0, 0
    yield "retry", FIRST, rows + [rows[43]], SCOPE, 0, 0
    yield "id-conflict", FIRST, rows + [rows[43].replace("acct:", "other:")], SCOPE, 6, 532
    yield "orphan", FIX, history[-1:], SCOPE, 6, 532
    yield "mass-unit", FIRST, rows, SCOPE, 3, 100
    yield "no-band", FIRST, rows, dict(SCOPE, auf_hi_st_per_cy=None), 3, 906
    yield "scope", FIRST, rows, dict(SCOPE, site_id="different"), 4, 254
    yield "reported", FIRST, rows, dict(SCOPE, source={"class": "reported",
                                                      "reporter": "source", "method": "scales"}), 4, 254
    yield "clock", FIRST, [rows[0].replace(FIRST, "2027-02-28T00:00:00Z")], SCOPE, 4, 254
    yield "unweighed", FIRST, [rows[0].replace("certified_static", "estimated")], SCOPE, 3, 109
    yield "weight", FIRST, [rows[0].replace("47000.0", "47001.0")], SCOPE, 8, 146
    yield "profile", FIRST, [rows[0].replace(",commercial,", ",special,")], SCOPE, 3, 808


def request(name, rows, scope):
    title = HEADER.replace("gross_lb", "gross_ton") if name == "mass-unit" else HEADER
    return encoded(dict(scope=scope, csv="\r\n".join([title, *rows, ""])))


def input_pins(rows, cut):
    """The fixture has no quoting or alternate units. Recompute both typed input hashes."""
    versions = {}
    for line in rows:
        values = dict(zip(HEADER.split(","), line.split(","), strict=True))
        known, prior = values.pop("known_at"), values.pop("corrects_known_at")
        if known > cut:
            continue
        check(values.pop("site_id") == SCOPE["site_id"], "wrong fixture site")
        row = {k: v for k, v in values.items() if v}
        for column in ("timestamp_minute", "price_line_count"):
            row[column] = int(row[column])
        row["scale_class"] = {"kind": row["scale_class"]}
        key = row["ticket_id"], known
        entry = versions.setdefault(key, [row, prior, 0])
        check(entry[:2] == [row, prior], "fixture has a same-clock conflict")
        entry[2] += 1
    visible, latest = [], {}
    for (ticket, known), (row, prior, count) in sorted(versions.items()):
        seconds = int(datetime.fromisoformat(known).timestamp())
        replaces = int(datetime.fromisoformat(prior).timestamp()) if prior else None
        visible.append(digest(encoded([seconds, replaces, count, row])))
        latest[ticket] = [row, count]
    selected = sorted(latest.values(), key=lambda item: tuple(item[0][k] for k in
                      ("date", "timestamp_minute", "ticket_id")))
    return digest(encoded(visible)), digest(encoded(selected))


def check_support(report, name):
    fixed = name.startswith("after")
    retries = int(name == "retry")
    check(len(report["daily_balances"]) == 20, "missing daily support")
    for d, actual in enumerate(report["daily_balances"], 1):
        # Ten positions sum to 202,500 lb. On March 5 the 20,000 lb position
        # is a retry. On March 16 stored tare subtracts another 2,500 lb.
        mass = 202_500 - {5: 20_000, 16: 2500}.get(d, 0)
        if name == "shifted":
            mass += {1: 100, 2: -100}.get(d, 0)
        extra = 4000 if d == 14 and not fixed else 0
        expected = dict(date=f"2027-03-{d:02}", input_rows=10+(retries if d == 5 else 0),
                        ticket_count=9 if d == 5 else 10, scaled_in_ug=str(mass*FACTOR),
                        placed_out_ug=str((mass+extra)*FACTOR), signed_residual_ug=str(-extra*FACTOR),
                        negative_residual_monitor=bool(extra))
        check(encoded(actual) == encoded(expected), f"day {d} allocation or residual")
    check((report["total_tickets"], report["input_rows"]) == (199, 200+retries), "ticket denominator")
    deficit = 0 if fixed else 4000
    check([report[k] for k in ("total_scaled_in_ug", "total_placed_out_ug", "total_signed_residual_ug")]
          == [str(lb*FACTOR) for lb in [4_027_500, 4_027_500+deficit, -deficit]], "total mass")
    kinds = [("waste_in_ug", 4_027_500), ("adc_in_ug", 0), ("daily_cover_in_ug", 0), ("unclassified_in_ug", 0)]
    if name == "roles":
        kinds = list(zip((k for k, _ in kinds), [3_972_000, 18_000, 18_500, 19_000], strict=True))
    check(all(report[k] == str(lb*FACTOR) for k, lb in kinds), "placement support")
    limits = ("2206.66", "3991.00") if name == "roles" else ("2237.50", "4027.50")
    check(report["auf_kind"] == "waste_only" and
          (report["airspace_burn_cy_lo"], report["airspace_burn_cy_hi"]) == limits, "waste interval")
    check(report["site_id"] == SCOPE["site_id"] and report["month_label"] == SCOPE["month"]
          and all(report[k] == SCOPE[k] for k in ("auf_lo_st_per_cy", "auf_hi_st_per_cy")), "report scope")
    check([(f["kind"], f["ticket_id"], f["date"]) for f in report["leakages"]] == CONTRASTS and
          all("no billing determination" in f["contrast_note"] for f in report["leakages"]), "contrast claims")
    monitors = report["monitor_events"]
    check(len(monitors) == int(not fixed), "monitor denominator")
    if monitors:
        m = monitors[0]
        check(m["kind"] == "negative_residual_day" and m["start_date"] == m["end_date"] == "2027-03-14"
              and m["window_days"] == 1 and m["total_residual_ug"] == str(-4000*FACTOR), "residual monitor")
    check(compare_digest(report["report_digest"], digest(encoded(
        {k: v for k, v in report.items() if k != "report_digest"}))), "unbound report")


def verify(name, cut, rows, code, refusal, env):
    check(env["fmt"] == "FMT-ENV-1" and env["determinism"] == "bitwise" and env["receipts"] == []
          and all(env[key] is None for key in ("mandate", "principal", "plan_digest")), "envelope identity")
    check(env["world"] == "sim" and env["as_of"] == cut and type(env["exit"]) is int and env["exit"] == code and
          env["ok"] is (code == 0) and env["verb"] == "sim.ticket-month", "wrong execution scope")
    check(encoded(env["no_claim"]) == encoded(FLAGS), "envelope claims")
    codes, actions = harness.evidence(env)
    if code:
        check(codes == [f"FWASTE-REF-{refusal:03}"] and len(actions) == 1 and env["result"] is None
              and env["refusals"][0]["exit"] == code and env["refusals"][0]["next"] == actions[0]
              and actions[0]["why"].strip(), "refusal or next action")
        return
    check(env["result"]["kind"] == "report" and not env["receipts"], "expected an inline report")
    result = env["result"]["preflight"]
    check(not codes and not actions and result["world"] == "sim" and result["collection"] is None
          and result["validates_financial_lift"] is False and result["supportable"] == ["ticket_month_mass_balance"]
          and len(result["unsupported"]) == 3 and {r["decision"] for r in result["unsupported"]} == {"cell_airspace_burn",
              "route_level_leakage_contrast", "account_level_weighed_profitability"}, "preflight boundary")
    reading = result["reading"]
    report = reading["report"]
    check(reading["scope"] == SCOPE and reading["as_of"] == cut
          and reading["visible_rows"] == 200+int(name.startswith("after") or name == "retry")
          and reading["corrections_applied"] == int(name.startswith("after")), "replay clock or evidence class")
    check(encoded(result["no_claim"]) == encoded(report["no_claim"]) == encoded(FLAGS), "preflight claims")
    check_support(report, name)
    visible, selected = input_pins(rows, cut)
    check(compare_digest(visible, reading["visible_digest"]) and compare_digest(selected, report["selected_digest"]),
          "typed ticket inputs differ")
    replay = ["fwaste.ticket_month.v1", SCOPE, int(datetime.fromisoformat(cut).timestamp()), reading["visible_rows"],
              reading["corrections_applied"], visible, report["report_digest"]]
    check(compare_digest(reading["replay_digest"], digest(encoded(replay))), "replay binding")
    check(compare_digest(env["result"]["preflight_digest"], digest(encoded(result))), "unbound preflight")


def store(folder, body):
    pin = digest(body)
    path = folder / pin[7:]
    if path.exists():
        check(path.read_bytes() == body, "changed stored envelope")
    else:
        with path.open("xb") as stream:
            stream.write(body)
    return pin


def native(name):
    """Allow only the two Cargo examples. Never execute a file supplied by a replay."""
    variable = {"ticket_month": "FWASTE_TICKET_MONTH", "ka_select": "FWASTE_KA_SELECT"}[name]
    requested = Path(os.environ[variable]).resolve(strict=True)
    for root in (ROOT/"target", ROOT/"ingest"/"target"):
        for target in ("", "aarch64-apple-darwin", "x86_64-apple-darwin",
                       "x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"):
            for mode in ("debug", "release"):
                path = root/target/mode/"examples"/name
                if requested == path and path.is_file() and os.access(path, os.X_OK) and not path.stat().st_mode & 0o022:
                    return path
    raise ValueError("expected an executable in this checkout's Cargo examples directory")


def invoke(binary, argv, body):
    proc = subprocess.run([binary, *argv], input=body, capture_output=True, timeout=45, check=False)
    check(not proc.stderr, "unexpected stderr from " + binary.name)
    answer = decode(proc.stdout)
    check(proc.stdout == encoded(answer)+b"\n", "noncanonical envelope from " + binary.name)
    return proc.returncode, answer, proc.stdout


def read_evidence(folder, name):
    check(name in ("replay.json", "steps.jsonl") or re.fullmatch("[0-9a-f]{64}", name), "bad evidence name")
    path = folder / name
    check(not path.is_symlink() and path.is_file(), "expected a regular evidence file")
    with path.open("rb") as stream:
        raw = stream.read(1024**2+1)
    check(0 < len(raw) <= 1024**2, "empty or oversized evidence")
    return raw


def audit(folder, run_id, checker, executable=None):
    stream = read_evidence(folder, "steps.jsonl")
    if run_id is None:
        run_id = decode(stream.splitlines()[0])["run_id"]
    check(isinstance(run_id, str) and run_id.strip(), "invalid run id")
    rc, checked, _ = invoke(checker, ["--check-steps", run_id], stream)
    check(rc == 0 and checked == {"steps": len(list(cases()))}, "ADR-VER-04 schema or denominator")
    results = {}
    for raw, (name, cut, rows, scope, code, refusal) in zip(stream.splitlines(), cases(), strict=True):
        step = decode(raw)
        raw_input = request(name, rows, scope)
        expected = digest(raw_input)
        check(read_evidence(folder, expected[7:]) == raw_input, "stored input differs from fixture")
        check(step["run_id"] == run_id and raw == encoded(step), "unexpected run id or step encoding")
        check(step["step"] == name and step["command"] == f"ticket_month {cut} < {expected}" and
              step["exit_code"] == code and step["bead"] == "BD-064" and step["gate"] == "GATE-STREAM-04",
              "step identity, input or status")
        pin = step["envelope_digest"]
        check(re.fullmatch("sha256:[0-9a-f]{64}", pin), "invalid envelope pin")
        body = read_evidence(folder, pin[7:])
        env = decode(body)
        check(compare_digest(digest(body), pin) and body == encoded(env)+b"\n"
              and harness.evidence(env) == (step["refusal_codes"], step["next_actions"]), "unbound evidence")
        verify(name, cut, rows, code, refusal, env)
        if executable is not None:
            actual, _, replayed = invoke(executable, [cut], raw_input)
            check(actual == code and replayed == body, "saved evidence differs from fresh execution")
        results[name] = pin
    check(results["original"] == results["reversed"] == results["before"], "pre-cut leak or input order")
    check(results["after"] == results["after-reversed"] != results["before"], "correction replay")
    check(results["original"] != results["retry"], "delivery multiplicity lost")
    check(results["original"] != results["shifted"], "day change lost in monthly total")
    return dict(steps=len(results), envelopes=results, stream=digest(stream))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--fixture", action="store_true", help="write the canonical synthetic input to stdout")
    mode.add_argument("--audit", type=Path, help="verify saved evidence and reproduce each envelope")
    args = parser.parse_args()
    if args.fixture:
        sys.stdout.buffer.write(request("original", fixture(), SCOPE))
        return
    executable, checker = native("ticket_month"), native("ka_select")
    programs = {p: digest(p.read_bytes()) for p in (executable, checker)}
    identities = {p.name: v for p, v in programs.items()}
    if args.audit:
        check(not args.audit.is_symlink() and args.audit.is_dir(), "expected a replay directory")
        receipt = read_evidence(args.audit, "replay.json")
        check(decode(receipt)["programs"] == identities, "different binaries from recorded run")
        summary = audit(args.audit, None, checker, executable)
        check(encoded(dict(summary, programs=identities)) == receipt, "receipt does not bind replay")
        check(all(compare_digest(digest(p.read_bytes()), value) for p, value in programs.items()),
              "audit program changed")
        print(encoded(summary).decode())
        return
    run_id = os.environ["FWASTE_E2E_RUN_ID"]
    check(run_id.strip(), "expected a run id")
    folder = Path(tempfile.mkdtemp(prefix="bd-064-", dir=ROOT/"data"))
    print("Private evidence", folder, file=sys.stderr)
    steps = []
    for name, cut, rows, scope, code, _ in cases():
        started = time.monotonic_ns()
        request_body = request(name, rows, scope)
        rc, env, body = invoke(executable, [cut], request_body)
        codes, actions = harness.evidence(env)
        steps.append(dict(log="ADR-VER-04", gate="GATE-STREAM-04", bead="BD-064", step=name, run_id=run_id,
                          command=f"{shlex.join([executable.name, cut])} < {store(folder, request_body)}",
                          exit_code=rc, envelope_digest=store(folder, body),
                          duration_ms=(time.monotonic_ns()-started)//1_000_000,
                          refusal_codes=codes, next_actions=actions))
        print(encoded(steps[-1]).decode(), flush=True)
        if rc != code:
            print("Last envelope", body.decode(), "Next actions", actions, file=sys.stderr)
            raise ValueError(f"{name} returned {rc} instead of {code}")
    with (folder/"steps.jsonl").open("xb") as stream:
        stream.writelines(encoded(step)+b"\n" for step in steps)
    summary = audit(folder, run_id, checker)
    check(all(compare_digest(digest(p.read_bytes()), value) for p, value in programs.items()),
          "replay program changed")
    with (folder/"replay.json").open("xb") as stream:
        stream.write(encoded(dict(summary, programs=identities)))
    print(f"Verified {summary['steps']} steps, 20 days per accepted input and three contrasts.", file=sys.stderr)


if __name__ == "__main__":
    main()
