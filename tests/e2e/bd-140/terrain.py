"""Drive the complete installed MassGIS terrain edition offline through Chrome."""
import argparse
from pathlib import Path
import re
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release
from atlas_release import payload, require


def exercise(page, receipt, exhaustive):
    page.set_default_timeout(10000)
    page.goto(Path(receipt["entry"]).absolute().as_uri(), timeout=30000)
    page.click("a[href='massachusetts.html']")
    page.fill("#q", "ma:172356")
    page.click("[data-id='ma:172356']")
    page.click("a[href='terrain.html#648']")
    page.wait_for_selector("#model[data-vertices]")
    page.get_by_text("Source identifiers & software", exact=True).click()
    require(page.locator("#sites option").count() == 672 and
            page.inner_text("#edition").upper().startswith(receipt["edition"]+" ·")
            and receipt["views"]["terrain"]["pin"] in page.inner_text("#provenance"),
            "wrong edition or missing boundaries")
    require(page.inner_text("#title") == "BOURNE LANDFILL" and page.inner_text("#height") == "14.1–57.7 m"
            and page.inner_text("#master") == "33 ac" and page.inner_text("#area") == "73.4 ac"
            and page.inner_text("#rain") == "14,853.4 m³" and "23.5%" in page.inner_text("#sensitivity")
            and "27.9%" in page.inner_text("#sensitivity"), "wrong site, volume or terrain routing")
    page.click("#plan")
    page.click("#model")
    require("NAVD88" in page.inner_text("#probe"), "missing terrain readout")
    page.click("#paths")
    require(int(page.get_attribute("#model", "data-paths")) > 0, "missing downhill paths")
    page.select_option("#depth", "100")
    page.select_option("#share", "85")
    require(page.inner_text("#rain") == "29,706.7 m³", "storm change lost the polygon")
    page.fill("#time", "0")
    require(page.inner_text("#rain") == "0.0 m³", "water present before rain")
    page.click("#play")
    page.locator("#clock").filter(has_text=re.compile(r"^(?!0\.0 )\d+\.\d h")).wait_for()
    page.click("#peak")
    require(page.input_value("#time") == "12", "storm clock did not reset")
    page.click("#state")
    page.wait_for_selector("#side a[href='terrain.html#648']")
    page.click(".identity a")
    page.click("a[href='terrain.html']")
    page.wait_for_selector("#model[data-vertices]")
    page.set_viewport_size(dict(width=390, height=844))
    page.fill("#find", "ma:172619")
    page.press("#find", "Enter")
    page.locator("#identity").filter(has_text="GIS 551").wait_for()
    require("Invalid ring" in page.inner_text("#warning") and page.inner_text("#rain") == "50.00 mm",
            "scaled invalid topology")
    page.fill("#find", "")

    def choose(row):
        page.select_option("#sites", str(row))
        page.locator("#identity").filter(has_text=re.compile(f"GIS {row}$")).wait_for()
        require(page.is_hidden("#error") and page.is_visible("#model")
                and int(page.get_attribute("#model", "data-vertices")) > 38000,
                "failed renderer on GIS row "+str(row))

    choose(637)
    require("default" in page.inner_text("#warning") and "m³" not in page.inner_text("#budget"),
            "scaled a possible default polygon")
    choose(184)
    require("withheld" in page.inner_text("#allocation") and "m³" in page.inner_text("#budget"),
            "small-polygon guard affected the wrong result")
    choose(146)
    require("Resolution warning" in page.inner_text("#sensitivity"), "lost resolution warning")
    choose(310)
    require("n42w070, n42w071" in page.inner_text("#source"), "missed a tile")
    choose(199)
    page.select_option("#scale", "4")
    page.click("#profile")
    require(page.evaluate("document.documentElement.scrollWidth <= innerWidth"), "mobile overflow")
    checked = 7
    if exhaustive:
        folder = Path(receipt["entry"]).parent
        study = atlas_release.assets.src.debris.decode_json((folder/"terrain.json").read_bytes(), "study")
        checked = 0
        page.select_option("#scale", "1")
        for site in study["sites"]:
            choose(site["row"])
            require(float(page.get_attribute("#model", "data-top")) == site["high_m"]
                    and page.is_visible("#warning") == bool(site["flags"])
                    and ("m³" in page.inner_text("#rain")) == (not site["flags"])
                    and ("withheld" in page.inner_text("#allocation")) == (site["drainage"] is None),
                    "incorrect peak, scaling or routing on GIS row "+str(site["row"]))
            checked += 1
    return checked


def run(opts):
    try:
        from playwright.sync_api import Error, sync_playwright
    except ImportError as exc:
        raise payload.Refusal(253, 5, "missing browser driver", "Install Playwright for Python.") from exc
    receipt = atlas_release.verify(opts.root, opts.expect)
    require("terrain" in receipt["views"], "missing terrain view")
    errors, external = [], []
    try:
        with sync_playwright() as p:
            with p.chromium.launch(channel="chrome", headless=True,
                                   args=["--disable-background-networking", "--enable-unsafe-swiftshader"]) as browser:
                page = browser.new_page(viewport=dict(width=1420, height=908), offline=True)
                page.on("pageerror", lambda error: errors.append(error))
                page.on("request", lambda r: external.append(r) if not r.url.startswith(("file:", "blob:")) else None)
                count = exercise(page, receipt, opts.all)
    except Error as exc:
        raise ValueError("Chrome failed a terrain action: "+str(exc)[:200]) from exc
    require(not errors and not external, "page errors or remote requests")
    require(atlas_release.verify(opts.root, opts.expect) == receipt, "release changed during replay")
    return dict(release=receipt["release"], external_requests=len(external), page_errors=len(errors),
                polygons=count, viewport_widths=[1420, 390], export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    parser.add_argument("--all", action="store_true", help="render and check every disposal area")
    opts = parser.parse_args()
    sys.exit(payload.run(lambda: run(opts)))
