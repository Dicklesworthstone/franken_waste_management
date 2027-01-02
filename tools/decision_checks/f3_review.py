"""Freeze regional capacity predictions before admitting the separate state release."""
import argparse
from pathlib import Path
import sys

if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))

import diagnostic
import f3_audit
import f3_commitment as registration
from f3 import Refusal, wire


def read(path):
    try:
        return diagnostic.read_input(path, wire.LIMIT)
    except OSError as exc:
        raise Refusal(253, 5, "Missing or unreadable regional input.",
                      "Restore the requested file from the authorized review bundle.") from exc


def run(args):
    predictions = read(args.predictions)
    if args.operation == "freeze":
        _, request = registration.freeze(predictions)
        return request, request["cut"]
    receipt = read(args.receipt) if args.receipt else None
    doc, request, binding = registration.join(
        predictions, receipt, lambda: read(args.labels), receipt_pin=args.receipt_pin,
        registered_by=args.registered_by, labels_pin=args.labels_pin, as_of=args.as_of,
        scope=args.scope if args.operation == "compare" else None,
    )
    if args.operation == "join":
        return binding, args.as_of
    markets = read(args.policy_markets) if args.policy_markets else None
    checked = f3_audit.review(doc, request, binding, read(args.report), policy_markets=markets)
    if args.check_review:
        saved = read(args.check_review)
        if args.operation in ("query", "compare"):
            registration.require_pin(saved, args.review_pin, "Archived review")
        expected = diagnostic.envelope(dict(case="f3-review", diagnostic_only=True,
                                            claim_withheld=True, result=checked), as_of=args.as_of)
        f3_audit.check_copy(saved, expected)
    if args.operation == "query":
        checked = f3_audit.query(checked, args.market, args.output, args.review_pin)
    if args.operation == "compare":
        reordered = read(args.reordered_markets)
        other = f3_audit.review(doc, request, binding, read(args.reordered_report), policy_markets=reordered)
        checked = f3_audit.compare(checked, other, markets, reordered, args.review_pin)
    return checked, args.as_of


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    verbs = parser.add_subparsers(dest="operation", required=True)
    freeze = verbs.add_parser("freeze", help="prepare a pre-label commitment without issuing a receipt")
    freeze.add_argument("predictions", type=Path)
    join = verbs.add_parser("join", help="verify the dated archive before opening ranks", allow_abbrev=False)
    review = verbs.add_parser("review", help="replay the complete regional decision", allow_abbrev=False)
    query = verbs.add_parser("query", help="verify output support for an exact market ID", allow_abbrev=False)
    compare = verbs.add_parser("compare", help="challenge a saved review with reordered rows", allow_abbrev=False)
    for command in (join, review, query, compare):
        command.add_argument("predictions", type=Path)
        command.add_argument("--receipt", type=Path, help="original witnessed registration")
        command.add_argument("--receipt-pin", help="trusted sha256: digest from the earlier archive")
        command.add_argument("--registered-by", help="trusted archive cutoff in UTC, strictly before label release")
        command.add_argument("--labels", type=Path, required=True, help="separate dated state rank file")
        command.add_argument("--labels-pin", help="trusted sha256: digest of the state rank file")
        command.add_argument("--as-of", required=True, help="review cut in UTC")
    for command in (review, query, compare):
        command.add_argument("--report", required=True, type=Path, help="original mirror comparison")
        command.add_argument("--policy-markets", required=command is not review, type=Path,
                             help="actual --markets file for --compare-policies, omit for --compare-pairs")
        command.add_argument("--check-review", required=command is not review, type=Path,
                             help="verify the entire archived review with the original inputs")
    for command in (query, compare):
        command.add_argument("--review-pin", required=True, help="independently retained sha256: digest of the review")
    compare.add_argument("--scope", required=True, choices=registration.SCOPES, help="expected evidence class")
    compare.add_argument("--reordered-markets", required=True, type=Path, help="permutation of the submitted rows")
    compare.add_argument("--reordered-report", required=True, type=Path, help="mirror comparison on that permutation")
    query.add_argument("--market", required=True, help="exact, case-sensitive market ID")
    query.add_argument("--output", required=True, choices=f3_audit.OUTPUTS)
    args = parser.parse_args()
    if sum(value == Path("-") for value in vars(args).values()) > 1:
        parser.error("at most one file may be supplied on stdin")
    event = dict(case="f3-" + args.operation, diagnostic_only=True, claim_withheld=True)
    as_of = wire.MIRROR_DATE + "T00:00:00Z"
    try:
        if args.operation != "freeze":
            as_of = registration.instant(args.as_of)
        result, as_of = run(args)
        reply = diagnostic.envelope(dict(event, result=result), as_of=as_of)
        encoded = registration.canonical(reply) + b"\n"
        registration.check(len(encoded) <= wire.LIMIT, "Review exceeds the 2 MiB replay limit.", registration.REPLAY)
    except Refusal as exc:
        action = dict(kind="human", argv=[], why=exc.remedy)
        return diagnostic.wire_reply(event, exc.status, f"FWASTE-REF-{exc.code}", str(exc), action, as_of=as_of)
    sys.stdout.buffer.write(encoded)
    return 0


if __name__ == "__main__":
    sys.exit(main())
