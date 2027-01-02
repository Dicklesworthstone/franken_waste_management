"""Work every airspace, drive and haul answer again in exact fractions, and hold a fwaste binary to them.

Runs the seven commands on the two worked files beside this script, then on random files. Local files only.
"""
import argparse
from contextlib import contextmanager
from fractions import Fraction as Q
import hashlib
import io
import json
import os
from pathlib import Path
import random
import shlex
import shutil
import sys
import tempfile
import uuid

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import harness
from step_log import parse_step

RUN_ID = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
BINARY = "fwaste"
CUT = "2026-07-01T00:00:00Z"


@contextmanager
def chdir(directory):
    # contextlib.chdir is absent on Python 3.9 and 3.10 workers.
    start = Path.cwd()
    os.chdir(directory)
    try:
        yield
    finally:
        os.chdir(start)


def invoke(step, argv, exit_code=0, refusal=None):
    assert argv[0] == "fwaste" and argv.count("--as-of") == 1
    args = argparse.Namespace(run_id=RUN_ID, step=step, gate="GATE-SURF-01", bead="BD-039",
                              command=[BINARY, *argv[1:]], timeout=45, expect=exit_code)
    folder = os.environ.get("FWASTE_E2E_CAPTURE")
    if folder is None:
        capture = io.BytesIO()
        if status := harness.execute(args, RUN_ID, capture):
            raise SystemExit(status)
        raw = capture.getvalue()
    else:
        # The harness reserves the output before the read and hides the runner's
        # directory from the child. Each invocation needs the original setting.
        try:
            status = harness.step(args)
        finally:
            os.environ["FWASTE_E2E_CAPTURE"] = folder
        if status:
            raise SystemExit(status)
        raw = (Path(folder) / hashlib.sha256(step.encode()).hexdigest()).read_bytes()
    header, _, stdout = raw.partition(b"\n")
    row = parse_step(header.decode(), step)
    assert (row["run_id"], row["step"], row["command"]) == (RUN_ID, step, shlex.join(args.command)), step
    assert row["envelope_digest"] == "sha256:" + hashlib.sha256(stdout).hexdigest(), step
    code = row["exit_code"]
    env, _ = harness.envelope_of(stdout)
    assert env, f"{step} gave no envelope, exit {code}"
    codes, actions = harness.evidence(env)
    assert row["refusal_codes"] == codes and row["next_actions"] == actions, step
    assert env["fmt"] == "FMT-ENV-1" and env["as_of"] == argv[argv.index("--as-of") + 1], step
    assert harness.status_error(env, code, codes) is None, step
    assert code == env["exit"] == exit_code and codes == ([refusal] if refusal else []), (step, code, codes, actions)
    return env


def pinned(words, option, path, cut=CUT):
    pin = "sha256:" + hashlib.sha256(path.read_bytes()).hexdigest()
    return ["fwaste", *words, option, str(path), "--pin", pin, "--as-of", cut]


def run(step, words, option, path, exit_code=0, refusal=None):
    return invoke(step, pinned(words, option, path), exit_code, refusal)["result"]


def check_dates(path):
    """The price date follows the road date. Follow the exact offered recovery under the earlier cut."""
    prices = ["market", "paths", "--origin", "cell-17"]
    no_roads = pinned(["geo", "snapshot", "list"], "--network", path, "2026-06-29T23:59:59Z")
    prior = invoke("before-roads", no_roads, 5, "FWASTE-REF-253")
    assert prior["result"] is None and "roads-2026-06" not in json.dumps(prior)
    cut = "2026-06-30T23:59:59Z"
    words = pinned(prices, "--network", path, cut)
    blocked = invoke("before-pricing", words, 5, "FWASTE-REF-253")
    plan = invoke("before-pricing-preview", [*words, "--plan"], 5, "FWASTE-REF-253")
    assert blocked["result"] is plan["result"] is None and blocked["refusals"] == plan["refusals"]
    remedy = blocked["refusals"][0]["next"]
    assert remedy in blocked["next_actions"] and remedy["kind"] == "cmd"
    assert remedy["argv"] == pinned(["geo", "snapshot", "list"], "--network", path, cut)
    roads = invoke("roads-without-prices", remedy["argv"])
    [row] = roads["result"]["snapshots"]
    assert row["as_of"] == "2026-06-30" and row["id"] == "roads-2026-06"
    open_plan = invoke("pricing-preview", [*pinned(prices, "--network", path), "--plan"])
    assert open_plan["result"]["plan"]["ready"] is True and "paths" not in open_plan["result"]
    [read] = open_plan["next_actions"]
    assert read["kind"] == "cmd" and "--plan" not in read["argv"]
    result = invoke("read-as-planned", read["argv"])["result"]
    assert result["snapshot"] == row and result["priced_on"] == "2026-07-01"
    assert result["paths"][0]["usd_per_st"] == {"lo": "52.80", "hi": "61.07"}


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
        daily = p.get("st_per_day")
        if None not in every and all(l["allows"] for l in p["law"]) and (daily is None or Q(daily) > 0):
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
    assert report["priced_on"] == f["path_set"]["priced_on"] and report["snapshot"] == listed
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
        assert [p["path"] for p in report["paths"]] == [key for key, r in rows.items() if r["node"] == node]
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
        actual = caught["catchment"]["origins"][0]
        assert actual["standing"] == want and caught["catchment"]["legal_market"] is False, (node, want)
        assert [r["path"] for r in caught["paths"]] == [key for key, r in rows.items() if r["node"] == node]
        if us is not None:
            holds(actual["usd_per_st"], us, 2, node)
        else:
            assert actual["usd_per_st"] is None
        assert set(actual["others_usd_per_st"]) == set(least) - {node}
        for rival, price in actual["others_usd_per_st"].items():
            holds(price, least[rival], 2, rival)


def check_constraints(path):
    """Keep the roads fixed while capacity and transfer eligibility change."""
    f = json.loads((HERE / "network.json").read_text())
    direct, through, southern = f["path_set"]["paths"]
    paths = ["market", "paths", "--origin", "cell-17"]
    north = ["market", "catchment", "show", "north-landfill", "--paths"]
    south = ["market", "catchment", "show", "south-landfill", "--paths"]
    time = ["geo", "time", "--from", "cell-17", "--to", "north-landfill"]
    direct["st_per_day"] = "0.000"
    path.write_text(json.dumps(f))
    priced = run("closed-direct", paths, "--network", path)["paths"]
    assert priced[0]["stopped_by"] == ["zero_capacity"] and not priced[0]["usable"]
    assert priced[0]["usd_per_st"] is None and priced[0]["assumes"]["st_per_day"] == "0.000"
    assert priced[1]["stopped_by"] == [{"law": "flow_control"}]
    assert priced[2]["usd_per_st"] == {"lo": "45.88", "hi": "57.39"}
    row = run("closed-north", north, "--network", path)
    assert row["paths"] == priced[:2] and row["catchment"]["origins"][0]["standing"] == "unreachable"
    row = run("closed-south", south, "--network", path)["catchment"]["origins"][0]
    assert row["standing"] == "dominated" and row["others_usd_per_st"] == {}
    # A lawful transfer now supplies the northern price. Its daily figure
    # is a filed constraint, not an assurance of uncommitted capacity.
    through["law"][0]["allows"] = True
    path.write_text(json.dumps(f))
    check_network("alternative", path)
    southern["service"] = "clean fill only"
    path.write_text(json.dumps(f))
    distinct = run("separate-services", paths, "--network", path)["paths"]
    assert distinct[1]["assumes"]["service"] != distinct[2]["assumes"]["service"]
    for label, extra in (("mixed", []), ("mixed-preview", ["--plan"])):
        assert run(label, north + extra, "--network", path, 3, "FWASTE-REF-210") is None

    f = json.loads((HERE / "network.json").read_text())
    snapshot = f["snapshots"][0]
    reverse = snapshot["legs"].pop(1)
    assert (reverse["from"], reverse["to"]) == ("junction-4", "cell-17")
    bind(f)
    path.write_text(json.dumps(f))
    rows = run("return-only", paths, "--network", path)["paths"]
    assert rows[0]["stopped_by"] == [{"no_road": ["junction-4", "cell-17"]}]
    assert [r["usd_per_st"] for r in rows] == [r["usd_per_st"] for r in priced]
    loaded = run("loaded-drive", time, "--network", path)["paths"][0]
    assert loaded["minutes"] == {"lo": "30.00", "hi": "39.00"} and loaded["miles"] == "21.50"
    snapshot["legs"][0]["miles"] = "-70"
    bind(f)
    path.write_text(json.dumps(f))
    for label, extra in (("bad-distance", []), ("bad-distance-preview", ["--plan"])):
        assert run(label, time + extra, "--network", path, 4, "FWASTE-REF-254") is None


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
    located = shutil.which(options.binary)
    if not located:
        parser.error("supply a built fwaste executable")
    binary = Path(located).absolute()
    os.environ["PATH"] = os.pathsep.join([str(binary.parent), os.environ.get("PATH", os.defpath)])
    BINARY = binary.name
    if shutil.which(BINARY) != str(binary):
        parser.error("could not select the supplied fwaste executable")
    # The logged commands and every emitted action should be the same on a
    # second machine. Keep checkout and scratch paths out of the evidence.
    root = HERE.parents[2]
    files = HERE.relative_to(root)
    with chdir(root):
        check_dates(files / "network.json")
        check_survey("survey", files / "survey.json")
        check_network("network", files / "network.json")
    with tempfile.TemporaryDirectory() as scratch, chdir(scratch):
        path = Path("case.json")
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
        check_constraints(path)
        rng = random.Random(options.seed)
        for i in range(options.random):
            put(random_survey(rng))
            check_survey(f"random-{i}", path)
            put(random_network(rng))
            check_network(f"random-{i}", path)
    print(f"bd-039: every answer matches exact fractions, on the worked files and {options.random} random pairs "
          f"(seed {options.seed}), under {RUN_ID}", file=sys.stderr if "FWASTE_E2E_CAPTURE" in os.environ else sys.stdout)


if __name__ == "__main__":
    main()
