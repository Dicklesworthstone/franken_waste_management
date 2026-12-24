"""Challenge the checker using a successful k5_matrix capture on stdin and its run id in argv."""
import json
import os
import sys
from copy import deepcopy
from hashlib import sha256
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check


def challenge(capture, run_id):
    if "FWASTE_E2E_CAPTURE" in os.environ:
        raise ValueError("run this read-only check outside the capture environment")
    header, body = capture.split(b"\n", 1)
    original = header.decode()
    inventory = check.expected(check.ROOT)

    def output(data):
        return "BD025-OUTPUT k5_matrix " + data.hex()

    pair = [output(body), original]
    if check.check(pair, run_id, inventory) != original:
        raise ValueError("original step changed")
    row = json.loads(original)
    report = json.loads(body)
    rejected = []

    def reject(name, lines):
        try:
            check.check(lines, run_id, inventory)
        except ValueError:
            rejected.append(name)
            return
        raise ValueError(f"accepted {name}")

    reject("no output", pair[1:])
    reject("no step", pair[:1])
    reject("duplicate step", pair + [original])
    reject("duplicate output", pair + [output(body)])
    reject("truncated step", pair + [original[:-1]])
    reject("changed bytes", [output(body + b" "), original])
    reject("wrong run", [pair[0], json.dumps(dict(row, run_id=run_id + "-old"))])
    reject("wrong command", [pair[0], json.dumps(dict(row, command="true"))])
    reject("wrong status", [pair[0], json.dumps(dict(row, exit_code=8))])
    reject("extra remedy", [pair[0], json.dumps(dict(row, next_actions=["pass"]))])

    def altered(name, data):
        step = dict(row, envelope_digest="sha256:" + sha256(data).hexdigest())
        reject(name, [output(data), json.dumps(step)])

    altered("duplicate key", b'{"M1":{},' + body[1:])
    for name, changes in [
        ("switched metric basis", {"units": "t/cy"}),
        ("stale revision", {"revision": 1}),
        ("missing executable", {"declared_runner": None}),
        ("false provider", {"outstanding_provider": "fwaste-core::units"}),
    ]:
        changed = deepcopy(report)
        next(r for r in changed["rows"] if r["id"] == "KA-WST-76").update(changes)
        altered(name, json.dumps(changed).encode())
    rows = report["rows"]
    altered("smoke subset", json.dumps(dict(report, rows=rows[:3])).encode())
    altered("missing letter", json.dumps(dict(report, rows=[r for r in rows if r["id"] != "KA-WST-64b"])).encode())
    altered("repeated case", json.dumps(dict(report, rows=rows[:-1] + [rows[0]])).encode())
    altered("false execution", json.dumps(dict(report, execution_evidence_checked=True)).encode())
    altered("numeric signature flag", json.dumps(dict(report, signed=0)).encode())
    for key in report["other_m1_requirements"]:
        changed = deepcopy(report)
        changed["other_m1_requirements"][key].pop()
        altered("missing " + key, json.dumps(changed).encode())
    return rejected


if __name__ == "__main__":
    try:
        if len(sys.argv) != 2:
            raise ValueError("supply the original run id")
        print(json.dumps(challenge(sys.stdin.buffer.read(), sys.argv[1])))
    except (OSError, ValueError, TypeError, KeyError, StopIteration) as error:
        print(f"FWASTE-REF-531: {error}. Recompute BD-025 and check its original matrix capture.", file=sys.stderr)
        sys.exit(8)
