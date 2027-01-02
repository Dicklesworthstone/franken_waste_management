"""Run the synthetic M0 handoff or recheck its original stdout in a private directory."""
import argparse
from datetime import datetime
from hashlib import sha256
import json
import locale
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys
import time
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parent))
from reference import (BEAD, BUNDLE, EARLY, FILES, GATE, INVENTORY, LATE, LOAD_CUT, LOAD_PREVIOUS,
                       MANIFEST, NAME, PIN, ROOT, check_conflict, check_gates, check_loads,
                       check_site, correction, digest, e124, encode, inputs, ledger, paths, pilot, require, same)
from step_log import distinct, integer

TOOLS = ("fwaste", "fwaste-verify")
LOCALES = (("C", "ANSI_X3.4-1968"), ("C.UTF-8", "UTF-8"))
MODES = ("cold", "warm")
CLOCK = {"receipt.export", "verify.bundle", "replay", "replay.diff"}
STEPS = "steps.jsonl"
FRAMES = "captures"
HEADER = {"fmt": "FMT-ENV-1", "world": "sim", "principal": None, "mandate": None,
          "receipts": [], "plan_digest": None, "determinism": "bitwise",
          "no_claim": dict.fromkeys(e124.FLAGS, False)}


def decode(raw):
    return json.loads(raw.decode("utf-8"), object_pairs_hook=distinct, parse_int=integer,
                      parse_constant=lambda _: require(False, "non-finite number"))


def regular(path):
    require(not path.is_symlink() and path.is_file(), "expected a regular file " + path.name)
    return path.read_bytes()


def write(path, raw):
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("xb") as output:
        output.write(raw)


def inventory(path, contents):
    require(path.is_dir() and not path.is_symlink(), "missing directory " + path.name)
    files = {}
    for child in path.rglob("*"):
        require(not child.is_symlink(), "unexpected link in " + path.name)
        if not child.is_dir():
            files[child.relative_to(path).as_posix()] = regular(child)
    require(files.keys() == contents.keys(), "unexpected or missing file in " + path.name)
    for name in contents:
        require(files[name] == contents[name], "substituted " + name)


def command(action, expected):
    require(set(action) == {"argv", "kind", "why"} and action["kind"] == "cmd" and action["why"].strip(),
            "expected one printed command with an explanation")
    same(action["argv"], expected, "printed argv")
    return action["argv"]


def frame(raw, argv, verb, code, refusal):
    require(raw.endswith(b"\n") and raw.count(b"\n") == 1, "expected one complete response line")
    env = decode(raw)
    expected = dict(HEADER, verb=verb, exit=code, ok=code == 0)
    same({k: env[k] for k in expected}, expected, "response header")
    require(env.keys() == expected.keys() | {"as_of", "result", "refusals", "next_actions"}, "response fields")
    if verb in CLOCK:
        stamp = datetime.strptime(env["as_of"], "%Y-%m-%dT%H:%M:%SZ")
        same(stamp.isoformat() + "Z", env["as_of"], "run timestamp")
    else:
        same(env["as_of"], argv[argv.index("--as-of") + 1], "observation time")
    codes = [] if refusal is None else [f"FWASTE-REF-{refusal:03}"]
    same([item["code"] for item in env["refusals"]], codes, "refusal codes")
    actions = env["next_actions"]
    require(isinstance(actions, list) and (not code or actions), "missing recovery")
    for action in actions:
        require(set(action) == {"kind", "argv", "why"} and action["why"].strip()
                and isinstance(action["argv"], list), "incomplete action")
        if action["kind"] == "human":
            same(action["argv"], [], "human advice")
        else:
            args = action["argv"]
            require(action["kind"] == "cmd" and args and args[0] in TOOLS, "unexpected tool")
            require(all(arg and not any(c in arg for c in ("/", "\\", "\0")) and arg != ".."
                        for arg in args), "author path in a printed command")
    for item in env["refusals"]:
        require(item["exit"] == code and item["next"] in actions, "unusable refusal")
    require(isinstance(env["result"], dict) if code in (0, 3, 4) else env["result"] is None,
            "inconsistent evidence for this outcome")
    return env


def normalized(env):
    # Only the wall clock of commands that cannot accept a business cut
    # may differ. Even the printed explanations and filing dates must agree.
    if env["verb"] in CLOCK:
        return {k: v for k, v in env.items() if k != "as_of"}
    return env


def record(step, run_id, argv, elapsed, raw, env):
    require(type(elapsed) is int and 0 <= elapsed < 2**64, "invalid duration")
    return dict(log="ADR-VER-04", gate=GATE, bead=BEAD, run_id=run_id, step=step,
                command=shlex.join(argv), exit_code=env["exit"], duration_ms=elapsed,
                envelope_digest=digest(raw), refusal_codes=[r["code"] for r in env["refusals"]],
                next_actions=env["next_actions"])


def execute(tools, cwd, home, language, argv):
    require(argv[0] in TOOLS and tools.is_absolute(), "use an installed tool")
    env = {"HOME": str(home), "TMPDIR": str(home), "PATH": str(tools), "TZ": "UTC", "LC_ALL": language}
    start = time.monotonic_ns()
    response = subprocess.run([str(tools / argv[0]), *argv[1:]], cwd=cwd, env=env, timeout=180,
                              stdin=subprocess.DEVNULL, capture_output=True)
    elapsed = (time.monotonic_ns() - start) // 1_000_000
    require(not response.stderr, "unexpected stderr from " + argv[0])
    return response.returncode, response.stdout, elapsed


class Trial:
    """Use the identical finite program for a live run and for offline inspection."""

    def __init__(self, work, run_id, tools, reading):
        self.work, self.run_id, self.tools = work, run_id, tools
        self.reading = reading
        self.log = work / STEPS
        self.captures = work / FRAMES
        self.names = set()
        self.runs = []
        self.lines = []
        self.current = "setup"
        if reading:
            require(self.captures.is_dir() and not self.captures.is_symlink(), "wrong capture directory")
            self.saved = iter(regular(self.log).splitlines(keepends=True))
        else:
            self.captures.mkdir(mode=0o700)
            self.log.touch(mode=0o600, exist_ok=False)

    def put(self, directory, files):
        if not self.reading:
            directory.mkdir(parents=True, exist_ok=True)
            for path, value in files.items():
                write(directory / path, value)

    def call(self, name, cwd, argv, verb, code=0, refusal=None):
        step = self.prefix + "-" + name
        self.current = step
        require(step not in self.names, "duplicate step")
        self.names.add(step)
        path = self.captures / sha256(step.encode()).hexdigest()
        if self.reading:
            line = next(self.saved, b"")
            require(line.endswith(b"\n") and line != b"\n", "missing or incomplete log line")
            capture = regular(path)
            require(capture.startswith(line), "changed order or log bytes")
            raw = capture[len(line):]
            elapsed = decode(line)["duration_ms"]
        else:
            actual, raw, elapsed = execute(self.tools, cwd, self.home, self.language, argv)
            if actual != code:
                write(self.work / "unexpected.stdout", raw)
                raise ValueError(f"expected exit {code}, got {actual}")
        try:
            env = frame(raw, argv, verb, code, refusal)
        except (ValueError, KeyError, TypeError, IndexError):
            if not self.reading:
                write(self.work / "unexpected.stdout", raw)
            raise
        expected = encode(record(step, self.run_id, argv, elapsed, raw, env)) + b"\n"
        if self.reading:
            require(line == expected, "command, run, status, recovery or digest changed")
        else:
            write(path, expected + raw)
            with self.log.open("ab") as log:
                log.write(expected)
        self.lines.append(expected)
        self.answers[name] = normalized(env)
        if self.runs:
            same(self.answers[name], self.runs[0][name], "response across locale and cache state")
        return env

    def finish(self):
        if self.reading:
            require(next(self.saved, None) is None, "unexpected steps after the last recovery")
        require(len(self.runs) == 4 and all(list(r) == list(self.runs[0]) for r in self.runs), "partial run")
        require(regular(self.log) == b"".join(self.lines), "log changed during inspection")
        same(sorted(p.name for p in self.captures.iterdir()), sorted(sha256(s.encode()).hexdigest()
             for s in self.names), "capture inventory")
        return digest(b"".join(self.lines))


def one(env, expected):
    action, = env["next_actions"]
    return command(action, expected)


def release():
    return ["--index", NAME["sites"], "--pin", PIN["sites"],
            "--cards", NAME["state_cards"], "--cards-pin", PIN["state_cards"]]


def check_help(result, data):
    same(result["build_milestone"], "M0", "tour milestone")
    examples = {k: dict(name="fwaste:example/" + k.replace("_", "-"), scope="synthetic",
                        text=data[k].decode(), sha256=PIN[k]) for k in FILES}
    same(result["examples"], examples, "all named examples")
    commands = {row["step"]: row["argv"] for row in result["steps"]}
    require(len(commands) == len(result["steps"]), "repeated tour step")
    expected = {
        9: ["wastedb", "bundle", "check", "--reference"],
        10: ["airspace", "status", "--survey", NAME["loads"], "--pin", PIN["loads"],
             "--def", "net_apparent", "--as-of", LOAD_CUT],
        11: ["quote", "special", "--profile", NAME["e124"], "--plan"],
        12: ["market", "paths", "--origin", "cell-17", "--network", NAME["network"],
             "--pin", PIN["network"], "--as-of", pilot.CUT],
        14: ["site", "show", "lmop:24", "--set", *release(), "--as-of", EARLY],
        15: ["site", "show", "lmop:24", "--set", *release(), "--as-of", LATE],
    }
    names = {value["name"]: NAME[k] for k, value in examples.items()}
    for step, args in expected.items():
        commands[step] = [names.get(s, s) for s in commands[step]]
        same(commands[step], ["fwaste", *args], "tour step " + str(step))
    return commands


def prepare(trial, sender, data, head):
    call = trial.call
    now = ["--as-of", LATE]
    help_env = call("tour", sender, ["fwaste", "robot-docs", "tour", *now], "robot-docs.tour")
    commands = check_help(help_env["result"], data)
    files = {NAME[k]: ex["text"].encode() for k, ex in help_env["result"]["examples"].items()}
    trial.put(sender, files)
    pack = call("reference", sender, commands[9] + now, "wastedb.bundle.check")["result"]
    require(pack["bundle_digest"] == BUNDLE and pack["matches_configured_pins"] is True
            and pack["binding_verified"] is True and pack["within_sidecar_cap"] is True
            and pack["active_root_checked"] is False, "expected the packaged W0 reference")
    road = call("paths-plan", sender, commands[12] + ["--plan"], "market.paths")
    expected = paths(data, "pricing-preview")
    same(road, expected, "priced paths plan")
    drive = one(road, expected["next_actions"][0]["argv"])

    load = call("loads-plan", sender, commands[10] + ["--plan"], "airspace.status")
    plan = load["result"]["plan"]
    require(plan["ready"] is True and plan["pin"] == PIN["loads"] and plan["survey"] == NAME["loads"]
            and plan["load_review"]["count_matches"] is True and plan["effects"] == [], "load plan")
    weigh = one(load, ["fwaste", "airspace", "status", "--def", "net_apparent", "--pin", PIN["loads"],
                       "--survey", NAME["loads"], "--as-of", LOAD_CUT])

    review = call("site-plan", sender, commands[14] + ["--plan"], "site.show")
    plan = review["result"]["plan"]
    require(plan["ready"] is True and plan["pin"] == PIN["sites"] and plan["cards_pin"] == PIN["state_cards"]
            and plan["effects"] == [] and plan["commit_supported"] is False, "site plan")
    show = one(review, ["fwaste", "site", "show", "lmop:24", *release()[4:], *release()[:4], "--set", "--as-of", EARLY])

    price = call("quote-plan", sender, commands[11] + ["--portable", *now], "quote.special")
    e124.analyze(data["e124"], encode(price))
    read_pin = price["result"]["plan"]["read_pin"]
    quote = command(price["next_actions"][0], ["fwaste", "quote", "special", "--profile", NAME["e124"],
                                               "--read-pin", read_pin, *now])
    proposed = call("receipt-plan", sender, ["fwaste", "receipt", "export", "ledger", "--out", "receipts", "--plan"],
                    "receipt.export")
    plan = proposed["result"]["plan"]
    require(plan["written"] is False and plan["head"] == head and plan["receipts"] == 3 and plan["effects"] == [],
            "export plan")
    export = one(proposed, ["fwaste", "receipt", "export", "ledger", "--out", "receipts"])
    if not trial.reading:
        require(not (sender / "receipts").exists(), "a review wrote receipts")
    return commands, files, drive, weigh, show, quote, export, price


def produce(trial, sender, data, bundle, report):
    commands, files, drive, weigh, show, quote, export, price = prepare(trial, sender, data, report["head"])
    call = trial.call
    network = call("paths", sender, drive, "market.paths")
    same(network, paths(data, "read-as-planned"), "delivered costs")
    loads = call("loads", sender, weigh, "airspace.status")
    check_loads(data, LOAD_CUT, loads["result"])
    site = call("site", sender, show, "site.show")
    check_site(data, EARLY, site["result"])
    offer = call("quote", sender, quote, "quote.special")
    terms = e124.analyze(data["e124"], encode(offer))
    proposed = dict(price["result"])
    proposed.pop("plan")
    same(offer, dict(price, result=proposed, next_actions=price["next_actions"][1:]), "reopened quote")
    require(terms["first_strictly_positive_price_cents_per_st"] == 6178 and offer["result"]["action"] is None,
            "unsupported quote or approval")

    exported = call("export", sender, export, "receipt.export")
    original = one(exported, ["fwaste-verify", "bundle", "receipts"])
    exported_report = dict(exported["result"])
    pin = digest(bundle[MANIFEST])
    portable = command(exported_report.pop("portable_check"), ["fwaste-verify", "bundle", ".", "--receipt-pin", pin])
    same(exported_report, dict(report, run="ledger", bundle="receipts", manifest_digest=pin), "exported receipts")
    if not trial.reading:
        inventory(sender / "receipts", bundle)
        # Import the bytes just produced, after checking them against the independently derived manifest.
        bundle = {key: regular(sender / "receipts" / key) for key in bundle}
    original_report = call("verify", sender, original, "verify.bundle")["result"]
    same(original_report, report, "ordinary bundle verification")
    diff = call("journal", sender, ["fwaste", "replay", "diff", "--a", "ledger", "--b", "receipts"], "replay.diff")
    same(diff["result"], dict(a="ledger", b="receipts", a_bundle_verified=False, b_bundle_verified=True,
         as_known_at=None, determinism="bitwise", entries=3, head=report["head"], kind="report", match=True),
         "original and exported journals")
    previous, agreement, boundary, review_pin = correction(bundle)
    trial.put(sender / "earlier", previous)
    compare = ["fwaste", "replay", "diff", "--a", "earlier", "--b", "receipts", "--as-known-at"]
    earlier = call("before-reversal", sender, [*compare, agreement["as_known_at"]], "replay.diff")
    same(earlier["result"], agreement, "agreement before reversal")
    divergence = call("missing-reversal", sender, [*compare, boundary["as_known_at"]], "replay.diff", 8, 531)
    remedy = one(divergence, ["fwaste", "replay", "diff", "--a", "earlier", "--as-known-at",
                              boundary["as_known_at"], "--b", "receipts", "--common-prefix",
                              "--read-pin", review_pin])
    resolved = call("inspect-reversal", sender, remedy, "replay.diff")
    same(resolved["result"], boundary, "last common root and first unmatched reversal")
    if not trial.reading:
        inventory(sender / "earlier", previous)
    checks = dict(paths=(drive, network), loads=(weigh, loads), site=(show, site), quote=(quote, offer))
    return commands, files, checks, portable, bundle


def receive(trial, root, sender, data, bundle, report, mode):
    recipient = trial.home
    trial.home = trial.sender_home
    commands, files, checks, portable, bundle = produce(trial, sender, data, bundle, report)
    trial.home = recipient
    call = trial.call
    active = root / "second reader"
    before = active if mode == "cold" else root / "empty inbox"
    trial.put(before / "receipts", {})
    for key, (argv, expected) in checks.items():
        code = None if key == "quote" else 253
        missing = call(key + "-absent", before, argv, expected["verb"], 5, code)
        require(all(a["kind"] == "human" for a in missing["next_actions"]), "no alternative unpinned import")
    absent = call("receipt-absent", before / "receipts", portable, "verify.bundle", 5)
    one(absent, portable)
    index = NAME["sites"]
    trial.put(before, {index: files[index]})
    show = checks["site"][0]
    missing = call("state-absent", before, show, "site.show", 5, 253)
    require("--cards-pin" in missing["next_actions"][0]["why"], "preserve the state pin")
    if mode == "cold":
        trial.put(active, {key: raw for key, raw in files.items() if key != index})
        trial.put(active / "receipts", bundle)
    if not trial.reading:
        inventory(active, {**files, **{"receipts/" + key: raw for key, raw in bundle.items()}})
    for key, (argv, expected) in checks.items():
        reopened = call(key + "-imported", active, argv, expected["verb"])
        same(reopened, expected, "recipient " + key)
    verified = call("receipt-imported", active / "receipts", portable, "verify.bundle")
    same(verified["result"], dict(report, manifest_digest=digest(bundle[MANIFEST])), "transferred receipts")
    replay = call("replay", active, ["fwaste", "replay", "receipts"], "replay")
    same(replay["result"], dict(kind="report", run="receipts", head=report["head"], determinism="bitwise",
         entries=3, payloads_verified=3, payloads_expired=0, torn_tail_bytes=0), "offline replay")
    return commands, files, checks, portable, bundle, active


def challenge(trial, root, sender, data, bundle, report, mode):
    commands, files, checks, portable, bundle, active = receive(trial, root, sender, data, bundle, report, mode)
    call = trial.call
    drive, weigh, show = (checks[key][0] for key in ("paths", "loads", "site"))
    earlier = call("roads-only", active, drive[:-1] + [pilot.ROADS], "market.paths", 5, 253)
    same(earlier, paths(data, "before-pricing"), "paths before pricing")
    assessed = call("before-cover", active, weigh[:-1] + [LOAD_PREVIOUS], "airspace.status")
    check_loads(data, LOAD_PREVIOUS, assessed["result"])
    denied = call("conflicting", active, show + ["--point"], "site.show", 4, 904)
    check_site(data, EARLY, denied["result"])
    explanation = one(denied, ["fwaste", "twin", "conflict", "show", "remaining:hh:2000004",
                               *release(), "--as-of", EARLY])
    conflict = call("inspect-conflict", active, explanation, "twin.conflict.show")
    check_conflict(data, conflict["result"])
    revised = call("revised", active, commands[15], "site.show")
    check_site(data, LATE, revised["result"])
    blocked = call("point-refused", active, commands[15] + ["--point"], "site.show", 3, 230)
    same(blocked["result"], revised["result"], "evidence retained on refusal")
    one(blocked, ["fwaste", "site", "show", "hh:2000004", "--set", *release(), "--as-of", LATE])

    # These substitutions retain the displayed prices and the three real
    # receipts. Checking the economics or the journal alone cannot catch them.
    wrong = root / ("other release " + mode)
    changed = dict(files)
    for key in ("network", "loads", "state_cards", "e124"):
        changed[NAME[key]] += b" "
    trial.put(wrong, changed)
    other = dict(bundle)
    other[MANIFEST] = b"".join(reversed(bundle[MANIFEST].splitlines(keepends=True)))
    require(other != bundle, "the challenge must change the manifest")
    trial.put(wrong / "receipts", other)
    for key, (argv, expected) in checks.items():
        refusal = call(key + "-changed", wrong, argv, expected["verb"], 8, 530)
        if key == "quote":
            one(refusal, ["fwaste", "quote", "special", "--portable", "--profile", NAME["e124"],
                          "--as-of", LATE, "--plan"])
    ordinary = call("other-manifest", wrong, ["fwaste-verify", "bundle", "receipts"], "verify.bundle")
    same(ordinary["result"], report, "valid but different manifest")
    denied = call("receipt-changed", wrong / "receipts", portable, "verify.bundle", 8, 530)
    one(denied, portable)
    for key, (argv, expected) in checks.items():
        restored = call(key + "-recovered", active, argv, expected["verb"])
        same(restored, expected, "recovery " + key)
    restored = call("receipt-recovered", active / "receipts", portable, "verify.bundle")
    same(restored["result"], dict(report, manifest_digest=digest(bundle[MANIFEST])), "recovered receipts")
    if not trial.reading:
        inventory(active, {**files, **{"receipts/" + key: raw for key, raw in bundle.items()}})
    now = ["--as-of", LATE]
    registered = call("gate-view", active, ["fwaste", "gate", "status", *now], "gate.status")
    independent = call("gate-check", active, ["fwaste-verify", "gates", *now], "verify.gates")
    same(registered["result"], independent["result"], "gate inventory")
    return check_gates(independent["result"])


def offline():
    interfaces = Path("/sys/class/net")
    require(sys.platform == "linux" and interfaces.is_dir() and {i.name for i in interfaces.iterdir()} == {"lo"},
            "use an isolated Linux installation with only loopback")


def run(trial):
    data = inputs()
    journal, bundle, report = ledger()
    for i, (language, codeset) in enumerate(LOCALES):
        root = trial.work / ("installation " + str(i + 1))
        trial.language = language
        if not trial.reading:
            offline()
            locale.setlocale(locale.LC_ALL, language)
            same(locale.nl_langinfo(locale.CODESET), codeset, "effective locale")
        for mode in MODES:
            trial.prefix = f"install-{i + 1}-{mode}"
            trial.current = trial.prefix
            trial.answers = {}
            trial.home = root / "recipient home"
            trial.sender_home = root / "sender home"
            sender = root / ("sender " + mode)
            if mode == "cold":
                trial.put(trial.home, {})
                trial.put(trial.sender_home, {})
            trial.put(sender / "ledger", journal)
            gates = challenge(trial, root, sender, data, bundle, report, mode)
            trial.runs.append(trial.answers)
            if not trial.reading:
                offline()
    pin = trial.finish()
    return dict(log_pin=pin, run_id=trial.run_id, checked_steps=len(trial.names),
                normalized_digest=digest(encode(trial.runs[0])), gates=gates,
                receipt_pin=digest(bundle[MANIFEST]), quote_cents_per_st=6178)


def input_pins():
    return {path: digest(regular(ROOT / path)) for path in INVENTORY}


def tool_pins(directory):
    result = {}
    for name in TOOLS:
        path = directory / name
        require(not path.is_symlink() and path.is_file() and os.access(path, os.X_OK),
                "supply an installed " + name)
        with path.open("rb") as binary:
            h = sha256()
            for block in iter(lambda: binary.read(1024 * 1024), b""):
                h.update(block)
            result[name] = "sha256:" + h.hexdigest()
    return result


def settings(machine, revision, pins):
    require(re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]{0,79}", machine), "supply a nonpersonal machine class")
    require(re.fullmatch("[a-f0-9]{40}", revision), "supply the admitted source revision")
    require(pins.keys() == set(TOOLS) and all(re.fullmatch("sha256:[0-9a-f]{64}", p) for p in pins.values()),
            "expected both installed program pins")
    return dict(machine_class=machine, source_revision=revision, tools=pins, inputs=input_pins(),
                reference_bundle=BUNDLE, world="sim", authorization="synthetic unprivileged reader",
                qualification="synthetic", seed=None, sampling="fixed inventory, no random draws",
                units=["ug", "t", "st", "cy", "yd3", "USD/st"],
                cuts=[pilot.ROADS, pilot.CUT, LOAD_PREVIOUS, LOAD_CUT, EARLY, LATE],
                trials=[dict(prefix=f"install-{n}-{mode}", locale=language, codeset=code, cache=mode)
                        for n, (language, code) in enumerate(LOCALES, 1) for mode in MODES],
                cache_scope="Cold uses new application directories. Warm rereads the retained import and homes. "
                            "OS and hardware caches are uncontrolled.",
                run_metadata=["duration_ms", "run_id", *[v + ".as_of" for v in sorted(CLOCK)]],
                time_source="monotonic_ns", timings=STEPS, latency_claim=False,
                toolchain="rust-toolchain.toml", source_revision_verified=False,
                network="loopback only", runner_approval=False, mcp_qualified=False)


def check_install(trial, result):
    # This is a post-run inspection, outside the stream it checks.
    argv = ["fwaste-verify", "steps", STEPS, "--run-id", trial.run_id, "--captures", FRAMES,
            "--log-pin", result["log_pin"], "--as-of", LATE]
    trial.current = "offline inspection"
    exit_code, raw, _ = execute(trial.tools, trial.work, trial.home, trial.language, argv)
    if exit_code != 0 and not trial.reading:
        write(trial.work / "inspection-failed.json", raw)
    require(exit_code == 0, "fwaste-verify steps rejected the complete capture directory")
    body = frame(raw, argv, "verify.steps", 0, None)["result"]
    for field, expected in dict(run_id=trial.run_id, log_digest=result["log_pin"], log_pin_checked=True,
                                checked_steps=result["checked_steps"], scenario=None, scenario_checked=False,
                                attestation_checked=False).items():
        same(body[field], expected, "independent frame check " + field)
    if not trial.reading:
        write(trial.work / "inspection.json", raw)
    return argv


def issue(trial, opts):
    pins = tool_pins(trial.tools)
    context = settings(opts.machine_class, opts.source_revision, pins)
    result = run(trial)
    result["frame_check"] = check_install(trial, result)
    same(tool_pins(trial.tools), pins, "installed binaries after the run")
    same(input_pins(), context["inputs"], "source inputs after the run")
    raw = encode(dict(context=context, result=result)) + b"\n"
    write(trial.work / "handoff.json", raw)
    return digest(raw), result


def replay(trial, pin):
    raw = regular(trial.work / "handoff.json")
    require(digest(raw) == pin, "handoff differs from the separately supplied pin")
    report = decode(raw)
    ctx = report["context"]
    same(ctx, settings(ctx["machine_class"], ctx["source_revision"], ctx["tools"]), "original conditions")
    require(trial.run_id == report["result"]["run_id"], "foreign run")
    result = run(trial)
    result["frame_check"] = check_install(trial, result)
    same(report, dict(context=ctx, result=result), "complete transfer")
    return pin, result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--installed", required=True, type=Path, help="installation bin directory")
    mode = parser.add_mutually_exclusive_group(required=True)
    mode.add_argument("--work", type=Path, help="new private output directory outside the checkout")
    mode.add_argument("--replay", type=Path, help="directory containing handoff.json, steps.jsonl and captures")
    parser.add_argument("--run-id", default=os.environ.get("FWASTE_E2E_RUN_ID"))
    parser.add_argument("--machine-class", help="nonpersonal hardware or VM class for this run")
    parser.add_argument("--source-revision", help="source commit of the installation")
    parser.add_argument("--handoff-pin", help="original sha256: digest received separately for replay")
    opts = parser.parse_args()
    if opts.replay:
        if not opts.handoff_pin or not opts.run_id or opts.machine_class or opts.source_revision:
            parser.error("replay needs the original --run-id and --handoff-pin only")
    elif not opts.machine_class or not opts.source_revision or opts.handoff_pin:
        parser.error("a new installation needs --machine-class and --source-revision")
    run_id = opts.run_id or "local-" + uuid.uuid4().hex
    if "FWASTE_E2E_RUN_ID" in os.environ and os.environ["FWASTE_E2E_RUN_ID"] != run_id:
        parser.error("the supplied run must match the runner ID")
    if not re.fullmatch("[A-Za-z0-9_.-]+", run_id):
        parser.error("supply a single run identifier")
    work = (opts.work or opts.replay).absolute()
    tools = opts.installed.resolve(strict=True)
    if work.is_symlink() or any(p.resolve().is_relative_to(ROOT) for p in (work, tools)):
        parser.error("use installed executables and a private directory outside the checkout")
    if not opts.replay:
        offline()
        work.mkdir(mode=0o700)
    trial = Trial(work.resolve(strict=True), run_id, tools, bool(opts.replay))
    try:
        pin, result = replay(trial, opts.handoff_pin) if opts.replay else issue(trial, opts)
    except (ValueError, TypeError, OSError, KeyError, IndexError, AttributeError,
            ArithmeticError, locale.Error, subprocess.SubprocessError) as exc:
        raise ValueError(f"{trial.current}: {exc}") from exc
    if not opts.replay:
        if "FWASTE_E2E_CAPTURE" in os.environ:
            from step_log import capture_steps
            outputs = {}
            for line in trial.lines:
                name = decode(line)["step"]
                path = trial.captures / sha256(name.encode()).hexdigest()
                capture = regular(path)
                require(capture.startswith(line), "capture changed after verification")
                outputs[name] = capture[len(line):]
            capture_steps((line[:-1].decode() for line in trial.lines), outputs)
        sys.stdout.buffer.write(b"".join(trial.lines))
    summary = dict(run_id=run_id, checked_steps=result["checked_steps"], handoff_pin=pin,
                   frame_check=result["frame_check"], latency_claim=False, signed=False,
                   mcp_qualified=False, exit_records_checked=False, gates_closable=False)
    if "FWASTE_E2E_CAPTURE" not in os.environ:
        print(encode(summary).decode(), file=sys.stdout if opts.replay else sys.stderr)


if __name__ == "__main__":
    os.umask(0o077)
    try:
        main()
    except (ValueError, OSError) as error:
        print(f"BD-205: {error}. Keep the original files and review the first divergence. "
              "Retry the complete demonstration in a new private directory.", file=sys.stderr)
        sys.exit(8)
