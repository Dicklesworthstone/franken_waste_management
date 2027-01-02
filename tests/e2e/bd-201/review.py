"""Compare selected M0 gate records with both installed readers (BD-201).

Run in a fresh private directory. The policy and the selected verification
responses have separate, independently supplied pins. This checks their
consequences, not the authority of whoever supplied the pins.
"""
import argparse
from contextlib import nullcontext
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tomllib
import uuid

E2E = Path(__file__).resolve().parents[1]
ROOT = E2E.parents[1]
sys.path.insert(0, str(E2E))
from step_log import capture_steps, distinct, integer

MILESTONE = "M0"
GATE = "GATE-VERIFY-01"


def require(condition, why):
    if not condition:
        raise ValueError(why)


def digest(raw):
    return "sha256:" + sha256(raw).hexdigest()


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def decode(raw):
    return json.loads(raw.decode("utf-8"), object_pairs_hook=distinct, parse_int=integer,
                      parse_constant=lambda _: require(False, "non-finite number"))


def write(path, data):
    with path.open("xb") as file:
        file.write(data)


def pinned(path, pin, label):
    require(not path.is_symlink() and path.is_file(), "expected a regular " + label)
    data = path.read_bytes()
    require(digest(data) == pin, "check the independent " + label + " pin")
    return data


def file_digest(path, destination=None):
    require(path.is_file() and not path.is_symlink(), "expected an ordinary file")
    h = sha256()
    with path.open("rb") as source, (destination.open("xb") if destination else nullcontext()) as output:
        while chunk := source.read(1 << 20):
            h.update(chunk)
            if output is not None:
                output.write(chunk)
    return "sha256:" + h.hexdigest()


def exits():
    # Read §55.3 separately from both compiled consumers. A later rerun and
    # a fixture for the same gate must not displace its early exit.
    table = tomllib.loads((ROOT / "registries/gates.toml").read_text(encoding="utf-8"))["gate"]
    due, early = {}, set()
    for row in table:
        if row["class"] != "exit" or MILESTONE not in (row["milestone"], row.get("also_due")):
            continue
        gate = row["id"]
        require(gate not in due, "reconcile duplicate gate arms in the register")
        due[gate] = row["rung"]
        if row.get("also_due") == MILESTONE:
            early.add(gate)
    require(early == {"GATE-DATA-03"} and len(due) == 22, "review the M0 exit inventory against §55.3")
    return due


def selection(raw, checkout, due):
    require(raw.endswith(b"\n"), "missing final line feed in the selection")
    selected = {}
    for position, line in enumerate(raw.splitlines(), 1):
        env = decode(line)
        row = env["result"]
        gate = row["gate"]
        require(gate in due and gate not in selected, f"foreign or repeated gate at line {position}")
        require(env["verb"] == "verify.record" and env["ok"] is True
                and type(env["exit"]) is int and env["exit"] == 0
                and row["counts"] is True and row["result"]["kind"] == "pass"
                and row["command"] == "gate:" + gate and row["class"] == "exit"
                and row["rung"] == due[gate] and row["milestone"] == MILESTONE,
                f"expected a passing whole-gate verification at line {position}")
        require(row["checkout"] == checkout, f"{gate} belongs to another checkout")
        require(all(re.fullmatch("sha256:[a-f0-9]{64}", value)
                    for value in (env["plan_digest"], row["record"])), f"missing approval for {gate}")
        selected[gate] = env
    require(selected.keys() == due.keys(), "missing selection for " + ", ".join(sorted(due.keys() - selected)))
    require(len({(env["result"]["closure"], env["result"]["toolchain"]) for env in selected.values()}) == 1,
            "the selections mix builds")
    return selected


def expire(policy, selected):
    # The trust interval is half-open. Withdraw every authorization for
    # this runner at its last selected signing second, including rotations.
    gate = max(selected, key=lambda g: (selected[g]["result"]["at"], g))
    row = selected[gate]["result"]
    runner, cut = row["runner"], row["at"]
    narrowed = []
    for rule in policy["runners"]:
        if rule["runner"] == runner:
            if rule["from"] >= cut:
                continue
            rule = dict(rule, until=min(rule["until"], cut))
        narrowed.append(rule)
    missing = {g for g, env in selected.items()
               if env["result"]["runner"] == runner and env["result"]["at"] >= cut}
    return dict(policy, runners=narrowed), missing


def inspect_view(view, selected, missing, *, expired=False):
    require(view["milestone"] == MILESTONE and view["records_checked"] is True, "wrong gate view")
    request = {gate: {"candidate": env["plan_digest"], "record": env["result"]["record"]}
               for gate, env in selected.items()}
    checked = view["selection"]
    require(checked["requested"] == request and not checked["outside"], "different selected records")
    require(sorted(checked["missing"]) == sorted(missing), "unexpected missing or surviving exits")
    require(bool(view["rejected"]) == expired, "review the rejected records")
    require(view["closable"] is (not missing) and view["due_exit_rows"] == 22
            and view["due_exit_rows_with_record"] == 22 - len(missing), "incorrect exit total")
    expected = {gate: [pins["record"]] for gate, pins in request.items() if gate not in missing}
    exits_seen = [r for r in view["gates"] + view["early_exits"] if r["class"] == "exit"]
    require(len(exits_seen) == 22 and {row["gate"] for row in exits_seen} == request.keys() | missing,
            "check the installed M0 gate inventory")
    for row in exits_seen:
        require(row["records"] == expected.get(row["gate"], []), "another run earned credit")
    if not missing:
        row = next(iter(selected.values()))["result"]
        complete = [item for item in view["candidates"] if not item["missing"]]
        require(len(complete) == 1 and all(complete[0][k] == row[k] for k in ("checkout", "closure", "toolchain")),
                "no unique complete build")


def inputs(trust="trust.json", chosen="chosen.jsonl", pin=None):
    args = ["--milestone", MILESTONE]
    if pin is not None:
        args += ["--read-pin", pin]
    return args + ["--records", "records", "--selected", chosen, "--trust", trust]


def read_action(preview, at):
    plan = preview["result"]["plan"]
    require(all(plan[k] is True for k in ("selection_checked", "records_checked", "closable", "ready"))
            and plan["due_exit_rows"] == plan["due_exit_rows_with_record"] == 22
            and plan["milestone"] == MILESTONE and plan["effects"] == [] and plan["commit_supported"] is False,
            "preview did not check the complete read-only selection")
    pin = plan["read_pin"]
    require(re.fullmatch(r"sha256:[a-f0-9]{64}", pin), "missing reviewed read pin")
    action, = preview["next_actions"]
    expected = ["fwaste", "gate", "status", *inputs(pin=pin), "--as-of", at]
    require(action["kind"] == "cmd" and action["argv"] == expected,
            "preview changed the read command, sources, pin or cut")
    return action["argv"]


def check_pair(call, at, selected):
    at_args = ["--as-of", at]
    status = ["fwaste", "gate", "status"]
    evidence = ["fwaste-verify", "gates"]
    actual = call("selected", [*evidence, *inputs(), *at_args])
    inspect_view(actual["result"], selected, set())
    preview = call("preview", [*status, *inputs(), *at_args, "--plan"])
    repeat = read_action(preview, at)
    require(call("read", repeat)["result"] == actual["result"], "the installed gate views disagree")
    return repeat, actual["result"]


def exercise(call, work, at, selected, policy):
    repeat, original = check_pair(call, at, selected)
    early = "GATE-DATA-03"
    omitted = {gate: env for gate, env in selected.items() if gate != early}
    changed = dict(selected)
    old = selected[early]["plan_digest"]
    changed[early] = dict(selected[early], plan_digest=old[:-1] + ("0" if old[-1] != "0" else "1"))
    for path, rows in [("omitted.jsonl", omitted), ("substituted.jsonl", changed)]:
        write(work / path, b"".join(encode(env) + b"\n" for env in rows.values()))
    expired, affected = expire(policy, selected)
    write(work / "expired.json", encode(expired) + b"\n")
    for name, args, rows, missing in (
        ("omitted", inputs(chosen="omitted.jsonl"), omitted, {early}),
        ("substituted", inputs(chosen="substituted.jsonl"), changed, {early}),
        ("expired", inputs(trust="expired.json"), selected, affected),
    ):
        flags = [*args, "--as-of", at]
        offline = call(name + "-offline", ["fwaste-verify", "gates", *flags], 8)
        status = call(name + "-status", ["fwaste", "gate", "status", *flags], 8)
        require(offline["result"] == status["result"] and offline["refusals"] == status["refusals"], "different gate refusals")
        inspect_view(offline["result"], rows, missing, expired=name == "expired")
    require(call("restored", repeat)["result"] == original, "the reviewed run changed after the controls")


def history(source, copy_to=None):
    """Snapshot only signed records and logs. Recheck the source after the last read."""
    require(source.is_dir() and not source.is_symlink(), "provide the full record directory")
    hashes = {}
    for entry in sorted(source.iterdir()):
        require(not entry.is_symlink(), "linked entry in the history")
        if not entry.is_dir():
            continue
        if copy_to:
            (copy_to / entry.name).mkdir(mode=0o700)
        for leaf in ("record.json", "log"):
            destination = copy_to / entry.name / leaf if copy_to else None
            hashes[(entry.name, leaf)] = file_digest(entry / leaf, destination)
    require(hashes, "no signed records to inspect")
    return hashes


def failure(step, expected, frame):
    # Only report identifiers from the shipped register. The raw history,
    # including caller-chosen directory names, stays in the private run.
    message = f"{step} expected exit {expected}"
    if frame.is_file():
        try:
            reply = decode(frame.read_bytes().split(b"\n", 1)[1])
            if reply["exit"] == 8 and reply["refusals"][0]["code"] == "FWASTE-REF-536":
                absent = set(reply["result"]["selection"]["missing"]) & exits().keys()
                message += " (FWASTE-REF-536)"
                if absent:
                    message += ". Missing approved exits " + ", ".join(sorted(absent))
        except (KeyError, ValueError, TypeError, IndexError):
            pass
    return message + ". Inspect the private failed.log and failed.err"


def check(opts):
    work = opts.work.absolute()
    tools = opts.installed.resolve(strict=True)
    require(tools.is_dir() and os.pathsep not in str(tools), "supply one installed program directory")
    run = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
    require(re.fullmatch("[a-zA-Z0-9_.-]+", run), "provide one run identifier")
    require(not any(p.resolve().is_relative_to(ROOT) for p in (tools, work)),
            "use installed executables and a new private directory outside the checkout")
    require(not work.resolve().is_relative_to(opts.records.resolve()), "keep the review outside the input history")
    require(re.fullmatch("[0-9a-f]{40}", opts.checkout), "supply the selected source revision")
    trust = pinned(opts.trust, opts.trust_pin, "policy")
    chosen = pinned(opts.selected, opts.selected_pin, "selection")
    files = {name: tools / name for name in ("fwaste", "fwaste-verify")}
    files["register"] = ROOT / "registries/gates.toml"
    pins = {name: file_digest(path) for name, path in files.items()}
    selected = selection(chosen, opts.checkout, exits())
    work.mkdir(mode=0o700)
    work = work.resolve()
    copies, captures = work / "records", work / "captures"
    copies.mkdir(mode=0o700)
    captures.mkdir(mode=0o700)
    write(work / "trust.json", trust)
    write(work / "chosen.jsonl", chosen)
    hashes = history(opts.records, copies)
    require(history(copies) == hashes, "records changed during transfer")
    env = {"HOME": str(work), "TMPDIR": str(work), "PATH": str(tools), "LC_ALL": "C", "TZ": "UTC"}
    lines, outputs = [], {}

    def call(step, argv, expected=0):
        args = [sys.executable, "-I", "-B", str(E2E / "harness.py"), "step",
                "--gate", GATE, "--bead", "BD-201", "--step", step, "--run-id", run,
                "--timeout", "300", "--expect", str(expected), "--", *argv]
        result = subprocess.run(args, cwd=work, stdin=subprocess.DEVNULL, capture_output=True,
                                timeout=330, env=dict(env, FWASTE_E2E_CAPTURE=str(captures)))
        frame = captures / sha256(step.encode()).hexdigest()
        if result.returncode:
            write(work / "failed.log", result.stdout)
            write(work / "failed.err", result.stderr)
            raise ValueError(failure(step, expected, frame))
        line = result.stdout
        captured = frame.read_bytes()
        require(line.endswith(b"\n") and captured.startswith(line), f"unmatched output at {step}")
        raw = captured[len(line):]
        reply = decode(raw)
        verb = "verify.gates" if argv[0] == "fwaste-verify" else "gate.status"
        require(reply["verb"] == verb and reply["as_of"] == opts.as_of, f"wrong command or cut at {step}")
        require([r["code"] for r in reply["refusals"]] == (["FWASTE-REF-536"] if expected else []),
                f"unexpected refusal at {step}")
        lines.append(line.decode("utf-8")[:-1])
        outputs[step] = raw
        return reply

    exercise(call, work, opts.as_of, selected, decode(trust))
    require(history(opts.records) == hashes == history(copies), "history changed during the checks")
    for original, name, pin in [(opts.selected, "chosen.jsonl", opts.selected_pin),
                                (opts.trust, "trust.json", opts.trust_pin)]:
        pinned(original, pin, name)
        pinned(work / name, pin, name)
    raw_log = ("\n".join(lines) + "\n").encode()
    write(work / "steps.jsonl", raw_log)
    verify = ["fwaste-verify", "steps", "steps.jsonl", "--run-id", run, "--captures", "captures",
              "--log-pin", digest(raw_log), "--as-of", opts.as_of]
    result = subprocess.run(verify, cwd=work, env=env, stdin=subprocess.DEVNULL,
                            capture_output=True, timeout=300)
    write(work / "inspection.json", result.stdout)
    require(result.returncode == 0, "the installed verifier refused the captured steps")
    report = decode(result.stdout)["result"]
    require(report["checked_steps"] == len(outputs) == 10 and report["run_id"] == run
            and report["log_pin_checked"] is True and report["log_digest"] == digest(raw_log),
            "incomplete inspection")
    require(all(file_digest(path) == pins[name] for name, path in files.items()),
            "installed program or gate register changed")
    capture_steps(lines, outputs)
    sys.stdout.buffer.write(raw_log)
    if "FWASTE_E2E_CAPTURE" not in os.environ:
        print(json.dumps(dict(checked_steps=len(lines), selected_exits=len(selected), checkout=opts.checkout,
                              promotion_authorized=False, frame_check=verify, inputs=pins)), file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("installed", "records", "trust", "selected", "work"):
        parser.add_argument("--" + name, required=True, type=Path)
    for name in ("checkout", "trust-pin", "selected-pin", "as-of"):
        parser.add_argument("--" + name, required=True)
    try:
        check(parser.parse_args())
    except (KeyError, IndexError, TypeError, OSError, AttributeError, UnicodeError,
            subprocess.SubprocessError, json.JSONDecodeError, RecursionError):
        message = "unavailable or malformed installation, records, policy, selection or reply"
    except ValueError as error:
        message = str(error)
    else:
        return 0
    print("BD-201: " + message + ". Preserve the originals. Check the independent approvals "
          "and repeat in a new private directory.", file=sys.stderr)
    return 8


if __name__ == "__main__":
    sys.exit(main())
