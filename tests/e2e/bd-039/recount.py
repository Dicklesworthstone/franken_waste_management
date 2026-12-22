"""Work every airspace, drive and haul answer again in exact fractions, and hold a fwaste binary to them.

Runs the seven commands on the two worked files beside this script, then on random files. Local files only.
"""
import argparse
from fractions import Fraction as Q
import hashlib
import json
import os
from pathlib import Path
import random
import shlex
import sys
import tempfile
import time
import uuid

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import harness

RUN_ID = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
BINARY = "fwaste"


def run(step, words, option, path, exit_code=0, refusal=None):
    pin = "sha256:" + hashlib.sha256(path.read_bytes()).hexdigest()
    argv, start = ["fwaste", *words, option, str(path), "--pin", pin], time.monotonic()
    code, stdout, stderr, late = harness.run([BINARY, *argv[1:]], 45)
    env, _ = harness.envelope_of(stdout)
    assert env and not late, f"{step} gave no envelope, exit {code}, stderr {stderr[-300:]!r}"
    codes, actions = harness.evidence(env)
    print(json.dumps(dict(log="ADR-VER-04", gate="GATE-SURF-01", bead="BD-039", run_id=RUN_ID, step=step,
                          command=shlex.join(argv), exit_code=code, duration_ms=int((time.monotonic() - start) * 1000),
                          envelope_digest="sha256:" + hashlib.sha256(stdout).hexdigest(), refusal_codes=codes,
                          next_actions=actions), separators=(",", ":")), flush=True)
    assert code == env["exit"] == exit_code and codes == ([refusal] if refusal else []), (step, code, codes, actions)
    return env["result"]


def span(filed):
    return Q(filed[0]), Q(filed[1])


def plus(*spans):
    return sum(s[0] for s in spans), sum(s[1] for s in spans)


def holds(shown, exact, places, what):
    """The printed range encloses the exact one, and is no more than one last digit wider at either end."""
    digit = Q(1, 10**places)
    for side, end, out in ((shown["lo"], exact[0], -1), (shown["hi"], exact[1], 1)):
        if end is None:
            assert side is None and shown["bounded"] is False, (what, shown)
            continue
        assert len(side.partition(".")[2]) == places, (what, side)
        assert 0 <= (Q(side) - end) * out < digit, (what, side, float(end))


def over(top, bottom):
    return top[0] / bottom[1], top[1] / bottom[0] if bottom[0] > 0 else None


def check_survey(name, path):
    f = json.loads(path.read_text())
    mass, volume = f["mass"], f["volume"]
    waste, adc = span(mass["waste"]), span(mass["alternative_cover"])
    inside, cover, surveyed = (span(volume[k]) for k in ("waste", "cover", "surveyed"))
    credited = plus((Q(0), Q(0)), *(span(z["settled"]) for z in f["zones"] if z["settlement_credited"]))
    residual = (surveyed[0] - inside[1] - cover[1] + credited[0], surveyed[1] - inside[0] - cover[0] + credited[1])
    parts = dict(gross=(waste, plus(inside, cover)), waste_only=(waste, inside),
                 net_apparent=((waste[0], waste[1] + adc[1]), surveyed))
    for kind, (top, bottom) in parts.items():
        report = run(f"{name}-{kind}", ["airspace", "auf", "--def", kind], "--survey", path)
        holds(report["auf"]["st_per_yd3"], over(top, bottom), 6, kind)
        holds(report["auf"]["yd3_per_st"], over((max(bottom[0], Q(0)), bottom[1]), top), 6, kind)
        holds(report["residual_yd3"], residual, 6, "residual")
    usable = [z for z in f["zones"] if z["authorized"] and z["construction"] == "accepted"
              and (z["cover"] != "final" or z["refill_authorized"]) and Q(z["remaining"][1]) > 0]
    room = plus((Q(0), Q(0)), *(span(z["remaining"]) for z in usable))
    report = run(f"{name}-status", ["airspace", "status", "--zones", "--def", "net_apparent"], "--survey", path)
    holds(report["airspace"]["usable_yd3"], room, 6, "usable")
    today = [span(z["remaining"]) for z in usable if z["placement"] == "accepting"]
    holds(report["airspace"]["accepting_today_yd3"], plus((Q(0), Q(0)), *today), 6, "today")
    assert [z["id"] for z in report["zones"] if z["usable"]] == [z["id"] for z in usable]
    lo, hi = over(*parts["net_apparent"])
    tons = lo * room[0], hi * room[1] if hi is not None else (None if room[1] else Q(0))
    holds(report["airspace"]["holds"]["st"], tons, 6, "tons")


def worked(f):
    """Each path's stops, one-way minutes and miles, and delivered cost, or None if something stops it."""
    legs = {(l["from"], l["to"]): l for l in f["snapshots"][0]["legs"]}
    way = lambda stops: [legs.get(pair) for pair in zip(stops, stops[1:])]
    rows = {}
    for p in f["path_set"]["paths"]:
        out = [leg for s in p["stages"] for leg in way(s["out"])]
        every = out + [leg for s in p["stages"] for leg in way(s["back"])]
        minutes = None if None in out else plus(*(span(l["minutes"]) for l in out))
        miles = None if None in out else sum(Q(l["miles"]) for l in out)
        cost = None
        if None not in every and all(l["allows"] for l in p["law"]):
            cost = plus(*(span(c) for c in p["usd_per_st"].values()))
            for s in p["stages"]:
                trip, rate = plus(*(span(l["minutes"]) for l in way(s["out"]) + way(s["back"]))), span(s["usd_per_minute"])
                cost = plus(cost, over((trip[0] * rate[0], trip[1] * rate[1]), span(s["st_per_load"])))
        rows[p["id"]] = dict(origin=p["stages"][0]["out"][0], node=p["stages"][-1]["out"][-1], minutes=minutes,
                             miles=miles, cost=cost)
    return rows


def check_network(name, path):
    f = json.loads(path.read_text())
    snapshot, rows = f["snapshots"][0], worked(f)
    [listed] = run(f"{name}-list", ["geo", "snapshot", "list"], "--network", path)["snapshots"]
    shown = run(f"{name}-show", ["geo", "snapshot", "show", listed["id"]], "--network", path)
    assert shown["snapshot"] == listed and shown["legs"] == snapshot["legs"]
    assert listed["digest"] == f["path_set"]["snapshot_digest"] and listed["as_of"] == snapshot["as_of"]
    report = run(f"{name}-paths", ["market", "paths", "--origin", "cell-17"], "--network", path)
    assert [p["path"] for p in report["paths"]] == list(rows)
    for p in report["paths"]:
        cost = rows[p["path"]]["cost"]
        assert p["usable"] == (cost is not None) == (not p["stopped_by"]), p["path"]
        if cost is None:
            assert p["usd_per_st"] is None, p["path"]
        else:
            holds(p["usd_per_st"], cost, 2, p["path"])
    least = {}
    for row in rows.values():
        if row["cost"]:
            old = least.get(row["node"], row["cost"])
            least[row["node"]] = min(old[0], row["cost"][0]), min(old[1], row["cost"][1])
    for node in ("north-landfill", "south-landfill"):
        report = run(f"{name}-time-{node}", ["geo", "time", "--from", "cell-17", "--to", node], "--network", path)
        for p in report["paths"]:
            row = rows[p["path"]]
            assert (p["status"] == "answered") == (row["minutes"] is not None), p["path"]
            if row["minutes"]:
                holds(p["minutes"], row["minutes"], 2, p["path"])
                assert abs(Q(p["miles"]) - row["miles"]) <= Q(1, 200), p["path"]
        us, them = least.get(node), [c for n, c in least.items() if n != node]
        want = ("unreachable" if us is None else "lost" if any(r[1] < us[0] for r in them)
                else "dominated" if all(us[1] < r[0] for r in them) else "contested")
        caught = run(f"{name}-catchment-{node}", ["market", "catchment", "show", node, "--paths"], "--network", path)
        assert caught["catchment"]["origins"][0]["standing"] == want, (node, want)


def bind(f):
    s = json.dumps(f["snapshots"][0], sort_keys=True, separators=(",", ":"), ensure_ascii=False)
    f["path_set"]["snapshot_digest"] = "sha256:" + hashlib.sha256(s.encode()).hexdigest()


def spread(rng, lo, hi, places=2):
    a, b = sorted(rng.randint(lo * 10**places, hi * 10**places) for _ in range(2))
    return [f"{n // 10**places}.{n % 10**places:0{places}d}" for n in (a, b)]


def random_survey(rng):
    f = json.loads((HERE / "survey.json").read_text())
    f["mass"].update(waste=spread(rng, 1, 900_000), alternative_cover=spread(rng, 0, 50_000))
    f["volume"].update(waste=spread(rng, 1, 1_500_000), cover=spread(rng, 0, 300_000), surveyed=spread(rng, 1, 1_500_000))
    if rng.random() < 0.3:
        f["volume"]["surveyed"][0] = "-" + spread(rng, 0, 900)[0]
    for z in f["zones"]:
        z.update(remaining=spread(rng, 0, 5_000_000), settled=spread(rng, 0, 90_000), cover=rng.choice(["none", "daily", "interim", "final"]),
                 placement=rng.choice(["accepting", "idle"]), construction=rng.choice(["built", "accepted", "accepted"]),
                 authorized=rng.random() < 0.8, refill_authorized=rng.random() < 0.3)
        open_ = z["authorized"] and z["construction"] == "accepted" and (z["cover"] != "final" or z["refill_authorized"])
        z["settlement_credited"] = open_ and rng.random() < 0.6
    return f


def random_network(rng):
    f = json.loads((HERE / "network.json").read_text())
    legs = f["snapshots"][0]["legs"]
    for l in legs:
        l.update(minutes=spread(rng, 1, 90), miles=spread(rng, 1, 70)[0])
    if rng.random() < 0.5:
        legs.pop(rng.randrange(len(legs)))
    for p in f["path_set"]["paths"]:
        p["law"][0]["allows"] = rng.random() < 0.7
        for s in p["stages"]:
            s.update(usd_per_minute=spread(rng, 1, 4), st_per_load=spread(rng, 5, 25))
        p["usd_per_st"] = {k: spread(rng, 0, 80) for k in p["usd_per_st"]}
    bind(f)
    return f


def main():
    global BINARY
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="fwaste")
    parser.add_argument("--random", type=int, default=20, help="random files of each kind")
    parser.add_argument("--seed", type=int, default=39)
    options = parser.parse_args()
    BINARY = options.binary
    check_survey("survey", HERE / "survey.json")
    check_network("network", HERE / "network.json")
    with tempfile.TemporaryDirectory() as scratch:
        path = Path(scratch) / "case.json"
        put = lambda f: path.write_text(json.dumps(f))
        # Surveys on two datums, and older paths on a snapshot dated a day later with every distance the same.
        f = json.loads((HERE / "survey.json").read_text())
        f["surveys"][1]["datum"] = "EPSG:6420+5703/base-B"
        put(f)
        run("two-datums", ["airspace", "auf", "--def", "gross"], "--survey", path, 3, "FWASTE-REF-114")
        f = json.loads((HERE / "network.json").read_text())
        f["snapshots"][0]["as_of"] = "2026-07-01"
        put(f)
        run("older-paths", ["market", "paths", "--origin", "cell-17"], "--network", path, 4, "FWASTE-REF-231")
        bind(f)
        put(f)
        check_network("worked-again", path)
        rng = random.Random(options.seed)
        for i in range(options.random):
            put(random_survey(rng))
            check_survey(f"random-{i}", path)
            put(random_network(rng))
            check_network(f"random-{i}", path)
    print(f"bd-039: every answer matches exact fractions, on the worked files and {options.random} random pairs "
          f"(seed {options.seed}), under {RUN_ID}")


if __name__ == "__main__":
    main()
