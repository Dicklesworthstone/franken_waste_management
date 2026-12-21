"""Compare the offline browser's complete point-year sets to two separately generated Python cohorts."""
import argparse
from collections import Counter
import hashlib
from hmac import compare_digest
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
sys.path.insert(1, str(Path(__file__).resolve().parent))
import atlas_release as atlas
import storm_contrasts
from storm_cohort import METRICS, case, payload, require, src

COUNTS = {"trips", "limited_hours", "blocked_hours", "first"}


def audit(page, pin, study, thermal):
    require(page.evaluate("window.StormStudy.pin") == pin == study["study"]
            and study["metrics"] == list(METRICS) and study["params"] == case.options(dict(thermal=thermal)),
            "different study, metrics or controls")
    supported = page.evaluate("thermal=>window.StormStudy.supported(thermal)", thermal)
    expected = [r[:2] for r in study["rows"]]
    require(sorted(supported) == expected and len(set(map(tuple, expected))) == len(expected) > 0,
            "different runnable population in the browser")
    worst = Counter()
    years, deficits = Counter(), Counter()
    for first in range(0, len(expected), 125):
        actual = page.evaluate("([pairs,thermal])=>window.StormStudy.replay(pairs,thermal)",
                               [expected[first:first+125], thermal])
        reference = study["rows"][first:first+125]
        for row, raw in zip(reference, actual, strict=True):
            key, year, _, _, observations = raw
            require(row[:4] == raw[:4], f"station or drainage mismatch for {key} {year}")
            for field, value in zip(METRICS, row[4], strict=True):
                got = observations[field]
                if field in COUNTS:
                    pair = (got, value)
                    exact = all(isinstance(v, int) and not isinstance(v, bool) for v in pair)
                    absent = field == "first" and got is None and value is None
                    require(absent or (exact and got == value), f"{key} {year} {field} {got} != {value}")
                    continue
                require(isinstance(got, (float, int)) and not isinstance(got, bool) and math.isfinite(got)
                        and math.isclose(got, value, abs_tol=1e-8, rel_tol=1e-11),
                        f"{key} {year} {field} {got} != {value}")
                worst[field] = max(worst[field], abs(got-value))
            years[year] += 1
            deficits[year] += observations["first"] is not None
        if first % 2000 == 0:
            print("thermal" if thermal else "liquid", first+len(reference), "compared", file=sys.stderr, flush=True)
    return dict(thermal=thermal, point_years=len(expected), values=len(expected)*len(METRICS),
                areas=len(expected)*5, years=years, shortfalls=deficits, max_abs_differences=worst)


def compare(page, pin, cohorts):
    page.locator('body[data-ready="true"]').wait_for(state="attached", timeout=45000)
    scores = []
    for thermal, (path, sha) in enumerate(cohorts):
        raw = payload.verified(path, sha, 32 << 20)
        study = src.debris.decode_json(raw, "reference cohort")
        require(compare_digest(hashlib.sha256(atlas.canonical(study)).hexdigest(), sha),
                "noncanonical oracle")
        scores.append(audit(page, pin, study, bool(thermal)))
    return scores


def run(args):
    from playwright.sync_api import Error, sync_playwright
    receipt = atlas.verify(args.root, args.expect)
    pin = receipt["views"]["storm"]["pin"]
    errors = []
    try:
        with sync_playwright() as playwright:
            with playwright.chromium.launch(channel="chrome", headless=True, args=[
                    "--disable-background-networking", "--enable-unsafe-swiftshader"]) as browser:
                page = browser.new_page(offline=True, viewport=dict(width=1320, height=940))
                page.on("pageerror", lambda e: errors.append(e))
                page.on("request", lambda r: errors.append(r) if not r.url.startswith(("file:", "blob:")) else None)
                page.goto((args.root.absolute() / "current/storm.html").as_uri(), timeout=60000)
                scores = compare(page, pin, [(args.liquid, args.liquid_pin), (args.thermal, args.thermal_pin)])
                contrasts = storm_contrasts.audit(page, args.root / "current", receipt)
                require(page.locator("#error").is_hidden() and not errors, "network request or browser error")
    except Error as exc:
        raise ValueError("offline storm comparison failed "+str(exc)[:260]) from exc
    require(receipt == atlas.verify(args.root, args.expect), "edition changed during cohort replay")
    return dict(release=args.expect, study=pin, python=[args.liquid_pin, args.thermal_pin], cohorts=scores,
                contrasts=contrasts,
                calibrated=False, export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    for item in ("liquid", "thermal"):
        parser.add_argument("--"+item, type=Path, required=True)
        parser.add_argument("--"+item+"-pin", required=True)
    options = parser.parse_args()
    sys.exit(payload.run(lambda: src.debris.checked(lambda: run(options))))
