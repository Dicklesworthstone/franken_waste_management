"""Replay a pinned decision diagnostic without importing the field or pricing adapters."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))
import bootstrap
import e124

QUARANTINE = {"kind": "cmd", "argv": ["fwaste-verify", "bundle"],
              "why": "Quarantine the run and check the original bundle."}


def mismatch(name, digest):
    print(json.dumps({"case": name, "observed_sha256": digest,
                      "refusals": [{"code": "FWASTE-REF-530"}],
                      "next_actions": [QUARANTINE]}))
    return 8


def payload(name, result, *, point=False):
    event = {"case": name, "diagnostic_only": True, "result": result}
    if point:
        event["refusals"] = [{"code": "FWASTE-REF-230", "why": "no single site value is justified"}]
        event["next_actions"] = [{"kind": "human", "argv": [],
                                  "why": "Omit --point and compare the dated source members."}]
    return json.dumps(event, sort_keys=True)


def checked_bootstrap(expected, *, wire):
    """Pin the original diagnostic bytes, with or without an envelope."""
    report = dict(case="bootstrap", diagnostic_only=True)
    try:
        law = bootstrap.challenge()
    except (TimeoutError, ArithmeticError, ValueError) as exc:
        # A budget stop has no mass or digest to compare.
        action = dict(kind="human", argv=[], why="Keep the 200 draws. Check the original rankings and "
                      "repeat the diagnostic within the five-second and 25,000-state limits.")
        code, cause = "FWASTE-REF-531", str(exc)
        if not wire:
            print(json.dumps(dict(report, unavailable=cause, refusals=[dict(code=code, why=cause)],
                                  next_actions=[action]), sort_keys=True))
            return 8
    else:
        output = payload("bootstrap", law)
        observed = hashlib.sha256((output + "\n").encode()).hexdigest()
        if not wire:
            if observed != expected:
                return mismatch("bootstrap", observed)
            print(output)
            return 0
        report["observed_sha256"] = observed
        if observed == expected:
            report["result"] = law
            code = None
        else:
            code, cause, action = "FWASTE-REF-530", "bootstrap digest mismatch", QUARANTINE

    status = 8 if code else 0
    refusal = [dict(code=code, exit=status, cause=cause, evidence=[], next=action,
                    retry="after_input_change")] if code else []
    reply = dict(fmt="FMT-ENV-1", verb="reference.bootstrap", ok=status == 0, exit=status,
                 world="sim", as_of="2026-12-02T00:00:00Z", determinism="bitwise",
                 principal=None, mandate=None, plan_digest=None, receipts=[],
                 result=dict(kind="report", **report), refusals=refusal,
                 next_actions=[action] if code else [], no_claim=dict.fromkeys(e124.FLAGS, False))
    print(json.dumps(reply, sort_keys=True, separators=(",", ":")))
    return status


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("case", choices=["bootstrap"])
    parser.add_argument("--wire", action="store_true")
    parser.add_argument("--expected-sha256", required=True)
    args = parser.parse_args()
    sys.exit(checked_bootstrap(args.expected_sha256, wire=args.wire))
