"""Exercise the real Georgia command and refusal boundaries. Only ADR-VER-04 steps go to stdout."""
import argparse
from datetime import datetime, timedelta
import hashlib
import json
import os
from pathlib import Path
import shlex
import sys
import time
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
sys.path.insert(1, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import harness
import step_log
import georgia as ga

TOOL = Path(ga.__file__).resolve()


def require(condition, message):
    if not condition:
        raise ValueError(message)


def replay(opts):
    run = os.environ.get("FWASTE_E2E_RUN_ID", "local-"+uuid.uuid4().hex)
    require(run.strip(), "missing run id")
    original = ga.load(opts.study, opts.pin, opts.as_of)
    cut = original["known_from"]
    instant = datetime.strptime(cut, ga.TIME)
    opts.output.mkdir(mode=0o700)
    inputs = ["--national", opts.national, "--national-pin", opts.national_pin,
              "--facilities", opts.facilities, "--facilities-pin", opts.facilities_pin,
              "--archive", opts.archive, "--receipt", opts.receipt]

    def check(name, mode, *args, stamp=cut, study=opts.study, pin=opts.pin, expected=0, refusal=None):
        argv = [sys.executable, "-I", "-B", str(TOOL), mode, "--as-of", stamp]
        if mode != "build":
            argv += ["--study", str(study), "--pin", pin]
        argv.extend(map(str, args))
        start = time.monotonic()
        status, out, _, expired = harness.run(argv, 240)
        elapsed = int((time.monotonic()-start)*1000)
        env, _ = harness.envelope_of(out)
        require(not expired and env and len(out.splitlines()) == 1, "incomplete result "+name)
        codes, actions = harness.evidence(env)
        step = "ga-"+name
        line = json.dumps(dict(log="ADR-VER-04", gate="GATE-DATA-02", bead="BD-140", run_id=run, step=step,
                               command=shlex.join(argv), duration_ms=elapsed, exit_code=status,
                               envelope_digest="sha256:"+hashlib.sha256(out).hexdigest(),
                               refusal_codes=codes, next_actions=actions))
        step_log.parse_step(line, step)
        print(line, flush=True)
        require(status == expected and codes == ([f"FWASTE-REF-{refusal}"] if refusal else []),
                f"{name} exited {status} with {codes}")
        if refusal:
            require(actions and set(env) == {"refusals", "next_actions"}, "refusal disclosed fields or lacks a remedy")
        else:
            require(env["pin"] == opts.pin and env["known_from"] == cut and env["as_of"] == stamp
                    and all(k in env and type(env[k]) is type(v) and v == env[k] for k, v in ga.CLAIMS.items()),
                    "study, clock or scope changed")
        return env

    fresh = opts.output / "replay.json"
    rebuilt = check("rebuild", "build", *inputs, "--out", fresh)
    require(fresh.read_bytes() == opts.study.read_bytes() and fresh.stat().st_mode & 0o077 == 0,
            "rebuilt study is different or readable by others")
    require(rebuilt == check("audit", "audit", *inputs), "audit summary drift")
    check("early", "search", stamp=(instant-timedelta(seconds=1)).strftime(ga.TIME), expected=5, refusal=253)
    check("age", "search", "--max-age-days", "1", stamp=(instant+timedelta(days=1, seconds=1)).strftime(ga.TIME),
          expected=4, refusal=231)
    check("pin", "search", pin="0"*64, expected=8, refusal=530)
    check("archive", "audit", *inputs[:-1], "0"*64, expected=8, refusal=531)
    check("point", "inspect", "--id", "c:2025:2", "--point", expected=3, refusal=230)
    check("unknown", "inspect", "--id", "r:0", expected=5, refusal=253)
    check("blank-key", "search", "--permit", " ", expected=5, refusal=253)
    require(check("year-zero", "search", "--year", 0)["total"] == 0, "empty year filter broadened")
    # A changed rights flag with a matching new hash must not enter this lane.
    altered = opts.output / "wrong-lane.json"
    raw = ga.canonical(dict(format=ga.FORMAT, isolated=False, tier="T1"))
    ga.assets.private(altered, raw)
    check("rights", "search", study=altered, pin=hashlib.sha256(raw).hexdigest(), expected=7, refusal=252)
    links = check("amount-links", "search", "--year", 2019, "--cross-row", "--check", "conflict", "--limit", 100)
    require(links["total"] == len(links["rows"]) == 85, "wrong conflict population")
    left = check("conflict", "inspect", "--id", links["rows"][0]["id"])
    right = check("counterpart", "inspect", "--id", left["checks"]["matches_to"])
    require(left["record"]["reconciled"] is None and left["table"]["columns"]["q4"] == "P"
            and right["checks"]["matches_from"] == left["id"] and left["id"] != right["id"],
            "wrong reciprocal lookup or unsupported correction")
    repeated = check("repeated", "search", "--kind", "capacity", "--year", 2025, "--check", "repeated")
    require(repeated["total"] == 8, "repeated capacity entries disappeared")
    card = check("history", "inspect", "--id", repeated["rows"][0]["id"])
    require(len(card["checks"]["group"]) == 2 and set(card["checks"]["group"]) <= card["history"].keys()
            and card["record"]["unit"] == "unstated", "ambiguous volume or unit upgraded")
    wrong = check("wrong-year", "inspect", "--id", "c:2023:36")["record"]
    require(wrong["reported_year"] == "2024" and wrong["check"] == "wrong year" and "group" not in wrong,
            "wrong-year entry promoted")
    shifted = check("shift", "inspect", "--id", "r:6464")["record"]
    require(shifted["location"] == "shifted" and shifted["name"] is None and shifted["point"] is None,
            "shifted register data disclosed")
    mixed = check("several-permits", "search", "--position", "keys")
    require(mixed["total"] == 483, "wrong location filter")
    position = check("location", "inspect", "--id", mixed["rows"][0]["id"])
    require(position["same_point"]["keys"] > 1 and position["id"] in position["same_point"]["rows"]
            and set(position["same_point"]["rows"]) - set(position["same_key"]), "location merged permit keys")
    require(check("several-statuses", "search", "--position", "statuses")["total"] == 212, "wrong status filter")
    later = check("later-cut", "search", "--kind", "tonnage", "--year", 2025, "--check", "agrees",
                  "--max-age-days", 1, stamp=(instant+timedelta(days=1)).strftime(ga.TIME))
    require(later["total"] == 87, "wrong year or capture-age boundary")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for flag in ("archive", "study", "national", "facilities", "output"):
        parser.add_argument("--"+flag, type=Path, required=True)
    for flag in ("receipt", "pin", "national-pin", "facilities-pin", "as-of"):
        parser.add_argument("--"+flag, required=True)
    try:
        replay(parser.parse_args())
    except (ValueError, TypeError, KeyError, IndexError, AttributeError, OSError, ga.payload.Refusal) as error:
        print("Georgia card replay failed at", error, file=sys.stderr)
        sys.exit(8)
