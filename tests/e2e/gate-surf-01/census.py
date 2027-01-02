"""BD-031, plan §57.13. Count which registered verbs really ran, from ADR-VER-04 step logs.

Registered and built are claims. This reads what the real CLI did: each step's command and exit. A verb worked only
if one of its own calls exited 0 or 4. Help, a --plan preview and a usage error show the grammar, not the work.

It fails (exit 8) when a built verb never succeeded, when a verb of a later milestone was not refused or got
through, or when a step names no registered verb yet succeeded.
"""
import argparse
import json
from pathlib import Path
import re
import shlex
import sys
import tomllib

ROOT = Path(__file__).resolve().parents[3]
sys.path.insert(0, str(ROOT / "tests/e2e"))
from step_log import parse_step

WORKED = (0, 4)
VALUED = {"--as-of", "--commit", "--world", "--principal", "--mandate"}
PLAIN = {"--json", "--plan"}


def registered(root=ROOT):
    with (root / "registries/verbs.toml").open("rb") as f:
        return tomllib.load(f)["verb"]


def built(root=ROOT):
    """The dispatch table as the CLI compiles it."""
    text = (root / "crates/fwaste-cli/src/run.rs").read_text(encoding="utf-8")
    found = re.search(r"pub const BUILT: \[&str; (\d+)\] = \[(.*?)\];", text, re.S)
    if not found:
        raise ValueError("run.rs has no BUILT table")
    ids = re.findall(r'"([^"]+)"', found[2])
    if len(ids) != int(found[1]) or len(set(ids)) != len(ids):
        raise ValueError("the BUILT table repeats or lacks a verb")
    return set(ids)


def read_command(command, words):
    """The verb a logged command names, and whether the call could have done its work."""
    argv = shlex.split(command)
    if argv[:1] == ["env"]:
        argv = argv[1:]
        while argv and re.match(r"[A-Za-z_][A-Za-z0-9_]*=", argv[0]):
            argv = argv[1:]
    if not argv or Path(argv[0]).name != "fwaste":
        return None, False
    rest, real, tokens = [], True, iter(argv[1:])
    for token in tokens:
        name, _, inline = token.partition("=")
        if name in VALUED:
            if not inline:
                next(tokens, None)
        elif name in PLAIN:
            real = real and name != "--plan"
        else:
            real = real and token not in ("--help", "-h")
            rest.append(token)
    lead = []
    for token in rest:
        if token.startswith("-"):
            break
        lead.append(token)
    if lead[:1] == ["help"]:
        return None, False
    for n in range(len(lead), -1, -1):
        if tuple(lead[:n]) in words:
            # Bare `fwaste` is triage. A word no verb starts with is not.
            return (None, False) if n == 0 and lead else (words[tuple(lead[:n])], real)
    return None, False


def census(lines, verbs, implemented):
    words = {tuple(v["words"]): v["id"] for v in verbs}
    ids = {v["id"] for v in verbs}
    if len(words) != len(verbs) or len(ids) != len(verbs):
        raise ValueError("duplicate verb in the register")
    if implemented - ids:
        raise ValueError(f"built but not registered: {sorted(implemented - ids)}")
    worked, refused, stray, steps = {}, {}, [], 0
    for line in lines:
        at = line.find("{")
        if at < 0 or '"log":"ADR-VER-04"' not in line:
            continue
        row = parse_step(line[at:].rstrip("\n"), "a census step")
        command = row["command"]
        verb, real = read_command(command, words)
        steps += 1
        if row["exit_code"] in WORKED and real:
            worked.setdefault(verb, command)
        elif row["exit_code"] not in WORKED and verb and row["refusal_codes"]:
            refused.setdefault(verb, command)
        elif row["exit_code"] in WORKED and verb is None and is_cli(command):
            stray.append(command)
    if not steps:
        raise ValueError("no ADR-VER-04 steps in the log")
    worked.pop(None, None)
    table = {}
    for v in verbs:
        row = table.setdefault(v["milestone"], dict(registered=0, built=0, worked=0, refused=0))
        row["registered"] += 1
        row["built"] += v["id"] in implemented
        row["worked"] += v["id"] in worked
        row["refused"] += v["id"] in refused
    section = {v["id"]: v["section"] for v in verbs}
    later = ids - implemented
    problems = (
        [f"{i} (plan §{section[i]}) is built, and no logged call of it exited 0 or 4"
         for i in sorted(implemented - set(worked))]
        + [f"{i} (plan §{section[i]}) is not built, yet `{worked[i]}` succeeded"
           for i in sorted(later & set(worked))]
        + [f"{i} (plan §{section[i]}) is not built, and no logged call shows its refusal"
           for i in sorted(later - set(refused))]
        + [f"`{c}` succeeded under no registered verb" for c in stray])
    return {"steps": steps, "milestones": dict(sorted(table.items())), "problems": problems}


def is_cli(command):
    """A CLI call that is not help: `help <verb>` and `--help` answer without a verb of their own."""
    argv = shlex.split(command)
    return (any(Path(a).name == "fwaste" for a in argv[:1])
            and not {"help", "--help", "-h"} & set(argv))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("log", nargs="+", type=Path, help="output that holds the step lines")
    args = parser.parse_args()
    lines = []
    for path in args.log:
        lines += path.read_text(encoding="utf-8", errors="replace").split("\n")
    report = census(lines, registered(), built())
    print(json.dumps(report, indent=1))
    return 8 if report["problems"] else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (ValueError, OSError, KeyError, TypeError) as exc:
        print(f"census: {exc}", file=sys.stderr)
        sys.exit(8)
