"""Run the installed pilot in an empty directory or recheck its original responses on the host."""
import argparse
import datetime
from fractions import Fraction
import json
from math import ceil, floor
import os
from pathlib import Path
import resource
import shlex
import signal
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
import links
import pilot as p
from step_log import capture_steps, distinct, parse_step, step_candidate, worker_outputs


def require(ok, why):
    if not ok:
        raise ValueError(why)


def same(actual, expected, why):
    # Distinguish false from zero and true from one, including inside nested claims.
    require(p.encode(actual) == p.encode(expected), why)


def parse(data):
    return json.loads(data, object_pairs_hook=distinct)


def cut_write():
    resource.setrlimit(resource.RLIMIT_CORE, (0, 0))
    resource.setrlimit(resource.RLIMIT_FSIZE, (512, 512))
    signal.signal(signal.SIGXFSZ, signal.SIG_DFL)


def installed(binary, root):
    """Keep the child completely separate from the caller's credentials and operator files."""
    path = root / "card.json"
    ledger = root / "ledger"
    journal = ledger / "journal.jsonl"
    for name, data in p.FILES.items():
        with (root / name).open("xb") as f:
            f.write(data)
    settings = dict(cwd=root, stdin=subprocess.DEVNULL, stderr=subprocess.PIPE, timeout=45,
                    env=dict(HOME=str(root), TMPDIR=str(root), PATH=os.environ["PATH"]))
    before = None

    def observe(name):
        def read(file):
            data = file.read_bytes()
            value = parse(data)
            require(data == p.encode(value), f"noncanonical file {file.name}")
            return value

        if name == "interrupt":
            require(not list(root.glob("*.part")), "unexpected draft before interruption")
            child = subprocess.run([binary, *actions["replace-plan"]], stdout=subprocess.PIPE,
                                   preexec_fn=cut_write, **settings)
            require(child.returncode == -signal.SIGXFSZ and not child.stdout and not child.stderr,
                    "expected SIGXFSZ during the replacement")
            part, = root.glob(".card.json.*.part")
            return dict(signal="SIGXFSZ", partial=part.read_bytes().hex(), previous=read(path))
        if name == "files":
            return dict(card=read(path), choices={k: read(root / (k + ".json")) for k in p.CASES})
        if name == "disconnect":
            nonlocal before
            require(not ledger.exists(), "forecast preview wrote a ledger")
            reader, writer = os.pipe()
            os.close(reader)
            with os.fdopen(writer, "wb") as target:
                lost = subprocess.run([binary, *actions["offer"]], stdout=target, **settings)
            require(lost.returncode == 1 and not lost.stderr, "reply pipe must break on a successful commit")
            before = journal.read_bytes()
            rows = before.splitlines()
            require(len(rows) == 1 and before.endswith(b"\n"), "expected one complete admission before retry")
            return dict(lost_exit=lost.returncode, journal=parse(rows[0]))
        raise ValueError("unknown observer")

    actions = {}

    def run(spec):
        name = spec["step"]
        if not spec["verb"]:
            return p.encode(observe(name)) + b"\n"
        words = shlex.split(spec["command"])
        require(words[0] == "fwaste", "expected the local CLI")
        child = subprocess.run([binary, *words[1:]], stdout=subprocess.PIPE, **settings)
        require(not child.stderr and child.returncode == spec["exit_code"],
                f"expected exit {spec['exit_code']}, got {child.returncode}, last reply {child.stdout[-480:]!r}")
        if spec["next_actions"]:
            # Keep the actual preview for the interrupted command. Recheck it
            # against the independent command list before another step can run.
            actions[name] = parse(child.stdout)["next_actions"][0]["argv"][1:]
        if name == "unapproved" or name.endswith("-plan") and name.split("-")[0] in p.CASES:
            require(not (root / (name.split("-")[0] + ".json" if name != "unapproved" else "assign.json")).exists(),
                    "preview or rejected edit created a choice")
        if name == "initial-plan":
            require(not path.exists(), "preview published an export")
        if name in ("initial", "replace-plan", "reopen"):
            require(path.read_bytes() == p.encode(p.card(p.EARLY)), "the original card changed")
        if name in (*p.CASES, "repeat"):
            case = name if name != "repeat" else "assign"
            require((root / (case + ".json")).read_bytes() == p.encode(p.descriptor(case)["scenario"]),
                    "saved choice differs from the reviewed bytes")
        if name in ("retry", "witness", "ledger", "status"):
            require(before is not None and journal.read_bytes() == before, "retry or read changed the journal")
        if name == "status":
            for file, data in p.FILES.items():
                require((root / file).read_bytes() == data, "input changed during the run")
        return child.stdout

    return run


def comparison(reporter, cut):
    """Recompute both dated pilot intervals before comparing the published short tons."""
    card = max((c for c in p.CARDS["sites"][reporter] if c["known_from"] <= cut),
               key=lambda c: c["known_from"])
    waste = card["disposed"]
    rows = [r for r in card["records"] if r["excluded_for"] is None]
    require(rows and all(r["measured_on"] == waste["on"] for r in rows), "missing dated state rows")
    unit, = {r["unit"] for r in rows}
    require(unit in ("st", "cy"), "unknown state capacity unit")
    amount = sum(Fraction(r["amount"]) for r in rows)
    lo, hi = map(Fraction, p.CARDS["auf_st_per_cy"]) if unit == "cy" else (1, 1)
    state = amount * lo, amount * hi
    per_ton = Fraction("0.90718474")
    design = Fraction(p.INDEX["hh"][reporter]["capacity_t"]) / per_ton
    federal = [design - Fraction(waste[k]) / per_ton for k in ("hi_t", "lo_t")]
    deficit = max(0, federal[0] - state[1], state[0] - federal[1])
    # The design adjustment uses the unrounded distance. Published gaps
    # compare bounds widened outwards to the nearest whole short ton.
    adjustment = ceil(10000 * deficit / design)
    f = floor(federal[0]), ceil(federal[1])
    s = floor(state[0]), ceil(state[1])
    gap = max(0, f[0] - s[1], s[0] - f[1])
    return dict(measured_on=waste["on"], federal_st=list(map(str, f)), state_st=list(map(str, s)),
                gap_st=str(gap), design_error_to_reconcile_bps=str(adjustment),
                higher=("federal" if f[0] > s[1] else "state") if gap else None,
                contradiction=("capacity_below_cumulative" if f[1] < 0 else "empty_intersection") if gap else None)


def check_sites(name, verb, report, cut, seen):
    """One CA filing catches up. The TX discrepancy and the overfilled site stay in both queues."""
    early = cut == p.EARLY
    same(report["state_file"], dict(digest=p.STATE_PIN, tier="T3", permitted_use=p.CARDS["use"],
                                    states=["CA", "TX"]), "wrong state inputs")
    if "sources" in report:
        same(report["sources"], {k: v for k, v in p.CARDS["sources"].items()
                                if k.startswith("tx.") or k.endswith("@" + cut[:10])}, "wrong releases")
    if verb.startswith("twin.bench"):
        same(report["coverage"], dict(national=False, reporters_in_release=7, states=["CA", "TX"]),
             "the synthetic pair cannot support national coverage")
        ca, tx = report["bench"]
        for row, state, omitted, count in [(ca, "CA", "unmatched", 1), (tx, "TX", "shared_permit", 2)]:
            require(row["state"] == state, "changed state")
            same(row["planned"], dict(open_2023=3, reporters=3), "changed cohort")
            same(row["observed"], dict(by_grade={"A": 3 - count}, compared=3 - count,
                                       left_out={omitted: count}, state_figure_is_zero=0), "unexplained omission")
        if name == "cohort":
            require(all("p50" not in row for row in (ca, tx)), "plan gave answers")
        else:
            same(tx["p50"], dict(lo="0.6613", hi="0.6614"), "TX median")
            same(ca["p50"], dict(lo="4.4049", hi="4.4050") if early else dict(lo="-0.0451", hi="-0.0450"),
                 "CA median")
            require(tx["unit"] == "ratio" and ca["unit"] == "st/cy", "changed benchmark units")
    elif verb in ("twin.contradictions", "twin.tasks"):
        ids = ["remaining:hh:2000005", *([p.SET] if early else []), "remaining:hh:2000001"]
        rows = report[verb.split(".")[-1]]
        same([row["set_id"] for row in rows], ids, "wrong queue members or order")
        require(report["population"]["conflicts"] == len(ids), "wrong conflict count")
        for row in rows:
            reporter = row["set_id"].split(":")[-1]
            place = p.INDEX["hh"][reporter]["place"]
            same(row["site"], dict(id="hh:" + reporter, county=place["county"], state=place["state"],
                                   name=place["name"]), "wrong filing or geography")
            filed = comparison(reporter, cut)
            if verb == "twin.tasks":
                require(row["priced"] is False, "priced an unresolved task")
                same([row["kind"], row["gap_st"], row["state_measured_on"]],
                     [filed["contradiction"], filed["gap_st"], filed["measured_on"]], "wrong task or date")
                expected = ["fwaste", "twin", "conflict", "show", row["set_id"], *p.BASE, *p.LOCAL, "--as-of", cut]
                same(row["next"]["argv"], expected, "unfollowable task action")
            else:
                same(row["comparison"], filed, "comparison does not follow from the two filings")
    elif verb == "twin.conflict.show":
        evidence = report["state_evidence"]
        same(evidence["comparison"], comparison("2000004", cut), "incorrect inspection at this cut")
        require(report["site"]["id"] == p.SITE and evidence["set_id"] == p.SET, "wrong member")
        if early:
            same(report["task"], seen["queue"]["tasks"][1], "inspection lost the task")
            same(evidence["comparison"], seen["contradictions"]["contradictions"][1]["comparison"],
                 "disagreement differs from list")
            require(evidence["comparison"]["gap_st"] == "856", "wrong early gap")
        else:
            require("task" not in report and evidence["comparison"]["contradiction"] is None,
                    "the second filing reconciles this member")
            same(evidence["earlier"][0]["comparison"], seen["inspect"]["state_evidence"]["comparison"],
                 "earlier evidence was changed")
    elif verb == "twin.card.export":
        expected = p.export(cut)
        if name.endswith("-plan"):
            same(report["plan"], dict(verbs=[verb], admissions=[], effects=[], written=False, commit_supported=False,
                                     out_pin=expected["replaced"] or "absent", export=expected), "wrong card preview")
        else:
            same(report["export"], expected, "export is not the independently reconstructed federal card")
    else:
        raise ValueError("unexpected site operation")


def check_links(name, verb, report):
    if verb == "twin.link.review":
        edge = report["link"]
        which = "assign" if name in ("tie", "repeat") else name.removesuffix("-plan")
        choice = p.descriptor(which)
        same(edge["edge"], choice["scenario"]["edge"], "different edge")
        same(edge["also_claimed_by"], choice["scenario"]["alternatives"], "different peer")
        same({r["relation"]: r["supported"] for r in edge["relations"]},
             dict(same_physical_complex=None, co_located=True, covers_unit=False,
                  same_legal_entity=False, candidate_match=True), "the tie proves neither identity nor ownership")
        if name.endswith("-plan"):
            same(report["plan"], dict(verbs=[verb], admissions=[], effects=[], written=False,
                                     commit_supported=False, review=choice), "previewed another decision")
        elif name != "tie":
            same(report["review"], choice, "another choice was saved")
        return
    state = "TX" if name == "empty" else None
    rows, expected = links.recount(p.INDEX, state)
    mass = links.reported_mass(p.INDEX, rows, state)
    if name not in ("links", "empty", "original-links"):
        which = name.removesuffix("-stats") if name.endswith("-stats") else "assign"
        same(report["review"], p.descriptor(which), "another choice was read")
        amount = p.tons(p.CASES[which][2])
        mass["if_applied"] = dict(reporter=p.SITE, annual_2023=p.tons(120), remaining_reporters=0,
                                  linked=dict(lo=amount, hi=amount))
    else:
        require("review" not in report, "a conditional assignment escaped its request")
    expected.update(state=state, annual_disposal=mass,
                    links=dict(total=len(rows), one_to_one=1, shared_reporter=len(rows)-1,
                               grade="A", basis="same_ghgrp_id"),
                    needs_review=[dict(edge=edge, name="Example 2000004", state="CA", meters=0, reasons=why)
                                  for edge, (_, why, _) in sorted(rows.items()) if why])
    same(report["link_stats"], expected, "changed tie queue or double-counted mass")


def observe(name, value, seen):
    if name == "interrupt":
        same(value, dict(signal="SIGXFSZ", partial=p.encode(p.card(p.LATE))[:512].hex(), previous=p.card(p.EARLY)),
             "the partial replacement must leave the previous file intact")
    elif name == "files":
        same(value, dict(card=p.card(p.LATE), choices={k: p.descriptor(k)["scenario"] for k in p.CASES}),
             "written files differ from the reviewed choices or the redacted export")
    elif name == "disconnect":
        tx = value["journal"]["body"]["tx_time"]
        require(type(tx) is int and 0 < tx < 4070908800, "late or malformed registration")
        body = dict(cell="forecast-registry", fence=1, kind="forecast_registration", occurrence=p.OCC,
                    parents=[], prior=p.tagged("state-root", b"genesis"), seq=0, tx_time=tx, world="sim",
                    payload=dict(digest=p.KEY.split(":", 1)[1], kind="effect-payload", len=len(p.FILES["forecast.json"])),
                    valid_start=p.RECORD["horizon_start"], valid_end=p.RECORD["horizon_end"])
        root = p.tagged("state-root", p.encode(body))
        same(value, dict(lost_exit=1, journal=dict(body=body, root=root)), "lost reply did not leave one registration")
        seen["stamp"] = datetime.datetime.fromtimestamp(tx, datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    else:
        raise ValueError("unknown observation")


def check_forecast(name, env, seen):
    result = env["result"]
    site = dict(id=p.SITE, place=p.INDEX["hh"]["2000004"]["place"], scope="synthetic", covers="one_site")
    if name == "offer":
        same(result, dict(kind="report", phase="plan", run="ledger", world="sim", occurrence=p.OCC,
                          plan_digest=p.PLAN, site=site, record=p.RECORD,
                          plan=dict(admissions=[dict(cell="forecast-registry", occurrence=p.OCC)],
                                    effects=["forecast_registration"], verbs=["twin.forecast.register"])),
             "wrong admission plan")
        return
    root = seen["disconnect"]["journal"]["root"]
    require(seen["offer_time"] <= seen["stamp"] <= env["as_of"], "registration outside the observed interval")
    if name == "status":
        require(result["status"] == "committed" and result["committed"] is True and result["key"] == p.KEY
                and result["seq"] == 0 and result["root"] == root and result["record"]["tx_time"] == seen["stamp"],
                "effect status differs from the journal")
        return
    if name == "retry":
        same(result["site"], site, "forecast subject changed")
        require(result["phase"] == "committed" and result["seq"] == 0 and result["occurrence"] == p.OCC
                and result["plan_digest"] == p.PLAN and result["root"] == root, "new commit after lost reply")
        row = result
    else:
        row, = result["forecasts"]
        require(result["count"] == 1 and result["as_known_at"] == "head" and row["resolutions"] == [],
                "the fresh ledger must have one unresolved forecast")
        same(row["record"], p.RECORD, "forecast payload changed")
    same(row["witness"], dict(root=root, seq=0, strength=dict(kind="local_sequence"), tx_time=seen["stamp"]),
         "witness differs from persisted admission")
    rights = row["may_back"]
    require(row["forecast"] == p.KEY and rights["internal"]["allowed"] is True
            and rights["public"]["allowed"] is False and rights["public"]["refusal"] == "FWASTE-REF-216",
            "a local sequence cannot back a public prospective claim")


def check(spec, raw, seen):
    name, verb, status = spec["step"], spec["verb"], spec["exit_code"]
    env = parse(raw)
    if not verb:
        observe(name, env, seen)
        seen[name] = env
        return
    args = shlex.split(spec["command"])
    permit = "--mandate" in args
    world = "replay" if "--world" in args else "sim"
    require(env["fmt"] == "FMT-ENV-1" and env["verb"] == verb and env["world"] == world
            and env["ok"] is (status == 0) and type(env["exit"]) is int and env["exit"] == status
            and env["principal"] == ("reviewer" if permit else None)
            and env["mandate"] == (p.GRANT["id"] if permit else None)
            and env["plan_digest"] == (p.PLAN if name in ("offer", "retry") else None)
            and env["receipts"] == (["cas:" + p.KEY] if name in ("retry", "status") else [])
            and len(env["no_claim"]) == 8 and all(v is False for v in env["no_claim"].values()),
            "changed outcome, caller, plan or scope")
    same(env["next_actions"], spec["next_actions"], "different next action")
    same([r["code"] for r in env["refusals"]], spec["refusal_codes"], "different refusal")
    cut = args[args.index("--as-of") + 1] if "--as-of" in args else None
    if cut:
        require(env["as_of"] == cut, "wrong cut")
    if status:
        require(env["result"] is None and env["refusals"][0]["next"] == spec["next_actions"][0],
                "denied edit returned data or a different recovery")
        return
    report = env["result"]
    if cut:
        require(report["scope"] == "synthetic" and report["index_digest"] == p.PIN
                and report["permitted_use"] == p.INDEX["use"] and all(report[k] is v for k, v in p.GUARDS.items()),
                "unsupported pilot claim or changed index")
        if verb.startswith("twin.link."):
            check_links(name, verb, report)
        else:
            check_sites(name, verb, report, cut, seen)
    else:
        if name == "offer":
            seen["offer_time"] = env["as_of"]
        check_forecast(name, env, seen)
    original = {"repeat": "assign", "other-reader": "assign-stats", "reopen": "assign-stats",
                "initial-read": "inspect", "after-queue": "new-queue", "after-contradictions": "new-contradictions",
                "historical": "queue", "original-links": "links", "ledger": "witness"}.get(name)
    if original:
        same(report, seen[original], f"reopening differs from {original}")
    seen[name] = report


def exercise(run_id, run):
    lines, outputs, seen = [], {}, {}
    for spec in p.inventory():
        name = spec["step"]
        try:
            data, duration = run(spec)
            check(spec, data, seen)
            fields = {k: v for k, v in spec.items() if k != "verb"}
            row = dict(fields, log="ADR-VER-04", gate=p.GATE, run_id=run_id,
                       duration_ms=duration, envelope_digest=p.digest(data))
            lines.append(p.encode(row).decode())
            outputs[name] = data
        except (ValueError, TypeError, KeyError, AttributeError, IndexError, OSError, subprocess.TimeoutExpired) as exc:
            raise ValueError(f"{name} ({spec['command']}): {exc}") from exc
    return lines, outputs


def relay(run_id, stream):
    names = [s["step"] for s in p.inventory()]
    candidates = [line.rstrip("\n") for line in stream if "-OUTPUT" in line or step_candidate(line)]
    lines, outputs = worker_outputs(candidates, "BD038-OUTPUT", names)
    require(list(outputs) == names and len(lines) == len(names), "missing or reordered captures")
    durations = {}
    for index, name in enumerate(names):
        raw = lines[index]
        require(parse_step(raw, name)["step"] == name, "expected " + name)
        durations[name] = parse(raw)["duration_ms"]

    def read(spec):
        step = spec["step"]
        return outputs[step], durations[step]

    expected, _ = exercise(run_id, read)
    require(len(expected) == len(names), "incomplete pilot exercise")
    for index, name in enumerate(names):
        require(lines[index] == expected[index], f"{name}: changed step, command, run or output digest")
    capture_steps(lines, outputs)
    return lines


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--registration", action="store_true")
    mode.add_argument("--packet", type=Path)
    mode.add_argument("--relay", action="store_true")
    mode.add_argument("--binary", type=Path)
    args = parser.parse_args()
    if args.registration:
        print(json.dumps(p.registration(), indent=2))
        return
    run_id = os.environ["FWASTE_E2E_RUN_ID"]
    if args.relay:
        print(*relay(run_id, sys.stdin), sep="\n")
        return
    with tempfile.TemporaryDirectory(prefix="bd-038-") as scratch:
        execute = installed((args.packet or args.binary).resolve(strict=True), Path(scratch))

        def run(spec):
            start = time.monotonic_ns()
            raw = execute(spec)
            return raw, (time.monotonic_ns() - start + 999999) // 1000000

        lines, data = exercise(run_id, run)
    if args.packet:
        print(json.dumps(dict(registration=p.registration(), lines=lines,
                              outputs={k: v.decode() for k, v in data.items()})))
    else:
        capture_steps(lines, data)
        print(*lines, sep="\n")


if __name__ == "__main__":
    try:
        main()
    except (ValueError, TypeError, KeyError, AttributeError, IndexError, OSError) as error:
        print(f"bd-038: {error}. Recheck the pilot inputs and rerun the complete investigation.", file=sys.stderr)
        sys.exit(8)
