"""Authenticate the CLI and ledger bytes returned by a single remote Cargo invocation."""
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from tour import check_trace, inventory, require
from step_log import capture_steps, parse_step, step_candidate, worker_outputs


def installation(lines, run_id):
    """Recheck the private responses against the local examples and an independently computed price."""
    names = [row["step"] for row in inventory("proposal")[0]]
    actual, outputs = worker_outputs(lines, "BD203-OUTPUT", names)
    require(list(outputs) == names and len(actual) == len(names), "wrong installation capture inventory")
    captured = {}
    for name, line in zip(names, actual, strict=True):
        record = parse_step(line, name)
        require(record["step"] == name, f"expected {name} in the installation transcript")
        captured[name] = outputs[name], json.loads(line)["duration_ms"]
    _, expected, _ = inventory(run_id, captured=captured)
    require(actual == expected, "changed installation step, digest, action or run")
    return actual, outputs


def relay(stream, run_id, independent):
    cli, trace = [], []
    for line in stream:
        if line.startswith("BD203-OUTPUT "):
            cli.append(line)
        elif line.startswith("BD027-OUTPUT "):
            trace.append(line)
        elif step_candidate(line):
            # libtest may prefix the first trace line with its test name.
            raw = line[line.index("{"):].rstrip("\n")
            row = parse_step(raw, "installation or ticket")
            if row["bead"] == "BD-203":
                require(line.rstrip("\n") == raw, "prefixed installation record")
                cli.append(raw)
            else:
                require(row["bead"] == "BD-027", "foreign bead in installation test")
                trace.append(raw)
        elif "-OUTPUT " in line:
            raise ValueError("unexpected output marker in installation test")
    lines, outputs = installation(cli, run_id)
    tickets = check_trace.check(trace, run_id, independent, worker=True)
    capture_steps(lines, outputs)
    return lines + tickets


if __name__ == "__main__":
    try:
        print(*relay(sys.stdin, sys.argv[1], sys.argv[2]), sep="\n")
    except (KeyError, TypeError, AttributeError, ValueError, IndexError, OSError) as exc:
        print(f"bd-203: {exc}. Rerun the complete installation and ticket checks.", file=sys.stderr)
        sys.exit(8)
