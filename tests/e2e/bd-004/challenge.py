"""Alter one fact at a time in the actual same-cut test responses, preserving matching digests."""
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import batch
from admission import canonical, require


def challenge(run, stream):
    logs, originals = batch.check(run, stream)
    for name, path, replacement in [
        ("baseline", ("result", "prefix_digest"), "sha256:" + "0" * 64),
        ("sibling-outage", ("result", "snapshot", "baseline_immutable"), 0),
        ("status-outage", ("result", "source"), "epa.echo"),
        ("status-drift", ("result", "as_known_at"), batch.OUTAGE),
        ("deny-outage", ("refusals", 0, "cause"), "other source"),
        ("deny-id-drift", ("refusals", 0, "retry"), "never"),
        ("again-drift", ("refusals", 0, "next", "why"), "Run fwaste-mirror quarantine for another release."),
        ("tasks-outage", ("result", "count"), True),
        ("tasks-drift", ("result", "tasks", 1, "opened_at"), batch.RECOVERY),
        ("tasks-drift", ("result", "tasks", 0, "task_id"), "qtask:other"),
        ("recovered", ("result", "extra"), True),
        ("publish", ("result", "catalog_digest"), "sha256:" + "1" * 64),
        ("publish", ("result", "rights_digest"), "sha256:" + "2" * 64),
    ]:
        env = json.loads(originals[name])
        value = env
        for key in path[:-1]:
            value = value[key]
        value[path[-1]] = replacement
        if path[0] == "refusals":
            env["next_actions"] = [env["refusals"][0]["next"]]
        body = canonical(env) + b"\n"
        require(body != originals[name], "empty change to " + name)
        lines = list(logs)
        index = list(originals).index(name)
        row = json.loads(lines[index])
        row.update(envelope_digest="sha256:" + sha256(body).hexdigest(), next_actions=env["next_actions"])
        lines[index] = json.dumps(row)
        for step, raw in (originals | {name: body}).items():
            lines.append(f"{batch.MARKER} {step} {raw.hex()}")
        try:
            batch.check(run, lines)
        except ValueError:
            continue
        raise ValueError(f"accepted changed {name} {path}")


if __name__ == "__main__":
    try:
        challenge(sys.argv[1], batch.worker_section(sys.stdin))
    except (ValueError, TypeError, KeyError, AttributeError, IndexError, RecursionError) as error:
        print(f"BD-004 failed ({error}). Check the original page responses and rerun.", file=sys.stderr)
        sys.exit(8)
