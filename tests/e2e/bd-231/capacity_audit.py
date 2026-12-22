"""Run both full capacity checks, compare their results and retain exactly what ADR-VER-04 hashed."""

import argparse
import json
import re
import sys
from hashlib import sha256
from hmac import compare_digest
from math import comb
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import capacity_browser
import intake_sources
from us_assets import canonical, payload, private, src

WORKSPACE = Path(__file__).resolve().parents[3]


def require(ok, message):
    if not ok:
        raise payload.Refusal(
            531, 8, message, "Check the release, role and report path. Rerun both full checks."
        )


def encoded(result):
    # Match the single JSON line that payload.run writes to the step runner, including the newline.
    return (json.dumps(result, sort_keys=True, allow_nan=False) + "\n").encode()


def coverage(row, **expected):
    for field, count in expected.items():
        # In particular False == 0 and an integral float == an integer in Python.
        require(type(row.get(field)) is int and row[field] == count, "unexpected count for " + field)


def reconcile(source, browser, expected, role, candidate):
    require(re.fullmatch("[0-9a-f]{64}", expected), "invalid release digest")
    for observation in (source, browser):
        require(
            observation["release"] == expected and observation["edition"] == role, "mixed atlas selections"
        )
        require(
            observation["decision_grade"] is False and observation["export_authorized"] is False,
            "unexpected claim in a local replay",
        )
    pins = source["study_pins"]
    require(
        pins.keys() == {"intake", "capacity"}
        and all(re.fullmatch("[0-9a-f]{64}", pin) for pin in pins.values())
        and pins == browser["study_pins"],
        "different capacity study inputs",
    )
    require(source["embedded_studies_checked"] is True and browser["full"] is True, "incomplete replay")
    coverage(browser, page_errors=0, external_requests=0)
    review = browser["capacity"]
    coverage(review, reporters=98 + 93)
    require(
        canonical(review["lists"]) == canonical({str(k): comb(52, k) for k in (1, 2, 3)}),
        "incomplete Texas review lists",
    )
    runs = browser["intake"]
    counts = source["counts"]
    trips = source["trucks"]
    desk = runs["trucks"]
    for row in (counts, runs):
        coverage(row, settings=192, mode_cases=192 * 1746 * 3)
    # The browser checks plans at 50 km. The source checks four radii.
    plans = 3 * (916 + 830 * 3)
    coverage(runs["counts"], plans=plans)
    coverage(counts, plans=4 * plans)
    coverage(desk, national_schedules=1746 * 3, timing_cases=5 * 26 * 3)
    for key, schedules in (("national", desk["national_schedules"]), ("closures", 2 * desk["timing_cases"])):
        coverage(trips[key], schedules=schedules, days=30 * schedules)
    for left, right, name in (
        (source, runs, "sweep_sha256"),
        (trips, desk, "fleet_rows_sha256"),
        (trips, desk, "timing_sha256"),
    ):
        require(
            re.fullmatch("[0-9a-f]{64}", left[name]) and left[name] == right[name],
            "browser and source check disagree on " + name,
        )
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
            raise payload.Refusal(
                530,
                8,
                "installed results differ from the tested candidate",
                "Check the candidate step digest and both selections before confirming.",
            )
    else:
        require(role == "CANDIDATE" and candidate is None, "expected a candidate check")
    return result


def check_paths(opts):
    installed = WORKSPACE / "data/atlas"
    root = opts.root.resolve()
    # A scratch checkout ending in data/atlas would display CURRENT by URL alone.
    if opts.role == "CURRENT":
        require(root == installed and opts.root.absolute() == installed, "use this checkout's data/atlas")
    else:
        require(
            not root.is_relative_to(installed) and opts.root.parts[-2:] != ("data", "atlas"),
            "use a separate candidate root outside data/atlas",
        )
    dest = opts.report
    parent = dest.parent.resolve()
    require(
        not parent.is_relative_to(root)
        and not parent.is_relative_to(installed)
        and not parent.is_relative_to((WORKSPACE / "web").resolve())
        and "releases" not in parent.parts,
        "keep the private report outside the atlas stores and website",
    )
    require(parent.is_dir(), "create the private report directory first")
    require(not dest.exists() and not dest.is_symlink(), "choose a new private report file")


def run(opts):
    if opts.role == "CURRENT":
        require(
            opts.candidate_digest and re.fullmatch("sha256:[0-9a-f]{64}", opts.candidate_digest),
            "supply the digest from the successful CANDIDATE step",
        )
    else:
        require(opts.candidate_digest is None, "only CURRENT takes a candidate digest")
    check_paths(opts)
    source = intake_sources.run(opts)
    browser = capacity_browser.run(opts)
    result = reconcile(source, browser, opts.expect, opts.role, opts.candidate_digest)
    check_paths(opts)
    private(opts.report, encoded(result))
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, required=True)
    parser.add_argument("--expect", required=True)
    parser.add_argument("--role", choices=("CURRENT", "CANDIDATE"), required=True)
    parser.add_argument("--candidate-digest", help="ADR-VER-04 envelope_digest of the candidate audit")
    parser.add_argument(
        "--report", type=Path, required=True, help="new private file outside the atlas stores"
    )
    parser.set_defaults(full=True, before_install=False)
    args = parser.parse_args()
    sys.exit(payload.run(lambda: src.debris.checked(lambda: run(args))))
