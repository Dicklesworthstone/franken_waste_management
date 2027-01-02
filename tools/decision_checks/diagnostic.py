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
TAIL_REMEDY = ("Keep the registered 200-draw decision. To check it separately, omit --exact-tail "
               "and use the digest for that report. Retry a timeout with the original limits.")


def read_input(path, limit):
    if path == Path("-"):
        return sys.stdin.buffer.read(limit + 1)
    with path.open("rb") as saved:
        return saved.read(limit + 1)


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
            return wire_reply(report)
        else:
            code, cause, action = "FWASTE-REF-530", "bootstrap digest mismatch", QUARANTINE
    return wire_reply(report, 8, code, cause, action)


def envelope(report, status=0, code=None, cause=None, action=None, *, as_of="2026-12-02T00:00:00Z"):
    refusal = [dict(code=code, exit=status, cause=cause, evidence=[], next=action,
                    retry="after_input_change")] if code else []
    reply = dict(fmt="FMT-ENV-1", verb="reference." + report["case"], ok=status == 0, exit=status,
                 world="sim", as_of=as_of, determinism="bitwise",
                 principal=None, mandate=None, plan_digest=None, receipts=[],
                 result=dict(kind="report", **report), refusals=refusal,
                 next_actions=[action] if code else [], no_claim=dict.fromkeys(e124.FLAGS, False))
    return reply


def wire_reply(report, status=0, code=None, cause=None, action=None, *, as_of="2026-12-02T00:00:00Z"):
    reply = envelope(report, status, code, cause, action, as_of=as_of)
    print(json.dumps(reply, sort_keys=True, separators=(",", ":")))
    return status


def checked_f3(args):
    """Verify the submitted native report before comparing the independent diagnostic digest."""
    import f3
    report = dict(case="f3", diagnostic_only=True)
    try:
        try:
            markets = read_input(args.markets, f3.wire.LIMIT)
            raw = read_input(args.report, f3.wire.LIMIT)
        except OSError as exc:
            raise f3.Refusal(253, 5, "unreadable F3 inputs",
                             "Supply readable markets and a complete mirror report.") from exc
        result = f3.check(markets, raw, exact=args.exact_tail, compare_pairs=args.compare_pairs)
        tail = result.get("exact_diagnostic", {})
        if "unavailable" in tail:
            raise f3.Refusal(531, 8, "No exact tail. " + tail["unavailable"], TAIL_REMEDY)
    except f3.Refusal as exc:
        return wire_reply(report, exc.status, f"FWASTE-REF-{exc.code}", str(exc),
                          dict(kind="human", argv=[], why=exc.remedy))
    observed = hashlib.sha256((payload("f3", result) + "\n").encode()).hexdigest()
    report["observed_sha256"] = observed
    if observed != args.expected_sha256:
        return wire_reply(report, 8, "FWASTE-REF-530", "F3 digest mismatch", QUARANTINE)
    report["result"] = result
    return wire_reply(report)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("case", choices=["bootstrap", "f3"])
    parser.add_argument("--wire", action="store_true")
    parser.add_argument("--expected-sha256", required=True)
    parser.add_argument("--markets", type=Path)
    parser.add_argument("--report", type=Path)
    parser.add_argument("--exact-tail", action="store_true")
    parser.add_argument("--compare-pairs", action="store_true", help="verify every submitted F3 draw")
    args = parser.parse_args()
    if args.case == "f3":
        if not args.wire or args.markets is None or args.report is None or args.markets == args.report == Path("-"):
            parser.error("supply --wire, --markets and --report with at most one input on stdin")
        sys.exit(checked_f3(args))
    if args.markets is not None or args.report is not None or args.exact_tail or args.compare_pairs:
        parser.error("only f3 accepts --markets, --report, --exact-tail or --compare-pairs")
    sys.exit(checked_bootstrap(args.expected_sha256, wire=args.wire))
