"""Exercise the transport with a real BD-238 run. Never write to the capture directory."""
from hashlib import sha256
import json
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import replay


def challenge(directory, stream, run):
    if "FWASTE_E2E_CAPTURE" in os.environ:
        raise ValueError("unset FWASTE_E2E_CAPTURE before checking an existing run")
    lines = stream.read().splitlines()
    cases = list(replay.cases())
    n = len(cases)
    if not run.strip() or n != 37 or len(lines) != 2*n or len(list(directory.iterdir())) != 2*n:
        raise ValueError("expected a run id, 74 original steps and 74 captures")

    def read(kind, line, name, profile, status):
        step = f"{kind}-{name}"
        path = directory / sha256(step.encode()).hexdigest()
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"missing original {step}")
        head, _, raw = path.read_bytes().partition(b"\n")
        env = replay.check(name, profile, status, raw)
        goal = replay.record(kind, name, run, status, raw, env, 0)
        if head.decode() != line or replay.parse_step(line, step) != {k: v for k, v in goal.items() if k != "duration_ms"}:
            raise ValueError(f"different line, run, digest or remedy at {step}")
        return raw, env

    trials = 0
    for i, (name, profile, status) in enumerate(cases):
        cli, web = lines[i], lines[i+n]
        native, _ = read("cli", cli, name, profile, status)
        wasi, response = read("wasm", web, name, profile, status)
        projected = replay.native_expectation(response)
        expected = replay.record("cli", name, run, status, replay.canonical(projected) + b"\n", projected, 0)
        marker = f"BD238-OUTPUT cli-{name} {native.hex()}"

        def verify(worker, browser):
            return replay.both(worker, [web], [expected], {"wasm-" + name: browser})

        if verify([cli, marker], wasi) != [cli, web]:
            raise AssertionError(f"failed to recover {name} from its actual bytes")
        # Keep the changed CLI output parseable and give it its own matching
        # digest. It must still differ from the checked browser response.
        changed = native + b"\n"
        redigested = replay.canonical(dict(json.loads(cli), envelope_digest="sha256:" + sha256(changed).hexdigest())).decode()
        for defect, worker, browser in [
                ("missing output", [cli], wasi),
                ("extra output", [cli, marker, marker], wasi),
                ("short output", [cli, marker[:-2]], wasi),
                ("different browser bytes", [cli, marker], wasi + b"\n"),
                ("changed line and bytes", [redigested, marker + "0a"], wasi)]:
            try:
                verify(worker, browser)
            except ValueError:
                trials += 1
            else:
                raise AssertionError(f"accepted {defect} for {name}")
    return trials


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("pass the capture directory and run id, then pipe the step log to stdin")
    print(f"BD-238 refused {challenge(Path(sys.argv[1]), sys.stdin, sys.argv[2])} altered comparisons")
