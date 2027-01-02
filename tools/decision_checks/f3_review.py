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
    )
    if args.operation == "join":
        return binding, args.as_of
    return f3_audit.review(doc, request, binding, read(args.report)), args.as_of


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    verbs = parser.add_subparsers(dest="operation", required=True)
    freeze = verbs.add_parser("freeze", help="prepare a pre-label commitment without issuing a receipt")
    freeze.add_argument("predictions", type=Path)
    join = verbs.add_parser("join", help="verify the dated archive before opening ranks", allow_abbrev=False)
    review = verbs.add_parser("review", help="replay the complete regional decision", allow_abbrev=False)
    for command in (join, review):
        command.add_argument("predictions", type=Path)
        command.add_argument("--receipt", type=Path, help="original witnessed registration")
        command.add_argument("--receipt-pin", help="trusted sha256: digest from the earlier archive")
        command.add_argument("--registered-by", help="trusted archive cutoff in UTC, strictly before label release")
        command.add_argument("--labels", type=Path, required=True, help="separate dated state rank file")
        command.add_argument("--labels-pin", help="trusted sha256: digest of the state rank file")
        command.add_argument("--as-of", required=True, help="review cut in UTC")
    review.add_argument("--report", required=True, type=Path, help="mirror reply from --compare-pairs")
    review.add_argument("--check-review", type=Path, help="check an archived review against the original inputs")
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
        if args.operation == "review" and args.check_review:
            f3_audit.check_copy(read(args.check_review), reply)
    except Refusal as exc:
        action = dict(kind="human", argv=[], why=exc.remedy)
        return diagnostic.wire_reply(event, exc.status, f"FWASTE-REF-{exc.code}", str(exc), action, as_of=as_of)
    sys.stdout.buffer.write(encoded)
    return 0


if __name__ == "__main__":
    sys.exit(main())
