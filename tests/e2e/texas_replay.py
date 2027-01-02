"""Run the Texas certificate and queue checks on local sources, retaining each actual response privately."""

import argparse
import hashlib
import json
import os
import shlex
import shutil
import stat
import sys
import tempfile
import time
import uuid
from fractions import Fraction
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import harness
from decision_replay import CASES, PROFILE, decision_python
from step_log import distinct, parse_step

GATE = "GATE-TWIN-06"
SCENARIO = Path("tests/e2e/bd-234/scenario.json")
CLI = [*decision_python(), "tools/decision_checks/check.py"]
MANDATORY = ["1007276", "1007894"]
TRIPLE = ["1002514", "1006465", "1006817"]
NEGATIVES = ["1002554", "1003198", "1003599", "1005482", "1005834", "1007276", "1007345", "1007894", "1011676"]
SOURCE_IDS = ["task:p02-negative_remaining-" + k for k in NEGATIVES] + ["task:p02-unit_as_rate_field-1002514"]


def require(ok, why):
    if not ok:
        raise ValueError(why)


def sha(raw):
    return hashlib.sha256(raw).hexdigest()


def installed(variable, name):
    """Resolve the actual program once and reject missing or world-writable files."""
    found = shutil.which(os.environ.get(variable, f"data/bin/{name}"))
    if not found:
        raise FileNotFoundError(f"Set {variable} to the installed {name}.")
    path = Path(found).resolve(strict=True)
    if not path.is_file() or path.stat().st_mode & stat.S_IWOTH:
        raise ValueError(f"Set {variable} to a regular executable protected from writes by other users.")
    return path


def save(path, raw):
    with path.open("xb") as stream:
        stream.write(raw)


def decode(raw):
    try:
        return json.loads(raw, object_pairs_hook=distinct)
    except (json.JSONDecodeError, UnicodeDecodeError, RecursionError) as exc:
        raise ValueError("invalid replay JSON") from exc


def load(path):
    return decode(path.read_bytes())


def steps(bead, work, mirror):
    """The expected inventory also specifies the command and exit for each step."""
    saved = work / "comparison.json"
    review = [*CLI, "texas-review", "--reviews", "1", "--stress-pct", "20", "--report"]
    yield "comparison", [*CLI, "texas", "--expected-sha256", CASES["BD-231"][2]], 0
    yield "check-cover", [*review, saved], 0
    yield "duplicate", [*review, work / "bad-cover.json"], 8
    yield "recover", [*review, saved], 0
    if bead == "BD-232":
        return
    for key in ("BD-041", "BD-043", "BD-044"):
        _, case, pin = CASES[key]
        yield case, [*CLI, case, "--expected-sha256", pin], 0
    yield (
        "quote",
        [installed("FWASTE_BIN", "fwaste"), "--as-of", "2026-12-02T00:00:00Z", "quote", "special", *PROFILE],
        0,
    )
    quote = work / "quote.json"
    yield "measurement", [*CLI, "measurement", *PROFILE, "--quote", quote], 0
    root = work / "native"
    queue, report = root / "queue.json", root / "ranked.json"
    cmd = [*CLI, "contradictions"]
    run = [*cmd, "--mirror-binary", mirror, "--reviews", "3", "--rank-in"]
    price = [*PROFILE, "--lifetime-task", "task:example-e124", "--error-years", "1", "--quote"]
    draft = ["--scenario", work / "unpriced.json", *price]
    yield "bad-price", [*run, work / "wrong", *draft, work / "bad-quote.json"], 8
    yield "scenario", [*run, root, *draft, quote, "--texas-report", saved], 0
    direct = [mirror, "twin-tasks", "--queue", queue]
    yield "incumbent", direct, 0
    check = [*cmd, "--queue", queue, "--reviews", "3", "--report"]
    yield "filtered", [*direct, "--market", "scenario:pilot"], 0
    yield "reject-filter", [*check, work / "filtered.json"], 8
    yield "timeout", [*check, report, "--review-ms", "0"], 0
    yield "unequal", [*check, report, "--review-costs", work / "mixed.json"], 0
    yield "stale", [*check, report, "--texas-report", work / "bad-cover.json"], 8
    yield "reused-directory", [*run, root, "--queue", queue], 8
    yield "rank-21", [*run, work / "outside", "--queue", work / "boundary.json"], 8
    yield "outside-order", [mirror, "twin-tasks", "--queue", work / "outside/queue.json"], 0
    yield "supplied", [*run, work / "supplied", "--queue", queue], 0
    yield "reopen", [*check, report, "--texas-report", saved, *price, quote], 0


def prepare(work, name, result):
    if name == "comparison":
        forged = load(work / "comparison.json")
        cover = forged["result"]["witness"]["cover"]
        cover[-1] = cover[0]
        save(work / "bad-cover.json", json.dumps(forged).encode())
    if name == "quote":
        wrong = load(work / "quote.json")
        # The bad-price step challenges the strictly profitable counter.
        # Break-even happens to be the same cent for this particular quote.
        wrong["result"]["first_profitable_price_per_st"] = "61.77"
        save(work / "bad-quote.json", json.dumps(wrong).encode())
        draft = load(SCENARIO)
        for row in draft["other_tasks"]:
            if row["task"]["id"] == "task:example-e124":
                row["task"].pop("value")
        save(work / "unpriced.json", json.dumps(draft).encode())
    if name == "scenario":
        view = result["texas_review"]
        prices = {k: "250" for k, site in view["sites"].items() if not site["excluded_for"] and k not in MANDATORY}
        require(len(prices) == 52, "wrong cost population")
        prices["1006465"] = "250.01"
        save(work / "mixed.json", json.dumps(prices).encode())
        queue = (work / "native/queue.json").read_bytes()
        require(queue.count(b'"0.99999"') == 1, "missing score boundary")
        save(work / "boundary.json", queue.replace(b'"0.99999"', b'"1.00001"'))


def expected_step(bead, run_id, name, args, code, raw):
    reply = decode(raw)
    refusals, actions = harness.evidence(reply)
    if code == 8:
        reasons = {
            "duplicate": "minimum cover",
            "reject-filter": "ranked queue differs",
            "stale": "does not match the pinned join",
            "reused-directory": "new private queue directory",
            "rank-21": "rank 21 of 24",
            "bad-price": "first cent with strictly positive",
        }
        require(
            refusals == ["FWASTE-REF-531"]
            and len(actions) == 1
            and actions[0]["why"]
            and reasons[name] in reply["refusals"][0].get("why", reply.get("unavailable", ""))
            and "result" not in reply,
            f"{name} needs the expected refusal and remedy",
        )
    elif name == "quote":
        require(
            not refusals
            and len(actions) == 2
            and reply["result"]["verdict"] == "indeterminate"
            and reply["result"]["robust_accept_price_per_st"] == "61.78"
            and reply["result"]["first_profitable_price_per_st"] == "61.78"
            and reply["result"]["never_accept_at_or_below_per_st"] == "30.21",
            "wrong simulation quote",
        )
    else:
        require(not refusals and not actions and "result" in reply, f"{name} did not return a result")
        if name in ("scenario", "supplied", "reopen"):
            view = reply["result"]["texas_review"]
            require("review" in view, f"{name} could not complete its search. {view.get('unavailable')}")
    return {
        "log": "ADR-VER-04",
        "gate": GATE,
        "bead": bead,
        "run_id": run_id,
        "step": name,
        "command": shlex.join(args),
        "exit_code": code,
        "envelope_digest": "sha256:" + sha(raw),
        "refusal_codes": refusals,
        "next_actions": actions,
    }


def check_log(stream, bead, run_id, work, mirror):
    lines = stream.decode().splitlines()
    plan = list(steps(bead, work, mirror))
    require(len(lines) == len(plan) and stream.endswith(b"\n"), "incomplete or extra steps")
    for line, (name, args, code) in zip(lines, plan, strict=True):
        raw = (work / (name + ".json")).read_bytes()
        expected = expected_step(bead, run_id, name, list(map(str, args)), code, raw)
        require(parse_step(line, name) == expected, f"unexpected step or envelope at {name}")
    return len(plan)


def certificate(work):
    first = (work / "check-cover.json").read_bytes()
    require(first == (work / "recover.json").read_bytes(), "cover recovery changed")
    doc = load(work / "check-cover.json")
    view = doc["result"]
    require(
        doc["diagnostic_only"] is True
        and view["mandatory"] == MANDATORY
        and (view["minimum_cover"], view["independent"]) == (31, 21),
        "wrong cover",
    )
    stress = view["stress"]
    require(
        [r["conflicts"] for r in stress] == [172, 116, 87, 48]
        and [r["original_reach"] for r in stress] == [60, 58, 56, 40]
        and [r["best_single_ids"] for r in stress] == [TRIPLE[:1], TRIPLE[:2], TRIPLE[:2], TRIPLE[1:2]]
        and stress[2]["gap_reach"] == 24
        and view["review"]["selected"] == TRIPLE[1:2]
        and len(view["review"]["reached"]) == 15,
        "wrong stress comparison or stale nominal winner",
    )


def check_queue(work):
    def result(name):
        return load(work / (name + ".json"))["result"]

    def raw(path):
        return (work / path).read_bytes()

    queue, ranked = raw("native/queue.json"), raw("native/ranked.json")
    require(
        queue == raw("supplied/queue.json") and ranked == raw("incumbent.json") == raw("supplied/ranked.json"),
        "queue or native result changed",
    )
    rows = result("incumbent")["tasks"]
    first = ["accept", "liability", "capital", "survey", "e124", "lease", "route", "capacity", "haul", "volume"]
    last = ["road", "filing", "parcel", "monitor"]
    order = ["task:example-" + k for k in first] + SOURCE_IDS + ["task:example-" + k for k in last]
    require(
        [r["item"]["task"]["id"] for r in rows] == order
        and [r["tier"] for r in rows] == [3] * 4 + [2] * 3 + [1] * 2 + [0] * 15
        and [r["rank"] for r in rows] == list(range(1, 25)),
        "unexpected decision order",
    )
    require(
        [r["ranking_score"] for r in rows[:3]] == ["2.0000"] * 3
        and rows[19]["ranking_score"] == rows[20]["ranking_score"] == "1.0000",
        "lost raw-score ties",
    )
    e124 = result("measurement")
    price_challenge = load(work / "quote.json")
    price_challenge["result"]["first_profitable_price_per_st"] = "61.77"
    require(raw("bad-quote.json") == json.dumps(price_challenge).encode(),
            "the changed counter must differ from the original only at the profitable price")
    value = rows[4]["item"]["task"]["value"]
    require(
        not (work / "wrong").exists()
        and e124["quote_sha256"] == sha(raw("quote.json"))
        and value
        == next(
            i["task"]["value"] for i in load(SCENARIO)["other_tasks"] if i["task"]["id"] == "task:example-e124"
        ),
        "bad quote entered the native queue",
    )
    require(
        [Fraction(value[k]) * 100 for k in ("lo_usd", "hi_usd")] == e124["bounded_error"]["1"]["reduction_cents"]
        and e124["execution_authorized"] is False,
        "E124 bounds no longer agree",
    )
    require(result("filtered")["tasks"] == rows[:9] + rows[10:], "missing market filter challenge")
    outside = result("outside-order")["tasks"]
    why = load(work / "rank-21.json")["refusals"][0]["why"]
    require(
        outside[20]["item"]["task"]["id"] == SOURCE_IDS[-1]
        and SOURCE_IDS[-1] in why
        and "first 20" in why
        and not (work / "outside/ranked.json").exists(),
        "wrong rank-21 refusal",
    )

    source = result("contradictions")
    expected = {
        "count": 24,
        "queue_sha256": sha(queue),
        "report_sha256": sha(ranked),
        "source_ranks": dict(zip(SOURCE_IDS, range(11, 21), strict=True)),
    }
    view = result("scenario")["texas_review"]
    require(
        view["review"]["selected"] == TRIPLE
        and view["mandatory"] == MANDATORY
        and view["review"]["new_pairs_by_site"] == dict(zip(TRIPLE, (22, 20, 18), strict=True))
        and view["comparison_sha256"] == sha(raw("comparison.json")),
        "wrong nominal selection",
    )
    edges = {(p["higher_state"], p["higher_federal"]) for p in view["review"]["reached"]}
    require(len(edges) == 60 and ("1000090", "1002514") in edges, "lost or duplicated a distinct reversal")
    links = view["linked_tasks"]
    require(
        [t["rank"] for t in links] == [1, 2, 3, 4, 10, 16, 18, 20]
        and len(links[3]["review_sites"]) == 2
        and links[1]["latent_id"] == links[3]["latent_id"]
        and view["evidence_value_assigned"] is False
        and view["execution_authorized"] is False,
        "lost task identity or credited shared evidence",
    )
    for state, name, count in (("TX", "texas-source", 98), ("CA", "california-source", 93)):
        archive = result(name)
        ids = sorted([*archive["sites"], *archive["unmatched"]])
        require(ids == view["population"][state] and len(set(ids)) == count, f"{state} population changed")
    require(
        set(source["incomplete"]) == {"1007853", "1007854"} and source["compared"] == 149,
        "missing reporters or invented balances",
    )
    for name in ("scenario", "supplied", "reopen", "timeout", "unequal"):
        doc = load(work / (name + ".json"))
        answer = doc["result"]
        if name in ("scenario", "reopen"):
            price = answer.pop("lifetime_measurement")
            stated = {
                "cost_lo_usd": "10000",
                "cost_hi_usd": "10000",
                "delay_days": 3,
                "net_reduction_cents": [516592952, 516592953],
                "strict_improvement_at_low_cost": True,
                "strict_improvement_at_high_cost": True,
                "cost_completeness_verified": False,
                "purchase_authorized": False,
            }
            require(
                json.dumps(price["stated_cost_check"], sort_keys=True) == json.dumps(stated, sort_keys=True),
                f"{name} lost the stated cost, net regret bounds or limits on the result",
            )
            require(
                price["value"] == value
                and price["max_fee_cents"] == 517592952
                and price["quote_sha256"] == e124["quote_sha256"]
                and price["profile_sha256"] == e124["profile_sha256"]
                and price["action"] is None
                and price["execution_authorized"] is False
                and price["waste_acceptance_determination"] is False,
                "lost loss bounds or quote context",
            )
        origin = answer.pop("queue_origin", None)
        if name in ("scenario", "supplied"):
            require(
                origin["input"] == name
                and origin["economics_verified"] is False
                and origin["execution_authorized"] is False,
                "unverified economics promoted",
            )
            if name == "scenario":
                require(origin["scenario_sha256"] == sha(raw("unpriced.json")), "scenario changed")
        other = answer.pop("texas_review")
        require(
            doc["diagnostic_only"] is True and answer.pop("queue_check") == expected and answer == source,
            f"{name} changed ranking or source findings",
        )
        if name in ("timeout", "unequal"):
            reason = "timed out" if name == "timeout" else "one common exact cost"
            require(
                reason in other["unavailable"]
                and not other.keys() & {"minimum_cover", "independent", "review", "comparison_sha256", "stress"}
                and [x["rank"] for x in other["linked_tasks"]] == [16, 18]
                and all(other[k] == view[k] for k in ("sites", "population", "unmatched_tx", "mandatory")),
                f"{name} left a partial recommendation or dropped a site",
            )
        else:
            require(other == view, f"{name} changed the verified review")


def replay(bead, run_id, work, mirror, checker):
    print(f"Private replay files in {work}", file=sys.stderr)
    with (work / "steps.jsonl").open("xb") as log:
        for name, command, expected in steps(bead, work, mirror):
            args = list(map(str, command))
            start = time.monotonic()
            code, raw, err, expired = harness.run(args, 90)
            duration = int((time.monotonic() - start) * 1000)
            save(work / (name + ".json"), raw)
            if err:
                save(work / (name + ".stderr"), err)
            env, _ = harness.envelope_of(raw)
            codes, actions = harness.evidence(env or {})
            event = {
                "log": "ADR-VER-04",
                "gate": GATE,
                "bead": bead,
                "run_id": run_id,
                "step": name,
                "command": shlex.join(args),
                "exit_code": code,
                "envelope_digest": "sha256:" + sha(raw),
                "duration_ms": duration,
                "refusal_codes": codes,
                "next_actions": actions,
            }
            line = json.dumps(event, separators=(",", ":"))
            log.write((line + "\n").encode())
            log.flush()
            print(line, flush=True)
            if expired or code != expected:
                print(f"Inspect {work / (name + '.json')} and the next actions {actions}", file=sys.stderr)
                raise ValueError(f"{name} exited {code}, expected {expected}")
            expected_step(bead, run_id, name, args, expected, raw)
            if name == "recover":
                certificate(work)
            if name in ("comparison", "scenario", "quote"):
                prepare(work, name, env["result"])
    stream = (work / "steps.jsonl").read_bytes()
    count = check_log(stream, bead, run_id, work, mirror)
    if bead == "BD-234":
        check_queue(work)
    code, raw, err, expired = harness.run([checker, "--check-steps", run_id], 30, input_bytes=stream)
    if err:
        save(work / "schema.stderr", err)
    require(not expired and code == 0 and decode(raw) == {"steps": count}, "invalid Rust step schema")
    print(f"Verified {count} local steps, log SHA-256 {sha(stream)}", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bead", choices=("BD-232", "BD-234"))
    parser.add_argument("--work", type=Path, help="a new private directory under data/")
    args = parser.parse_args()
    run_id = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
    if not run_id.strip():
        parser.error("empty runner ID")
    checker = installed("FWASTE_KA_SELECT", "ka_select")
    mirror = None
    if args.bead == "BD-234":
        mirror = installed("FWASTE_MIRROR", "fwaste-mirror")
        installed("FWASTE_BIN", "fwaste")
    os.umask(0o077)
    data = Path("data")
    data.mkdir(mode=0o700, exist_ok=True)
    work = args.work
    if work is None:
        work = Path(tempfile.mkdtemp(prefix=args.bead.lower() + ".", dir=data))
    else:
        if data.resolve() not in work.resolve().parents:
            parser.error("keep local replay data under data/")
        work.mkdir(mode=0o700)
    replay(args.bead, run_id, work, mirror, checker)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, TypeError) as exc:
        print(f"Texas replay failed. {exc}", file=sys.stderr)
        sys.exit(5 if isinstance(exc, FileNotFoundError) else 8)
