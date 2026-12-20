"""Bind the BD-002 regression receipt to one completed libtest invocation."""
import hashlib
import json
import os
import re
import subprocess
import sys

TEST = "bd_002_repeat_vintage_preserves_day1_baseline_and_blocks_backdating"


def completed(output):
    events = [line.strip() for line in output.decode("utf-8", "replace").splitlines()
              if re.match(r"\s*(?:running \d+ tests?\b|test )", line)]
    return (len(events) == 3 and events[:2] == ["running 1 test", f"test {TEST} ... ok"]
            and re.fullmatch(r"test result: ok\. 1 passed; 0 failed; 0 ignored; 0 measured; "
                             r"\d+ filtered out; finished in \d+(?:\.\d+)?s", events[2]) is not None)


def main():
    toolchain = os.environ.get("FWASTE_CARGO_TOOLCHAIN", "")
    if toolchain and not re.fullmatch(r"\+[A-Za-z0-9_.-]+", toolchain):
        return 2
    command = ["cargo"] + ([toolchain] if toolchain else []) + [
        "test", "--manifest-path", "ingest/Cargo.toml", "-j", "1", "--locked", "--config",
        "profile.test.debug=false", "-p", "fwaste-ingest", "--test", "bd_001_mirror", TEST,
        "--", "--exact", "--test-threads", "1", "--color", "never"]
    # The outer harness owns the process group and enforces the deadline.
    result = subprocess.run(["timeout", "-k", "10", "1800", *command], stdout=subprocess.PIPE,
                            stderr=subprocess.STDOUT, check=False)
    if result.returncode or not completed(result.stdout):
        sys.stderr.buffer.write(result.stdout[-2000:])
        print(f"\nExpected exactly one passing {TEST} (cargo exit {result.returncode})", file=sys.stderr)
        return 8
    print(json.dumps(dict(command=command, test=TEST, synthetic=True,
                          transcript_sha256=hashlib.sha256(result.stdout).hexdigest()), sort_keys=True))
    return 0


if __name__ == "__main__":
    sys.exit(main())
