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
    _, request = registration.freeze(read(args.predictions))
    return request, request["cut"]


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    verbs = parser.add_subparsers(dest="operation", required=True)
    freeze = verbs.add_parser("freeze", help="prepare a pre-label commitment without issuing a receipt")
    freeze.add_argument("predictions", type=Path)
    args = parser.parse_args()
    event = dict(case="f3-" + args.operation, diagnostic_only=True, claim_withheld=True)
    try:
        result, as_of = run(args)
    except Refusal as exc:
        action = dict(kind="human", argv=[], why=exc.remedy)
        return diagnostic.wire_reply(event, exc.status, f"FWASTE-REF-{exc.code}", str(exc), action)
    return diagnostic.wire_reply(dict(event, result=result), as_of=as_of)


if __name__ == "__main__":
    sys.exit(main())
