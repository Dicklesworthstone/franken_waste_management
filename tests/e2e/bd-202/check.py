"""Propose the exact Sim commands, then verify the responses from the remote test."""
from copy import deepcopy
from hashlib import sha256
import json
from pathlib import Path
import shlex
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from step_log import capture_steps, distinct, parse_step, step_candidate, worker_outputs

CASE = json.loads((HERE / "case.json").read_bytes(), object_pairs_hook=distinct)
OCC = "42000000000000000000000000000001"
WHO = ["fwaste", "--principal", "forecast", "--mandate", "forecast grant.json"]
GATE = "GATE-LEDGER-01"
CUT = "2027-03-04T00:00:00Z"
AFTER = "2027-03-06T00:00:00Z"
EXPIRED = "1999-01-01T00:00:00Z"
UNSEEN = "0" * 32 + ":sha256:" + "0" * 64
REASON = "Commit the reviewed forecast plan after checking the authority and inputs."
LOOK = "Inspect the committed forecast registration and its witness."
LIST = "List the forecasts, resolutions and scores visible at this cut."


def require(ok, why):
    if not ok:
        raise ValueError(why)


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def digest(value, kind=None):
    prefix = b"" if kind is None else b"fwaste\0" + kind.encode() + b"\0v1\0"
    return "sha256:" + sha256(prefix + encode(value)).hexdigest()


def plan(record):
    proposal = digest(dict(verb="forecast.register", run="ledger", world="sim",
                           occurrence=OCC, record=record))
    return digest(dict(proposal=proposal, principal="forecast", mandate=CASE["grant"]))


def key(record):
    return OCC + ":" + digest(record, "effect-payload")


def changed():
    revised = deepcopy(CASE["record"])
    revised["dist"]["points"][0]["value"] = "9007199254740993.02"
    return revised


def command(argv, why):
    return dict(kind="cmd", argv=argv, why=why)


def inventory(registry=False):
    original, revised = CASE["record"], changed()
    effect = key(original)
    conflict = dict(kind="human", argv=[], why="reconcile intent, or mint a new occurrence")
    denial = command(["fwaste", "mandate", "show"], "`fwaste mandate show`")
    rows = []

    def step(name, argv, verb=None, action=None, exit_code=0, code=None):
        rows.append(dict(bead="BD-202", step=name, command=shlex.join(argv), verb=verb,
                         exit_code=exit_code, refusal_codes=["FWASTE-REF-" + code] if code else [],
                         next_actions=[action] if action else []))

    def preview(name, path, record):
        args = ["forecast", "register", "--run", "ledger", "--record", path, "--occurrence", OCC]
        commit = WHO + ["--commit", plan(record)] + args
        step(name, WHO + ["--plan"] + args, "forecast.register", command(commit, REASON))
        return commit

    commit = preview("offer", "offer.json", original)
    show = command(WHO + ["forecast", "show", "ledger", "--forecast", effect], LOOK)
    # The process with no receiver cannot publish its own success line.
    # Log the observer that reads the single surviving commit.
    observer = ["cargo", "test", "-j", "1", "--locked", "-p", "fwaste-cli", "--test",
                "recover_forecast", "--", "--exact", "lost_reply_and_earlier_forecast",
                "--nocapture", "--test-threads", "1"]
    step("disconnect", observer)
    for name in ("retry-a", "retry-b"):
        step(name, commit, "forecast.register", show)
    step("history", observer)
    status = ["effect", "status", effect, "--run", "ledger"]
    step("status", WHO + status, "effect.status")
    other = preview("revised", "revised.json", revised)
    step("changed", other, "forecast.register", conflict, 6, "532")
    step("wrong-key", WHO + ["effect", "status", key(revised), "--run", "ledger"],
         "effect.status", conflict, 6, "532")
    for name, requested in [("expired", effect), ("unseen", UNSEEN)]:
        step(name, WHO[:-1] + ["expired.json", "--as-of", EXPIRED,
                               "effect", "status", requested, "--run", "ledger"],
             "effect.status", denial, 7, "301")
    step("recovered", WHO + status, "effect.status")
    for name, cut in [("pending", "2098-03-03T23:59:59Z"), ("released", "2098-03-04T00:00:00Z"),
                      ("corrected", "2098-03-06T00:00:00Z"), ("earlier", "2098-03-04T00:00:00Z")]:
        step(name, ["fwaste", "forecast", "show", "ledger", "--as-known-at", cut], "forecast.show")

    if registry:
        offer = rows[0]
        rows.clear()
        step("late", WHO + ["--plan", "forecast", "register", "--run", "ledger",
                            "--record", "late.json", "--occurrence", OCC], "forecast.register",
             dict(kind="human", argv=[], why="re-register with a future horizon"), 3, "206")
        rows.append(offer)
        step("registration", commit, "forecast.register", show)
    for run in ("same", "same-rev", "both", "both-rev", "different", "different-rev"):
        for suffix, cut in [("", CUT)] + ([("-added", AFTER), ("-again", CUT)] if run == "same" else []):
            at = ["--as-known-at", cut]
            action = command(["fwaste", "forecast", "show", run] + at, LIST)
            step(run + suffix + "-monitor", ["fwaste", "forecast", "monitor", run,
                 "--monitor", "alarm.json"] + at, "forecast.monitor", action)
            step(run + suffix + "-table", ["fwaste", "forecast", "leaderboard", "--run", run,
                 "--model", "model", "--vintage", "first_release"] + at, "forecast.leaderboard", action)
    return [dict(r, bead="BD-016") for r in rows] if registry else rows


def registration(registry=False):
    bead = "bd-016" if registry else "bd-202"
    return dict(id="e2e:" + bead, gate=GATE, milestone="M0", rung="FI", **{"class": "exit"},
                argv=["bash", f"tests/e2e/{bead}/run.sh"] + (["--registered"] if registry else []),
                timeout_secs=2400,
                inputs=["registries/verbs.toml", "registries/refusals.toml",
                        "tests/e2e/bd-202/case.json", "tests/e2e/bd-202/check.py",
                        "tests/e2e/step_log.py", "tests/e2e/bd-027/cargo_wait.sh"]
                       + (["tests/e2e/bd-202/run.sh"] if registry else []),
                steps=inventory(registry))

def serial_orders(intervals, receipts, original, entries):
    """All linearizations of the observed retry calls after the durable append."""
    from itertools import permutations

    if (len(receipts) != 2 or entries != 1 or len(intervals) != 2
            or any(len(pair) != 2 or any(type(n) is not int for n in pair)
                   or pair[0] >= pair[1] for pair in intervals)
            or sorted(intervals[0] + intervals[1]) != list(range(4))):
        return []
    orders = []
    for order in permutations(range(2)):
        # A finished call must precede every call that starts after it.
        a, b = order
        if intervals[b][1] < intervals[a][0]:
            continue
        if all(receipts[i] == original for i in order):
            orders.append(order)
    return orders


def recovery(outputs, seen, r):
    from datetime import datetime, timezone
    from decimal import Decimal

    original = CASE["record"]
    event = key(original)
    for name, record in [("offer", original), ("revised", changed())]:
        require(r[name]["record"] == record and seen[name]["plan_digest"] == plan(record)
                and not seen[name]["receipts"], name + " changed the reviewed inputs")
    lost, race = seen["disconnect"], seen["history"]
    body, root = lost["row"], lost["root"]
    require(lost["lost_exit"] == 1 and body["seq"] == 0 and body["occurrence"] == OCC
            and not body["parents"] and body["kind"] == "forecast_registration"
            and body["world"] == "sim" and body["cell"] == "forecast-registry"
            and body["prior"] == "sha256:" + sha256(b"fwaste\0state-root\0v1\0genesis").hexdigest()
            and body["payload"] == dict(kind="effect-payload", len=len(encode(original)),
                                        digest=digest(original, "effect-payload"))
            and body["valid_start"] == original["horizon_start"]
            and body["valid_end"] == original["horizon_end"]
            and root == digest(body, "state-root"), "lost receipt or broken first link")
    tx = datetime.fromtimestamp(body["tx_time"], timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    require(lost["rows"] == race["rows"] == race["objects"] == 1 and race["root"] == root
            and race["fence"] == lost["restart"] > body["fence"] > 0
            and race["keys"] == [event, event] and tx < original["horizon_start"],
            "incorrect restart, witness or census")
    for name in ("retry-a", "retry-b", "status", "recovered"):
        require(seen[name]["receipts"] == ["cas:" + event] and r[name]["root"] == root
                and r[name]["seq"] == 0 and r[name].get("key", r[name].get("forecast")) == event, name)
    witness = dict(tx_time=tx, root=root, seq=0, strength=dict(kind="local_sequence"))
    require(r["retry-a"] == r["retry-b"] and r["retry-a"]["witness"] == witness
            and r["status"] == r["recovered"] and r["status"]["record"]["tx_time"] == tx,
            "recovered a different commitment")
    replies = [seen[s]["receipts"] for s in ("retry-a", "retry-b")]
    require(len(serial_orders(race["intervals"], replies, ["cas:" + event], race["rows"])) == 2,
            "barrier did not overlap both retries or a reply is impossible")
    for name in ("changed", "wrong-key", "expired", "unseen"):
        env = seen[name]
        require(not env["receipts"] and env["result"] is None and env["plan_digest"] is None
                and not env["refusals"][0]["evidence"]
                and all(t.encode() not in outputs[name] for t in (root, body["payload"]["digest"]))
                and tx.encode() not in encode(env["refusals"]),
                name + " exposed an existing commitment")
    require(outputs["expired"] == outputs["unseen"], "known and unknown status probes differ")
    for name, count in [("pending", 0), ("released", 1), ("corrected", 2), ("earlier", 1)]:
        forecasts = r[name]["forecasts"]
        require(len(forecasts) == 1 and forecasts[0]["record"] == original
                and forecasts[0]["forecast"] == event and forecasts[0]["witness"] == witness, name)
        releases = forecasts[0]["resolutions"]
        require(len(releases) == count, name + " crossed the evidence cut")
        for row, y in zip(releases, ["9007199254740993.00", "9007199254740993.05"]):
            loss = abs(Decimal(original["dist"]["points"][0]["value"]) - Decimal(y))
            require(row["outcome"] == dict(kind="value", value=y) and row["score"]["exact"] is True
                    and row["score"]["score"] == f"{loss:.18f}", "wrong absolute loss at " + name)
    require(r["earlier"] == r["released"], "later vintage rewrote the earlier view")


def validate(outputs, registry=False):
    seen = {k: json.loads(v, object_pairs_hook=distinct) for k, v in outputs.items()}
    r = {k: v.get("result") for k, v in seen.items()}
    if registry:
        require(not seen["late"]["receipts"] and not seen["late"]["result"], "late admission")
        record = CASE["record"]
        admitted = r["registration"]
        require(r["offer"]["record"] == record and seen["offer"]["plan_digest"] == plan(record)
                and admitted["seq"] == 0 and admitted["forecast"] == key(record)
                and admitted["witness"]["strength"] == {"kind": "local_sequence"}
                and admitted["may_back"]["public"]["allowed"] is False
                and admitted["may_back"]["public"]["refusal"] == "FWASTE-REF-216",
                "unwitnessed or publicly promoted registration")
    else:
        recovery(outputs, seen, r)
    for step in (k for k in r if k.endswith("-monitor")):
        tag = step[:-8]
        excluded = ("duplicate_baseline" if tag.startswith("both") or tag == "same-added"
                    else "different_observation" if tag.startswith("different") else None)
        table, alarm = r[tag + "-table"]["rows"], r[step]
        require(len(table) == 1 and alarm["comparisons"] == [table[0]["comparison"]], tag)
        comparison = table[0]["comparison"]
        pairs = int(excluded is None)
        loss = {"num": str(abs(110-100) - abs(100-100)), "den": "1"} if pairs else None
        require(comparison["pairs"] == table[0]["paired_with_baseline"] == pairs
                and comparison["mean_excess"] == loss and len(comparison["observations"]) == 1
                and comparison["observations"][0]["excluded"] == excluded
                and alarm["status"]["state"] == ("breached" if pairs else "insufficient")
                and alarm["recalibration_required"] is tag.startswith("same"), tag + " comparison")
    for view in ("-table", "-monitor"):
        require(r["same" + view] == r["same-again" + view], "earlier pairing changed")


def relay(stream, run_id, registry=False):
    rows = inventory(registry)
    names = [r["step"] for r in rows]
    noise, outputs = worker_outputs(stream, "BD016-OUTPUT" if registry else "BD202-OUTPUT", names)
    lines = [s.rstrip("\n") for s in noise if step_candidate(s)]
    require(len(lines) == len(rows) and list(outputs) == names, "missing or extra recovery step")
    for index, expected in enumerate(rows):
        raw = lines[index]
        name = expected["step"]
        verb = expected.pop("verb")
        step = parse_step(raw, name)
        require(step == dict(expected, log="ADR-VER-04", gate=GATE, run_id=run_id,
                             envelope_digest="sha256:" + sha256(outputs[name]).hexdigest()),
                "different command, result, run or capture at " + name)
        if verb is not None:
            e = json.loads(outputs[name], object_pairs_hook=distinct)
            require(e["verb"] == verb and e["exit"] == step["exit_code"]
                    and e["world"] == "sim" and e["next_actions"] == step["next_actions"]
                    and [f["code"] for f in e["refusals"]] == step["refusal_codes"], name)
    validate(outputs, registry)
    capture_steps(lines, outputs)
    print("\n".join(lines))


if __name__ == "__main__":
    registry = sys.argv[1:2] == ["--registry"]
    options = sys.argv[2:] if registry else sys.argv[1:]
    if options == ["--registration"]:
        print(json.dumps(registration(registry), indent=2))
    elif options == ["--worker"]:
        args = {r["step"]: shlex.split(r["command"]) for r in inventory(registry) if r["verb"]}
        late = dict(CASE["record"], horizon_start="2000-02-01", horizon_end="2000-03-01",
                    publication_by="2000-03-15")
        print(json.dumps(dict(spec=registration(registry), argv=args, case=CASE, revised=changed(),
                              late=late, expired=dict(CASE["grant"], expires_at_secs=946684800))))
    elif len(options) == 2 and options[0] == "--relay":
        relay(sys.stdin, options[1], registry)
    else:
        raise SystemExit("usage: check.py [--registry] --registration | --worker | --relay RUN_ID")
