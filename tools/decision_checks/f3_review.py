"""Freeze regional capacity predictions before admitting the separate state release."""
import argparse
from pathlib import Path
import sys

if __name__ == "__main__":
    sys.path.insert(0, str(Path(__file__).resolve().parent))

import diagnostic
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
    _, _, binding = registration.join(
        predictions, receipt, lambda: read(args.labels), receipt_pin=args.receipt_pin,
        registered_by=args.registered_by, labels_pin=args.labels_pin, as_of=args.as_of,
    )
    return binding, args.as_of


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    verbs = parser.add_subparsers(dest="operation", required=True)
    freeze = verbs.add_parser("freeze", help="prepare a pre-label commitment without issuing a receipt")
    freeze.add_argument("predictions", type=Path)
    join = verbs.add_parser("join", help="verify the dated archive before opening ranks", allow_abbrev=False)
    join.add_argument("predictions", type=Path)
    join.add_argument("--receipt", type=Path, help="original witnessed registration")
    join.add_argument("--receipt-pin", help="trusted sha256: digest from the earlier archive")
    join.add_argument("--registered-by", help="trusted archive cutoff in UTC, strictly before label release")
    join.add_argument("--labels", type=Path, required=True, help="separate dated state rank file")
    join.add_argument("--labels-pin", help="trusted sha256: digest of the state rank file")
    join.add_argument("--as-of", required=True, help="review cut in UTC")
    args = parser.parse_args()
    if sum(value == Path("-") for value in vars(args).values()) > 1:
        parser.error("at most one file may be supplied on stdin")
    event = dict(case="f3-" + args.operation, diagnostic_only=True, claim_withheld=True)
    try:
        result, as_of = run(args)
    except Refusal as exc:
        action = dict(kind="human", argv=[], why=exc.remedy)
        return diagnostic.wire_reply(event, exc.status, f"FWASTE-REF-{exc.code}", str(exc), action)
    return diagnostic.wire_reply(dict(event, result=result), as_of=as_of)


if __name__ == "__main__":
    sys.exit(main())
