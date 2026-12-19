"""Recompute one offline diagnostic. Never promotes an F3 claim or an offer."""
import argparse
import hashlib
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import bootstrap
import measurement
import texas
import texas_review


def mismatch(name, digest):
    print(json.dumps({"case": name, "observed_sha256": digest,
                      "refusals": [{"code": "FWASTE-REF-530"}],
                      "next_actions": [{"kind": "cmd", "argv": ["fwaste-verify", "bundle"],
                                        "why": "Quarantine the run and check the original bundle."}]}))
    return 8


class ReviewMismatch(ValueError):
    pass


def review(report, *, reviews=None, stress_pct=0, method="optimal"):
    raw = texas.SOURCE.read_bytes()
    observed = hashlib.sha256(raw).hexdigest()
    if observed != texas.DIGEST:
        raise texas.SourceMismatch(observed)
    try:
        return texas_review.verify(report, raw, texas.DIGEST, reviews=reviews,
                                   stress_pct=stress_pct, method=method)
    except ValueError as exc:
        raise ReviewMismatch(str(exc)) from exc


def payload(name, result):
    return json.dumps({"case": name, "diagnostic_only": True, "result": result}, sort_keys=True)


def main():
    diagnostics = {"bootstrap": bootstrap.challenge, "measurement": measurement.challenge,
                   "texas": texas.challenge}
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", choices=[*diagnostics, "texas-review"])
    parser.add_argument("--report", type=Path, help="saved texas output, or - for standard input")
    parser.add_argument("--reviews", type=int, choices=(1, 2, 3),
                        help="show sites and pairs for this many additional equal-cost Texas reviews")
    parser.add_argument("--stress-pct", type=int, choices=texas_review.WIDTHS,
                        help="widen both Texas balances by this percentage (default 0)")
    parser.add_argument("--method", choices=texas_review.METHODS,
                        help="which Texas selection to explain (default optimal)")
    parser.add_argument("--expected-sha256", help="compare a stored diagnostic by content digest")
    args = parser.parse_args()
    name = args.case
    if (name == "texas-review") != (args.report is not None):
        parser.error("use texas-review --report FILE to verify a saved Texas comparison")
    if args.reviews is not None and name != "texas-review":
        parser.error("--reviews requires texas-review --report FILE")
    if args.reviews is None and (args.method is not None or args.stress_pct is not None):
        parser.error("--method and --stress-pct require --reviews")
    try:
        if name == "texas-review":
            limit = texas_review.REPORT_LIMIT + 1
            if args.report == Path("-"):
                report = sys.stdin.buffer.read(limit)
            else:
                with args.report.open("rb") as saved:
                    report = saved.read(limit)
            result = review(report, reviews=args.reviews, stress_pct=args.stress_pct or 0,
                            method=args.method or "optimal")
        else:
            result = diagnostics[name]()
        if name == "texas" and any("unavailable" in x for x in result["cohorts"]):
            raise TimeoutError("incomplete equal-cost search")
        output = payload(name, result)
        if name == "texas":
            review(output.encode())
    except texas.SourceMismatch as exc:
        return mismatch(name, exc.observed)
    except FileNotFoundError:
        print(json.dumps({"case": name, "unavailable": "restore the pinned input and retry"}))
        return 5
    except TimeoutError as exc:
        print(json.dumps({"case": name, "unavailable": str(exc)}))
        return 4
    except ReviewMismatch as exc:
        print(json.dumps({"case": name, "unavailable": str(exc),
                          "refusals": [{"code": "FWASTE-REF-531"}],
                          "next_actions": [{"kind": "cmd", "argv": ["fwaste", "replay", "diff"],
                                            "why": "Compare the saved output with a fresh replay."}]}))
        return 8
    except (ArithmeticError, OSError, ValueError) as exc:
        print(json.dumps({"case": name, "unavailable": str(exc)}))
        return 8
    digest = hashlib.sha256((output + "\n").encode()).hexdigest()
    if args.expected_sha256 is not None and args.expected_sha256 != digest:
        return mismatch(name, digest)
    print(output)
    return 0


if __name__ == "__main__":
    sys.exit(main())
