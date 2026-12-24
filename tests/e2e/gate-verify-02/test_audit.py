"""Challenge the seven real verifier outputs, on the worker or from a saved run."""
import hashlib
import json
from pathlib import Path
import sys


def challenge(packet, run, check):
    lines = check(packet, run)
    cases = [
        ("complete", "missing gate", lambda e: e["result"]["closures"][0]["records"].pop()),
        ("complete", "boolean count", lambda e: e["result"].update(standing=True)),
        ("reversed", "different checkout",
         lambda e: e["result"]["closures"][0].update(checkout="0" * 40)),
        ("reversed", "different signed record",
         lambda e: e["result"]["closures"][0]["records"][1].update(record="sha256:" + "a" * 64)),
        ("unapproved", "empty evidence", lambda e: e["refusals"][0].update(evidence=[])),
        ("missing-plan", "unrelated diagnosis",
         lambda e: e["refusals"][0].update(evidence=["task BD-009: unrelated"])),
        ("split", "missing refusal action", lambda e: e["refusals"][0].update(next=None)),
        ("partial", "result on failure", lambda e: e.update(result={"standing": 1})),
        ("planted", "dropped self-verification finding",
         lambda e: e["refusals"][0].update(evidence=[
             s for s in e["refusals"][0]["evidence"] if "pass_self_verified" not in s
         ])),
    ]
    for name, defect, mutate in cases:
        previous, raw = packet["captures"][name].split("\n", 1)
        step, env = json.loads(previous), json.loads(raw)
        mutate(env)
        # Recompute both copies of the step. A stale hash would hide a
        # missing semantic check in the receiving process.
        raw = json.dumps(env, sort_keys=True, separators=(",", ":"), ensure_ascii=False) + "\n"
        step["envelope_digest"] = "sha256:" + hashlib.sha256(raw.encode()).hexdigest()
        changed = json.dumps(step, separators=(",", ":"))
        log = lines.copy()
        log[lines.index(previous)] = changed
        captures = packet["captures"] | {name: changed + "\n" + raw}
        bad = dict(packet, log="\n".join(log) + "\n", captures=captures)
        try:
            check(bad, run)
        except ValueError:
            continue
        raise ValueError(f"accepted {defect} in {name}")
    return len(cases)


if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import audit

    if len(sys.argv) != 2:
        sys.exit("usage: test_audit.py CAPTURE_DIR < steps.jsonl")
    folder = Path(sys.argv[1])
    log = sys.stdin.read()
    steps = audit.registration()["steps"]
    captures = {}
    for row in steps:
        name = row["step"]
        saved = folder / hashlib.sha256(name.encode()).hexdigest()
        captures[name] = saved.read_bytes().decode()
    count = challenge(dict(steps=steps, log=log, captures=captures),
                      json.loads(log.splitlines()[0])["run_id"], audit.checked)
    print(f"Verified all seven original outputs and rejected {count} rehashed alterations.")
