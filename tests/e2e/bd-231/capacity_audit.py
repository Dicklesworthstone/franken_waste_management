"""Run both full capacity checks, compare their results and retain exactly what ADR-VER-04 hashed."""

import argparse
import json
import re
import sys
from hashlib import sha256
from hmac import compare_digest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import capacity_browser
import intake_sources
from us_assets import canonical, payload, private, require, src


def encoded(result):
    # Match the single JSON line that payload.run writes to the step runner, including the newline.
    return (json.dumps(result, sort_keys=True, allow_nan=False) + "\n").encode()


def reconcile(source, browser, expected, role, candidate):
    for observation in (source, browser):
        require(observation["release"] == expected and observation["edition"] == role, "mixed atlas selections")
        require(observation["decision_grade"] is False and observation["export_authorized"] is False,
                "unexpected claim in a local replay")
    require(source["embedded_studies_checked"] is True and browser["full"] is True, "incomplete replay")
    require(browser["page_errors"] == browser["external_requests"] == 0, "offline browser failed")
    runs = browser["intake"]
    counts = source["counts"]
    trips = source["trucks"]
    desk = runs["trucks"]
    for field, value in (("settings", 192), ("mode_cases", 192 * 1746 * 3)):
        require(counts[field] == runs[field] == value, "incomplete national " + field)
    require(trips["national"]["schedules"] == desk["national_schedules"] == 1746 * 3, "missing fleet cases")
    require(trips["closures"]["schedules"] == 2 * desk["timing_cases"] == 780, "missing gate cases")
    for left, right, name in (
        (source, runs, "sweep_sha256"),
        (trips, desk, "fleet_rows_sha256"),
        (trips, desk, "timing_sha256"),
    ):
        require(re.fullmatch("[0-9a-f]{64}", left[name]) and left[name] == right[name],
                "browser and source check disagree on " + name)
    # Keep one address label. No volatile paths, durations or run IDs enter the comparison.
    result = {
        "edition": role,
        "release": expected,
        "source": {k: v for k, v in source.items() if k not in ("edition", "release")},
        "browser": {k: v for k, v in browser.items() if k not in ("edition", "release")},
        "export_authorized": False,
        "decision_grade": False,
    }
    if role == "CURRENT":
        normalized = encoded(dict(result, edition="CANDIDATE"))
        if not candidate or not compare_digest(candidate, "sha256:" + sha256(normalized).hexdigest()):
            raise payload.Refusal(530, 8, "installed results differ from the tested candidate",
                                  "Check the candidate step digest and both selections before confirming.")
    else:
        require(role == "CANDIDATE" and candidate is None, "expected a candidate check")
    return result


def run(opts):
    if opts.role == "CURRENT":
        require(opts.candidate_digest and re.fullmatch("sha256:[0-9a-f]{64}", opts.candidate_digest),
                "supply the digest from the successful CANDIDATE step")
    else:
        require(opts.candidate_digest is None, "only CURRENT takes a candidate digest")
    dest = opts.report
    parent = dest.parent.resolve(strict=True)
    installed = Path(__file__).resolve().parents[3] / "data/atlas"
    require(not parent.is_relative_to(opts.root.resolve()) and not parent.is_relative_to(installed.resolve())
            and "releases" not in parent.parts, "keep the report outside the atlas stores")
    require(not dest.exists() and not dest.is_symlink(), "choose a new private report file")
    source = intake_sources.run(opts)
    browser = capacity_browser.run(opts)
    result = reconcile(source, browser, opts.expect, opts.role, opts.candidate_digest)
    private(dest, encoded(result))
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--expect", required=True)
    parser.add_argument("--role", choices=("CURRENT", "CANDIDATE"), required=True)
    parser.add_argument("--candidate-digest", help="ADR-VER-04 envelope_digest of the candidate audit")
    parser.add_argument("--report", type=Path, required=True, help="new private file outside the atlas stores")
    parser.set_defaults(full=True, before_install=False)
    args = parser.parse_args()
    sys.exit(payload.run(lambda: src.debris.checked(lambda: run(args))))
