"""Check the original BD-140a adapter and CLI responses from cargo test --show-output."""
from datetime import date
from hashlib import sha256
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parents[2] / "tools/decision_checks"))
from step_log import capture_steps, parse_step, worker_outputs
import mi_capacity as mi
import mirror_wire as wire

ADAPTER = "bd_140a_mi_egle_dialect_capacity_table_nc_deq_and_boundary_ref_231"
MIRROR = "cli_end_to_end_bd_140a_holdout_tables"
KNOWN = "2026-12-02T00:00:00Z"
VALID = "2026-03-11"
SNAP = "snap:survey"
TABLE = b'facility_name,remaining_capacity_cy,capacity_used_cy,facility_years,egle_years\nC,48,4,12,12\n"A, North","1,250",100,8,13\nB,10,101,0,0\nTOTAL,"1,308",205,,\n'
REPAIR = dict(kind="human", argv=[], why=(
    "Check the dated state release, headers, units, facility keys and printed totals. "
    "Restore the original rows before retrying the same comparison."))
CHOICE = "use exactly one of --mi-egle or --mi-table with twin-parse-mi, or --nc-deq with twin-parse-nc"


def refusal(verb, code, reason, *, action=REPAIR, evidence=(), clock=KNOWN, status=4):
    env = wire.success(verb, {})
    env.update(verb=verb, ok=False, exit=status, result=None, as_of=clock, next_actions=[action],
               refusals=[dict(code=f"FWASTE-REF-{code}", exit=status, cause=reason, evidence=list(evidence),
                              next=action, retry="after_input_change")])
    return env


def stale(verb, source, valid, at, days, known):
    age = (date.fromisoformat(at) - date.fromisoformat(valid)).days
    return refusal(verb, 231, f"source {source} last valid {valid} is {age} days old as of {at} "
                   f"(staleness clock {days} days; ADR-TWIN-12)",
                   action=dict(kind="cmd", argv=["fwaste", "source", "status", source],
                               why="`fwaste source status <src>`"),
                   evidence=[f"last_valid={valid}, as_of={at}, age_days={age}, max_age_days={days}"], clock=known)


def usage(verb, reason):
    env = wire.success(verb, dict(error=reason))
    env.update(ok=False, exit=2, next_actions=[dict(kind="human", argv=[],
               why="Run fwaste-mirror help to check flags and subcommands.")])
    return env


def nc_table(known=KNOWN):
    rows = []
    for permit, name, year, tons, remaining, fee, owner in [
        ("P1", "North", 2024, "124", "128", "44", "X"),
        ("P1", "North", 2025, "1230.50", "322", "0.00", "X"),
        ("P2", "East", 2025, "4.25", "0.75", None, "Y"),
    ]:
        item = dict(permit_id=permit, site_name=name, county="Fair", fiscal_year=year,
                    annual_tons_st=tons, remaining_tons_st=remaining, owner_name=owner,
                    valid_from=VALID, known_from=known, source_snapshot=SNAP)
        if fee is not None:
            item["posted_tip_usd_per_st"] = fee
        rows.append(item)
    summary = dict(fiscal_year=2025, permit_count=2, total_annual_tons_st="1234.75",
                   total_remaining_tons_st="322.75", permits_with_posted_tip=1,
                   as_of_valid="2026-03-12", as_known_at=known)
    env = wire.success("twin-parse-nc", dict(adapter="nc.deq_solid_waste", records=rows, summary=summary,
                       capacity_disclosure_claim=False, posted_fees_are_paid_prices=False))
    env["as_of"] = known
    return env


def clock_cases(table):
    """The cut must be enforceable before any state file is opened."""
    early = "2026-03-10T23:59:59Z"
    first = "2026-03-11T00:00:00Z"
    release = (f"twin-parse-mi --mi-table table.csv --fiscal-year 2025 --source-snapshot {SNAP} "
               f"--valid-from {VALID} --rows-sha256 " + table["rows_sha256"])
    snapshot = dict(kind="cmd", argv=["fwaste", "source", "status", "mi.rswl"],
                    why="`fwaste source status <src>`")

    def row(name, args, answer, clock=first):
        return name, f"fwaste-mirror {args} --known-from {clock}", answer

    def backdated(state, source):
        return refusal(f"mirror.twin-parse-{state}", 208, f"{source} cannot be known before its {VALID} release",
                       status=3, clock=early, action=dict(kind="human", argv=[], why="replay as known at the cut"))

    verb = "mirror.twin-parse-mi"
    yield row("mi-early", release, backdated("mi", "mi.rswl"), early)
    yield row("mi-not-valid", release + " --as-of 2026-03-10 --max-age-days 1", refusal(
        verb, 253, "mi.rswl has no release valid at 2026-03-10", status=5, action=snapshot, clock=first))
    changed = release.replace(SNAP, mi.RELEASE)
    fault = "Michigan FY2025 Table 4 requires its original fiscal year and release date"
    yield row("mi-moved-date", changed.replace(VALID, "2026-03-10"), refusal(verb, 257, fault, clock=early), early)
    yield row("mi-moved-year", changed.replace("--fiscal-year 2025", "--fiscal-year 2024"),
              refusal(verb, 257, fault, clock=first))
    yield row("mi-missing", release.replace("table.csv", "unavailable.csv"), refusal(
        verb, 253, "cannot read the selected state release", status=5, action=snapshot, clock=first))
    yield row("mi-encoding", release.replace("table.csv", "invalid.csv"), refusal(
        verb, 254, "expected a UTF-8 state release", clock=first))
    original = wire.parse(mi.expected(table, known_from=first, snapshot=SNAP, published=VALID, year=2025, as_of=VALID))
    yield row("mi-release", release, original)
    nc = f"twin-parse-nc --nc-deq nc.csv --source-snapshot {SNAP} --valid-from {VALID}"
    yield row("nc-early", nc.replace("nc.csv", "unavailable.csv"), backdated("nc", "nc.deq_solid_waste"), early)
    yield row("nc-release", nc + " --as-of 2026-03-12 --max-age-days 1", nc_table(first))
    yield row("mi-release-replay", release, original)


def cases():
    # Canonical adapter results, recomputed from the volume and rate fixtures.
    yield "mi-egle-fy25-capacity-table-and-dialect", (
        "holdout::parse_mi_egle_with_dialect + reproduce_mi_capacity_table (synthetic volume fixture)"
    ), "0c2c5495b21de0c512b8a1eb85b86db95f524e1322e87679a18619d2807681d6"
    yield "ref-231-boundary-stale-mi-holdout", (
        "holdout::reproduce_mi_capacity_table (stale > 365d -> FWASTE-REF-231)"
    ), stale("source.status", "mi.egle_solid_waste", "2026-02-15", "2028-06-01", 365, "2026-12-03T00:00:00Z")
    yield "nc-deq-holdout-posted-tips", (
        "holdout::parse_nc_deq_csv (per-site capacity + E208 posted tip fees)"
    ), "428a8651c068f7e07a4e2351a44ba74cba1bdedd98c4993f01a454d610709940"

    def cli(args):
        return f"fwaste-mirror {args} --source-snapshot {SNAP} --valid-from {VALID} --known-from {KNOWN}"

    table = mi.read_table(TABLE)
    table_cmd = "twin-parse-mi --mi-table table.csv --fiscal-year 2025 --rows-sha256 " + table["rows_sha256"]
    report = wire.parse(mi.expected(table, known_from=KNOWN, snapshot=SNAP, published=VALID, year=2025, as_of=VALID))
    yield "mi-table", cli(table_cmd), report
    yield "mi-changed", cli(table_cmd.replace("table.csv", "altered.csv")), refusal(
        "mirror.twin-parse-mi", 257, "Michigan Table 4 differs from the reviewed facility rows")
    yield "mi-recovered", cli(table_cmd), report
    yield "mi-choice", cli("twin-parse-mi --mi-table table.csv --mi-egle nc.csv"), usage("twin-parse-mi", CHOICE)
    yield "mi-no-year", cli("twin-parse-mi --mi-table table.csv"), usage(
        "twin-parse-mi", "missing required flag --fiscal-year")
    yield "nc-other-state", cli("twin-parse-nc --mi-egle table.csv"), usage("twin-parse-nc", CHOICE)
    yield "nc-fiscal-year", cli("twin-parse-nc --nc-deq nc.csv --fiscal-year 2025"), usage(
        "twin-parse-nc", "--fiscal-year and --rows-sha256 require --mi-table")
    nc = "twin-parse-nc --nc-deq nc.csv --as-of 2026-03-12 --max-age-days 1"
    yield "nc-survey", cli(nc), nc_table()
    yield "nc-wrong-unit", cli("twin-parse-nc --nc-deq bad.csv"), refusal(
        "mirror.twin-parse-nc", 254, "NC DEQ requires a decimal with optional groups of three digits for remaining_tons_st")
    yield "nc-stale", cli(nc.replace("-12 ", "-13 ")), stale(
        "mirror.twin-parse-nc", "nc.deq_solid_waste", VALID, "2026-03-13", 1, KNOWN)
    yield "nc-recovered", cli(nc), nc_table()
    yield from clock_cases(table)


def check(stream, run):
    lines = list(stream)
    expected = list(cases())
    marker = "BD140a-OUTPUT"
    if not run.strip() or sum(marker in s for s in lines) != len(expected):
        raise ValueError("missing run ID or incomplete holdout outputs")
    logs, originals = [], {}
    for test, section in [(ADAPTER, expected[:3]), (MIRROR, expected[3:])]:
        header = f"---- {test} stdout ----\n"
        if lines.count(header) != 1:
            raise ValueError(f"expected one {test} section")
        start = lines.index(header) + 1
        end = next((i for i in range(start, len(lines)) if lines[i].startswith("---- ")
                    or lines[i] == "successes:\n"), len(lines))
        block = [line for line in lines[start:end] if line != "\n"]
        if not all(line.endswith("\n") for line in block):
            raise ValueError("missing final line feed")
        names = [row[0] for row in section]
        steps, outputs = worker_outputs(block, marker, names)
        if len(steps) != len(names) or list(outputs) != names:
            raise ValueError("changed order or missing holdout steps")
        for (name, command, reply), raw_line in zip(section, steps):
            raw = outputs[name]
            actions, codes, status = [], [], 0
            if isinstance(reply, str):
                digest = reply
            else:
                digest = sha256(mi.canonical(reply) + (b"\n" if test == MIRROR else b"")).hexdigest()
                actions = reply["next_actions"]
                codes = [r["code"] for r in reply["refusals"]]
                status = reply["exit"]
            line = raw_line[:-1]
            if sha256(raw).hexdigest() != digest or parse_step(line, name) != dict(
                    log="ADR-VER-04", run_id=run, gate="GATE-TWIN-01", bead="BD-140a", step=name,
                    command=command, exit_code=status, envelope_digest="sha256:" + digest,
                    refusal_codes=codes, next_actions=actions):
                raise ValueError(f"wrong original response or step at {name}")
            logs.append(line)
            originals[name] = raw
    return logs, originals


if __name__ == "__main__":
    try:
        run_id, = sys.argv[1:]
        steps, responses = check(sys.stdin, run_id)
        capture_steps(steps, responses)
        print(*steps, sep="\n")
    except (OSError, ValueError, KeyError, TypeError, RecursionError) as error:
        print(f"BD-140a: {error}. Replay the complete adapter and mirror tests on the original inputs.", file=sys.stderr)
        sys.exit(8)
