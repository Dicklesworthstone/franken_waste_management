"""Shared driver for the pinned offline dispatch studies."""
import argparse
import json
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release as atlas
import dispatch
import dispatch_fleet
from dispatch import payload, require, src


def same(reference, got, counts, path="run"):
    """Exact keys, shapes, order, discrete decisions. Compare IEEE outputs before display rounding."""
    if isinstance(reference, dict):
        require(isinstance(got, dict) and reference.keys() == got.keys(), "mismatched fields "+path)
        for k, v in reference.items():
            same(v, got[k], counts, path+"."+k)
    elif isinstance(reference, list):
        require(isinstance(got, list) and len(reference) == len(got), "mismatched length "+path)
        for i, v in enumerate(reference):
            same(v, got[i], counts, f"{path}[{i}]")
    elif isinstance(reference, float):
        require(type(got) in (int, float) and math.isfinite(got)
                and math.isclose(reference, got, abs_tol=1e-8, rel_tol=1e-11),
                f"{path} {reference} differs from {got}")
        counts["floating"] += 1
        counts["max_absolute_difference"] = max(counts["max_absolute_difference"], abs(reference-got))
    else:
        require(type(reference) is type(got) and reference == got, f"{path} differs from Python")
        counts["exact"] += 1


def ready(page, url, view):
    page.goto(url, timeout=90000)
    page.locator('body[data-ready="true"]').wait_for(state="attached", timeout=55000)
    page.wait_for_function("document.documentElement.dataset.selectionState==='matched'", timeout=55000)
    proof = json.loads(page.text_content("#proof"))
    require(proof["dispatch"] == view["pin"] and proof["model"] == view["model"]
            and proof["storm"] == view["storm_pin"] and proof["terrain"] == view["relief_pin"]
            and proof["known_from"] == view["known_from"], "different browser inputs")


def run(options, exercise):
    from playwright.sync_api import Error, sync_playwright
    receipt = atlas.verify(options.root, options.expect)
    view = receipt["views"]["dispatch"]
    folder = options.root.absolute() / "current"
    data = dispatch.load(folder/"dispatch.json", view["pin"], view["known_from"])
    require(dispatch_fleet.model_pin() == view["model"], "wrong browser model")
    errors = []
    try:
        with sync_playwright() as playwright:
            with playwright.chromium.launch(channel="chrome", headless=True, args=[
                    "--disable-background-networking", "--enable-unsafe-swiftshader"]) as browser:
                context = browser.new_context(offline=True, viewport=dict(width=1440, height=960))
                context.on("request", lambda r: errors.append(r) if not r.url.startswith("file:") else None)
                page = context.new_page()
                page.on("pageerror", lambda e: errors.append(e))
                url = (folder/"dispatch.html").as_uri()
                ready(page, url, view)
                detail = exercise(page, view, data, options)
                require(page.locator("#error").is_hidden() and not errors
                        and page.evaluate("document.documentElement.dataset.selectionState==='matched'"),
                        "network request, stale selection or browser error")
    except Error as exc:
        raise ValueError("offline dispatch check failed "+str(exc)[:300]) from exc
    require(receipt == atlas.verify(options.root, options.expect), "edition changed during dispatch check")
    return dict(release=options.expect, study=view["pin"], model=view["model"], checks=detail,
                calibrated=False, decision_grade=False, export_authorized=False)


def main(description, exercise, extra=None):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    if extra:
        extra(parser)
    options = parser.parse_args()
    sys.exit(payload.run(lambda: src.debris.checked(lambda: run(options, exercise))))
