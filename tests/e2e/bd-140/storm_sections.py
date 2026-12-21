"""Check the offline drainage alternative against a separate Python calculation and the on-screen controls."""
import argparse
from collections import Counter
from hmac import compare_digest
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
sys.path.insert(1, str(Path(__file__).resolve().parent))
import atlas_release as atlas
import storm_browser as ui
import storm_drainage as drain
from storm import payload, require, src
from storm_drainage import case

CASES = (
    ("echo:2202787", "2025", 0, {}, {}),
    ("hh:1003937", "2025", 1, dict(start=132, trucks=6), dict(grade=0)),
    ("echo:2202787", "2024", 1, dict(thermal=True, cover="covered", days=30, outage="pump", north=2),
     dict(length=100, thickness=30)),
    ("hh:1003937", "2024", 0, dict(thermal=True, days=30, start=365, cover="active", outage="all"),
     dict(length=5, grade=10, pores=60, thickness=120)),
    ("echo:2202787", "2025", 0, dict(tank=0, sump=0, pump=0, outlet=0, trucks=0, moisture=0, cover="active"),
     dict(pores=10, grade=0, thickness=30)),
    ("hh:1003937", "2025", 0, dict(outage="haul", east=8, north=-8, half=2, cover="capped", divert=0),
     dict(pores=10, thickness=30)),
)


def check(result, expected, totals, field=""):
    if isinstance(expected, dict):
        require(isinstance(result, dict) and result.keys() == expected.keys(), "different drainage fields "+field)
        for key in expected:
            check(result[key], expected[key], totals, key)
    elif isinstance(expected, list):
        require(isinstance(result, list) and len(result) == len(expected), "incomplete hourly trace")
        for left, right in zip(result, expected, strict=True):
            check(left, right, totals, field)
    elif isinstance(expected, float):
        require(isinstance(result, (float, int)) and not isinstance(result, bool)
                and math.isclose(result, expected, rel_tol=1e-10, abs_tol=1e-8),
                f"drainage mismatch for {field} {result} != {expected}")
        if field in ("outside", "deficit"):
            require((result > 1e-9) == (expected > 1e-9), "different excess event")
        totals["values"] += 1
        totals["max_abs_error"] = max(totals["max_abs_error"], abs(result-expected))
    else:
        require(result == expected and isinstance(result, type(expected)) and
                isinstance(expected, bool) == isinstance(result, bool), f"different {field} {result} != {expected}")
        totals["exact"] += 1


def audit(page, study, base):
    totals = Counter()
    for key, year, station, changes, structure in CASES:
        params, config = case.options(changes), drain.geometry(structure)
        gauge = study["records"][key]["rain"][year][station][0]
        _, daily, temp = case.forcing(study, key, year, gauge, params["thermal"])
        cell = case.terrain(study, base, key, params)
        for k in drain.CONDUCTIVITY:
            expected = drain.dispatch_scenarios(daily, temp, cell, study["response"]["coefficients"],
                                                params, config, k, hourly=True)
            result = page.evaluate("args=>window.StormStudy.drainage(...args)", [key, year, gauge, params, config, k, True])
            check(result, expected, totals)
            for mode in ("selected", "even", "available"):
                hours = expected[mode]["hours"]
                peak = max(h["height"] for h in hours)
                first = next((h["hour"] for h in hours if h["height"] > 0 and
                              math.floor(h["height"]*1e9+.5) == math.floor(peak*1e9+.5)), None)
                require(peak == expected[mode]["layer"]["max_height"] and
                        first == expected[mode]["layer"]["peak_hour"], "peak or tie timestamp drift")
                totals["hours"] += len(hours)
            totals["cases"] += 3
        print(year, key, totals["hours"], "hours checked", file=sys.stderr, flush=True)
    return totals


def controls(page, study, base, gpu):
    ui.ready(page)
    page.click("#demo")
    ui.ready(page)
    reference = page.inner_text("#headlines")
    page.click("#below > summary")
    page.locator("#layerTable tbody tr:nth-child(4)").wait_for()
    ui.ready(page)
    require(page.locator("#layerAlternates tbody tr").count() == 3, "missing control case")
    ui.contains(page, "#layerContext", ui.EXAMPLE)
    was = page.input_value("#day")
    page.click("#layerPeak")
    require(page.input_value("#day") == str(int(page.input_value("#layerHour"))//24),
            "hourly cutaway and main calendar disagree")
    params = case.options({})
    k = float(page.input_value("#layerK"))
    _, daily, temp = case.forcing(study, ui.EXAMPLE, "2025", None, False)
    cell = case.terrain(study, base, ui.EXAMPLE, params)
    model = drain.dispatch_scenarios(daily, temp, cell, study["response"]["coefficients"], params, {}, k)
    expected = model["selected"]["layer"]
    require(int(page.input_value("#layerHour")) == expected["peak_hour"], "wrong peak hour")
    for i, name in enumerate(("selected", "even", "available"), 1):
        ui.close_enough_display(page, f"#layerAlternates tbody tr:nth-child({i}) td:nth-child(4)",
                                [model[name]["layer"]["max_height"]*100])
        ui.close_enough_display(page, f"#layerAlternates tbody tr:nth-child({i}) td:nth-child(6)",
                                [model[name]["layer"]["outside"]])
    if gpu:
        page.click("#sliceOrbit")
        require(page.is_visible("#sliceCanvas") and page.is_hidden("#sliceMap") and
                math.isclose(float(page.get_attribute("#sliceCanvas", "data-height")), expected["max_height"],
                             abs_tol=1e-9), "3D cutaway missed the peak")
        before = page.locator("#sliceCanvas").screenshot()
        page.locator("#layerHour").press("Home")
        require(page.locator("#sliceCanvas").screenshot() != before, "cutaway did not respond")
        page.click("#sliceSection")
        require(page.is_hidden("#sliceCanvas") and page.is_visible("#sliceMap"), "inactive 3D layer still visible")
    else:
        require(page.is_disabled("#sliceOrbit") and page.is_visible("#sliceNote"), "no fallback on drainage view")
    page.locator("#layerlength").press("End")
    page.locator("#layergrade").press("Home")
    page.locator("#layerpores").press("Home")
    page.locator("#layerthickness").press("Home")
    page.select_option("#layerK", "0.00001")
    page.click("#layerFirst")
    page.click("#layerExcess")
    require(page.is_visible("#sliceMap") and page.locator("#sliceMap polygon").count() == 3,
            "missing section geometry")
    page.select_option("#layerMode", "even")
    page.click("#layerPeak")
    ui.contains(page, "#layerTable", "Even precipitation")
    page.select_option("#layerMode", "available")
    page.click("#layerPeak")
    ui.contains(page, "#layerTable", "No interruption")
    require(page.inner_text("#headlines") == reference, "alternate calculation changed the reference result")
    page.click("#layerReset")
    require(page.input_value("#layerMode") == "selected" and page.input_value("#layergrade") == "2",
            "layer reset did not restore defaults")
    page.locator("#inspect button").last.click()
    ui.contains(page, "#layerContext", ui.REPORT)
    page.click("#wet")
    require(int(page.input_value("#layerHour"))//24 == int(page.input_value("#day")), "stale hourly selection")
    ui.ready(page)
    return dict(renderer="3D" if gpu else "section", initial_day=was, peak_hour=expected["peak_hour"])


def run(args):
    from playwright.sync_api import Error, sync_playwright
    receipt = atlas.verify(args.root, args.expect)
    view = receipt["views"]["storm"]
    entry = args.root.absolute() / "current/storm.html"
    study = case.storm.load(entry.with_suffix(".json"), view["pin"], view["known_from"])
    base = case.base_for(study, ui.REPORT, entry.with_name("relief.json"))
    errors, displays = [], []
    try:
        with sync_playwright() as pw:
            for gpu in (True, False):
                flags = ["--disable-background-networking", "--enable-unsafe-swiftshader" if gpu else "--disable-webgl"]
                with pw.chromium.launch(channel="chrome", headless=True, args=flags) as browser:
                    page = browser.new_page(offline=True, has_touch=not gpu, reduced_motion="reduce",
                                             viewport=dict(width=1440 if gpu else 320, height=924))
                    page.set_default_timeout(30000)
                    page.on("pageerror", lambda e: errors.append(str(e)))
                    page.on("console", lambda m: errors.append(m.text[:120]) if m.type == "error" else None)
                    page.on("request", lambda r: errors.append(r.url[:60])
                            if not r.url.startswith(("file:", "blob:")) else None)
                    page.goto(entry.as_uri(), timeout=90000)
                    ui.ready(page)
                    require(compare_digest(view["pin"], page.evaluate("window.StormStudy.pin")), "wrong browser study")
                    displays.append(controls(page, study, base, gpu))
                    if gpu:
                        totals = audit(page, study, base)
                    ui.ready(page)
    except Error as exc:
        raise ValueError("drainage browser failed "+str(exc)[:320]) from exc
    require(not errors, "offline drainage page failure "+str(errors[:1]))
    require(receipt == atlas.verify(args.root, args.expect), "release changed during drainage replay")
    return dict(release=args.expect, controls=displays, checks=totals, page_errors=0, external_requests=0,
                **drain.EXCLUSIONS)


if __name__ == "__main__":
    arg = argparse.ArgumentParser(description=__doc__)
    arg.add_argument("--root", type=Path, default=Path("data/atlas"))
    arg.add_argument("--expect", required=True)
    sys.exit(payload.run(lambda: src.debris.checked(lambda: run(arg.parse_args()))))
