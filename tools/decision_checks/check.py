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


def mismatch(name, digest):
    print(json.dumps({"case": name, "observed_sha256": digest,
                      "refusals": [{"code": "FWASTE-REF-530"}],
                      "next_actions": [{"kind": "cmd", "argv": ["fwaste-verify", "bundle"],
                                        "why": "Quarantine the run and check the original bundle."}]}))
    return 8


def main():
    diagnostics = {"bootstrap": bootstrap.challenge, "measurement": measurement.challenge,
                   "texas": texas.challenge}
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", choices=diagnostics)
    parser.add_argument("--expected-sha256", help="compare a stored diagnostic by content digest")
    args = parser.parse_args()
    name = args.case
    try:
        result = diagnostics[name]()
    except texas.SourceMismatch as exc:
        return mismatch(name, exc.observed)
    except FileNotFoundError:
        print(json.dumps({"case": name, "unavailable": "restore the pinned input and retry"}))
        return 5
    except TimeoutError as exc:
        print(json.dumps({"case": name, "unavailable": str(exc)}))
        return 4
    except (ArithmeticError, OSError, ValueError) as exc:
        print(json.dumps({"case": name, "unavailable": str(exc)}))
        return 8
    payload = json.dumps({"case": name, "diagnostic_only": True, "result": result}, sort_keys=True)
    if name == "texas" and any("unavailable" in x for x in result["cohorts"]):
        print(json.dumps({"case": name, "unavailable": "incomplete equal-cost search"}))
        return 4
    digest = hashlib.sha256((payload + "\n").encode()).hexdigest()
    if args.expected_sha256 is not None and args.expected_sha256 != digest:
        return mismatch(name, digest)
    print(payload)
    return 0


if __name__ == "__main__":
    sys.exit(main())
