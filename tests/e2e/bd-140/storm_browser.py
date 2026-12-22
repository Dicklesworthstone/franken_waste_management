"""Exercise real local sites, history tables, water ledgers and refusal paths in offline Chrome."""
import argparse
import hashlib
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release as release
import storm_case
from atlas_release import assets, payload, require, storm

EXAMPLE, REPORT = "echo:2202787", "hh:1003937"


def ready(page):
    page.locator('body[data-ready="true"], #error:not([hidden])').first.wait_for(state="attached", timeout=55000)
    require(page.is_hidden("#error"), "browser refused the study "+page.inner_text("#error"))
    require(page.evaluate("document.documentElement.scrollWidth <= innerWidth"), "page exceeds viewport")
    require(page.evaluate("""() => {
        const ids=Array.from(document.querySelectorAll('[id]'),e=>e.id);
        return new Set(ids).size===ids.length;
    }"""), "duplicate IDs can redirect a control or result")


def contains(page, selector, expected):
    text = page.locator(selector).inner_text()
    require(expected in text, selector+" missing "+expected+" in "+text[:160])


def check_history(page, records):
    ready(page)
    contains(page, "#identity", "ECHO:2202787")
    contains(page, "#profileFacts", "110001062493")
    contains(page, "#crosswalk", "319 m apart")
    contains(page, "#crosswalk", "225 m apart")
    require(page.locator("#positions title").count() == 9, "wrong position count")
    expected = records["water"]["PAR502205"]
    for table, key, total in (("versions", "versions", 3), ("featureTable", "features", 6),
                              ("inspections", "inspections", 19), ("interests", "interests", 1)):
        rows = page.locator("#"+table+" tbody tr")
        require(rows.count() == len(expected[key]) == total and
                sorted(map(int, rows.locator("td:last-child").all_text_contents())) ==
                sorted(v["row"] for v in expected[key]), "wrong source row set in "+key)
    require(page.locator("#timeline circle").count() == 19, "lost inspections")
    page.click("#mapButton")
    require(page.locator("#chart path").count() == 3222 and page.locator("#outline option").count() == 173,
            "county shapes or additions changed")
    contains(page, "#outlineCounts", "1,063")
    page.select_option("#mapRegion", "PA")
    page.select_option("#mapGroup", "old")
    page.select_option("#outline", "42095")
    page.click("#readCounty")
    contains(page, "#queryStatus", "Northampton County")
    page.click("#mapButton")
    page.click("#newOnly")
    contains(page, "#count", "of 233")
    page.click("#next")
    contains(page, "#count", "25–48")
    page.click("#prev")
    page.click("#reset")
    page.select_option("#evidence", "point")
    contains(page, "#count", "of 1")
    contains(page, "#positionNote", "Inspect coordinates")
    page.select_option("#evidence", "unmatched")
    page.select_option("#code", "562212")
    contains(page, "#crosswalk", "No direct lead")
    page.click("#reset")
    page.fill("#find", "PAPIU00AH")
    contains(page, "#review", "ICIS registry conflict")
    page.fill("#find", "echo:1171119")
    permits = records["records"]["echo:1171119"]["ids"]["NPDES"]
    key = next(k for k in permits if records["water"][k]["interests"][0]["location"] == "zero pair")
    page.select_option("#permit", key)
    contains(page, "#interests", "zero pair")
    page.fill("#find", "unavailable-row-without-matches")
    require(page.is_visible("#empty") and page.is_hidden("#details"), "stale result after empty filter")
    page.fill("#find", "PAR502205")
    contains(page, "#identity", "BETHLEHEM")
    page.locator('#crosswalk a[href^="national.html#hh"]').first.click()
    page.locator("#facilities").wait_for(timeout=25000)
    require(page.get_attribute("#storm", "href") == "storm.html#hh%3A1003937", "wrong national storm link")
    page.click("#facilities")
    ready(page)
    contains(page, "#count", "of 3")
    page.click('button[data-key="echo:384204"]')
    contains(page, "#crosswalk", "0 m apart")
    contains(page, "#crosswalk", "Registry conflict")
    contains(page, "#profileFacts", "110041216216")
    require(page.input_value("#permit") == "PAG032314", "wrong alternate permit key")
    page.click('button[data-key="echo:2202787"]')
    page.locator('#crosswalk a[href^="storm.html#"]').first.click()
    ready(page)


def close_enough_display(page, selector, numbers):
    cells = page.locator(selector).all_text_contents()
    require(len(cells) == len(numbers), "wrong result count for "+selector)
    for text, expected in zip(cells, numbers, strict=True):
        shown = float(text.split()[0].replace(",", ""))
        require(abs(shown-expected) <= 0.0500001, f"{selector} {shown} != {expected}")


def change(page, item, value):
    control = page.locator("#"+item)
    control.focus()
    control.press("Home")
    for _ in range(value-int(control.get_attribute("min"))):
        control.press("ArrowRight")
    ready(page)


def compare(page, water, base, key=EXAMPLE, year="2025", second=False, pair=False, **values):
    ready(page)
    params = storm_case.options(values)
    directions = page.locator("#relocation tbody td:first-child").all_text_contents()
    require(directions == ["Selected", "West", "East", "North", "South"], "wrong relocation directions")
    for i, point in enumerate((key, REPORT) if pair else (key,)):
        station = water["records"][point]["rain"][year][int(second)][0]
        expected = storm_case.run(water, base, point, year, params, station, detail=True)
        r = expected["operation"]
        cell = expected["cell"]
        close_enough_display(page, f"#cases tbody tr:nth-child(1) td:nth-child({2+i})", [cell["upslope_m2"]])
        close_enough_display(page, f"#cases tbody tr:nth-child(4) td:nth-child({2+i})", [r["deficit"]])
        close_enough_display(page, f"#cases tbody tr:nth-child(6) td:nth-child({2+i})", [expected["uninterrupted"]["deficit"]])
        close_enough_display(page, f"#cases tbody tr:nth-child(7) td:nth-child({2+i})", [expected["even"]["deficit"]])
        close_enough_display(page, f"#costs tbody td:nth-child({2+i*3}) b", expected["deficits_by_daily_slots"])
        close_enough_display(page, f"#relocation tbody td:nth-child({2+i})", cell["offsets_m2"])
        if params["north"] == params["east"] == 0:
            # Check named translations against moves of the actual center, not just the order of five numbers.
            for direction, east, north in (("West", -4, 0), ("East", 4, 0), ("North", 0, 4), ("South", 0, -4)):
                moved = storm_case.terrain(water, base, point, dict(params, east=east, north=north))
                require(cell["offsets_m2"][directions.index(direction)] == moved["upslope_m2"],
                        "catchment does not match move to the "+direction)
        if i:
            page.locator("#inspect button").nth(i).click()
        panel = page.locator("details:has(#recipe)")
        if not panel.evaluate("node=>node.open"):
            panel.locator("summary").click()
        recipe = assets.src.debris.decode_json(page.inner_text("#recipe").encode(), "scenario recipe")
        require(recipe["station"] == station and recipe["year"] == year and recipe["id"] == point
                and recipe["settings"] == params, "scenario recipe drift")
        panel.locator("summary").click()
        contains(page, "#ledger caption", point)
        for column, labels in ((2, ("input", "excluded", "surface", "treated", "hauled", "deficit", "held")),
                               (3, ("input_kg", None, None, "treated_kg", "hauled_kg", "uncontained_kg", "residual_kg"))):
            shown = page.locator(f"#ledger tbody td:nth-child({column})").all_text_contents()
            for value, label in zip(shown, labels, strict=True):
                require(abs(float(value.replace(",", "")) - (r[label] if label else 0)) < .000501,
                        "incorrect annual stock or mass "+str(label))
    if pair:
        page.locator("#inspect button").first.click()


def paired(page, water, base):
    page.click("#pairOpen")
    contains(page, "#pairStats", "3,455 / 4,378")
    contains(page, "#pairStats", "522 / 2,392")
    page.select_option("#pairScope", "reversal")
    contains(page, "#pairCount", "1–12 of 15")
    page.click("#pairNext")
    contains(page, "#pairCount", "13–15")
    page.click("#pairPrev")
    page.select_option("#pairYear", "2024")
    contains(page, "#pairCount", "1–12 of 33")
    page.select_option("#linkFilter", "direct")
    contains(page, "#pairCount", "1–12 of 21")
    page.click("#pairReset")
    for why, count in (("terrain", 3), ("rain", 722), ("disjoint", 55)):
        page.select_option("#pairScope", why)
        contains(page, "#pairCount", "of "+str(count))
        contains(page, "#pairDetail", "FWASTE-REF-253")
        require(page.locator("#pairDetail button, #pairDetail table").count() == 0, "fabricated comparison")
    page.select_option("#pairYear", "2025")
    page.select_option("#pairScope", "both")
    contains(page, "#pairCount", "of 131")
    page.fill("#pairFind", "unavailable-row-without-matches")
    require(page.is_hidden("#pairDetail"), "stale comparison after empty search")
    page.fill("#pairFind", EXAMPLE+" "+REPORT)
    page.select_option("#pairState", "PA")
    contains(page, "#pairCount", "1–1 of 1")
    contains(page, "#pairDetail", "May 13 through May 16")
    contains(page, "#pairDetail", "Within storage")
    contains(page, "#pairDetail", "-324.4")
    page.click('#pairDetail button[data-station="US1NJWR0001"]')
    compare(page, water, base, second=True, pair=True, start=132)
    contains(page, "#headlines", "357.3 m³")
    anchor = page.url
    page.reload()
    compare(page, water, base, second=True, pair=True, start=132)
    page.click("#linkEvidence a")
    ready(page)
    contains(page, "#label0", REPORT)
    require(page.input_value("#gauge") == "US1NJWR0001", "coordinate swap changed a common series")
    page.click("#linkEvidence a")
    ready(page)
    require(page.url == anchor, "unable to restore fixed-date pair after two swaps")
    page.fill("#trucksValue", "9")
    page.locator("#trucksValue").press("Tab")
    require(page.locator("#trucksValue:invalid").count() == 1 and page.input_value("#trucks") == "2",
            "invalid slot count was silently accepted")
    page.fill("#trucksValue", "4")
    page.locator("#trucksValue").press("Enter")
    ready(page)
    require(page.url != anchor and page.input_value("#trucks") == "4", "stale comparison link after edit")
    page.goto(anchor[:-1]+("0" if anchor[-1] != "0" else "1"))
    page.locator("#status").wait_for(state="visible")
    contains(page, "#status", "Unknown or older comparison")
    require(page.is_hidden("#simulation"), "unexpected restoration from a different comparison pin")
    page.click("#demo")
    compare(page, water, base, pair=True)


def exercise(page, water, base):
    compare(page, water, base, pair=True)
    contains(page, "#linkEvidence", "319 m apart")
    contains(page, "#headlines", "585,000 m²")
    contains(page, "#headlines", "716.1 m³")
    contains(page, "#conclusion", "3 daily slots")
    contains(page, "#conclusion", "Every tested schedule leaves a shortfall")
    contains(page, "#features0", "6 of 6")
    contains(page, "#features1", "no ECHO features assigned")
    vertices = [int(page.get_attribute("#map"+str(i), "data-vertices")) for i in (0, 1)]
    require(all(n >= 64*64*6 and n % 3 == 0 for n in vertices), "incomplete isosurface")
    def picture(i):
        return hashlib.sha256(page.locator("#map"+str(i)).screenshot()).digest()
    before = [picture(0), picture(1)]
    require(before[0] != before[1], "coordinate meshes are indistinguishable")
    box = page.locator("#map0").bounding_box()
    x, y = box["x"]+box["width"]*.5, box["y"]+box["height"]*.5
    page.mouse.move(x, y)
    page.mouse.down()
    page.mouse.move(x+76, y-36, steps=4)
    page.mouse.up()
    require(all(picture(i) != before[i] for i in (0, 1)), "the paired cameras did not orbit")
    page.click("#oblique")
    page.select_option("#height", "1")
    page.uncheck("#features")
    page.uncheck("#contours")
    require(picture(0) != before[0], "unchanged vertical scale and overlays")
    page.click("#flat")
    require(page.is_visible("#flat0") and page.is_visible("#flat1"), "plan unavailable")
    require(page.is_hidden("#north0") and page.is_hidden("#north1"), "orbit compass in north-up plan")
    page.locator("#flat0").click(position=dict(x=80, y=50))
    require(page.inner_text("#probe0").split("·")[1] == page.inner_text("#probe1").split("·")[1]
            and "E 0 m, N 0 m" not in page.inner_text("#probe1"), "probe not synchronized")
    page.click("#side")
    page.click("#zoomIn")
    page.click("#zoomOut")
    page.click("#oblique")
    page.click("#wet")
    contains(page, "#date", "May 13, 2025")
    page.click("#first")
    contains(page, "#date", "May 16, 2025")
    contains(page, "#daily", "20.5 m³")
    page.locator("#inspect button").last.click()
    page.click("#first")
    contains(page, "#date", "May 10, 2025")
    page.click("#allDays summary")
    page.locator("#dayRows tbody tr:nth-child(365)").wait_for(state="visible")
    require(page.locator("#dayRows tbody tr").count() == 365, "incomplete calendar")
    contains(page, "#dayRows tbody tr:nth-child(365)", "Dec 31")
    page.click("#allDays summary")
    page.locator("#inspect button").first.click()
    page.locator("#costs button").nth(6).click()
    compare(page, water, base, pair=True, trucks=6)
    contains(page, "#headlines", "153.5 m³")
    page.click("#compare")
    page.click("#reset")
    page.locator("#east").press("ArrowRight")
    for _ in range(3):
        page.locator("#east").press("ArrowRight")
    compare(page, water, base, east=4)
    page.select_option("#gauge", "US1NJWR0001")
    page.select_option("#year", "2024")
    page.check("#thermal")
    page.select_option("#cover", "covered")
    page.select_option("#outage", "pump")
    page.select_option("#start", "365")
    change(page, "days", 3)
    compare(page, water, base, year="2024", second=True, thermal=True, cover="covered", east=4,
            outage="pump", start=365, days=3)
    contains(page, "#stressDate", "Stops at year end")
    page.click("#allDays summary")
    page.locator("#dayRows tbody tr:nth-child(366)").wait_for(state="visible")
    require(page.locator("#dayRows tbody tr").count() == 366, "leap day missing")
    contains(page, "#dayRows tbody tr:nth-child(60)", "Feb 29")
    page.click("#allDays summary")
    page.click("#reset")
    page.locator("#controls summary").last.click()
    for k in ("tank", "sump", "moisture", "pump", "load", "outlet", "trucks"):
        page.locator("#"+k).press("Home")
    compare(page, water, base, tank=0, sump=0, moisture=0, pump=0, load=0, outlet=0, trucks=0)
    page.click("#reset")
    page.click("#browse")
    for name, message in (("missing", "No usable coordinate"), ("grey", "terrain sample is missing")):
        page.select_option("#support", name)
        page.locator("#list button").first.click()
        ready(page)
        contains(page, "#status", message)
        contains(page, "#status", "FWASTE-REF-253")
        require(page.is_hidden("#simulation"), "stale simulation after refusal")
        page.click("#browse")
    page.click("#clear")
    k = next(k for k, r in water["records"].items() if r["full"] and "2025" not in r["rain"])
    page.fill("#find", k)
    page.click(f'button[data-key="{k}"]')
    ready(page)
    contains(page, "#supportNote", "No complete rain year")
    require(page.is_hidden("#results") and page.is_visible("#terrain"), "missing gauge silently filled")
    page.click("#browse")
    k = next(k for k, r in water["records"].items() if r["full"] and "2025" in r["rain"] and "2025" not in r["temp"])
    page.fill("#find", k)
    page.click(f'button[data-key="{k}"]')
    page.check("#thermal")
    ready(page)
    contains(page, "#supportNote", "Temperature pair unavailable")
    require(page.is_hidden("#results"), "manufactured temperature")
    page.click("#demo")
    compare(page, water, base, pair=True)
    paired(page, water, base)
    return vertices


def phone(page, entry, webgl):
    page.goto(entry.as_uri(), timeout=55000)
    require(page.evaluate("document.documentElement.scrollWidth <= innerWidth"), "landing page wider than phone")
    page.tap('a[href="storm.html"]')
    ready(page)
    require(page.is_hidden("#fallback") == webgl and page.is_visible("#flat0") != webgl,
            "unexpected mobile renderer")
    contains(page, "#headlines", "34.4 m³")
    if not webgl:
        page.tap("#flat0", position=dict(x=42, y=80))
        require("E 0 m, N 0 m" not in page.inner_text("#probe0"), "plan probe failed")
    page.tap("#change")
    page.select_option("#outage", "none")
    ready(page)
    contains(page, "#headlines", "0.0 m³")
    page.tap("#change")
    page.tap("#demo")
    ready(page)
    contains(page, "#headlines", "716.1 m³")
    page.tap("#pairOpen")
    page.fill("#pairFind", EXAMPLE+" "+REPORT)
    page.tap("#pairList button")
    ready(page)
    page.tap('#pairDetail button[data-station="US1NJWR0001"]')
    ready(page)
    contains(page, "#headlines", "357.3 m³")
    page.tap("#recordLinks a")
    ready(page)
    page.tap("#toggleSearch")
    page.fill("#find", "PAR502205")
    page.tap("#list button")
    contains(page, "#identity", "ECHO:2202787")
    page.tap("#mapButton")
    page.select_option("#mapRegion", "AK")
    require(page.locator("#chart path").count() > 0, "missing Alaska inset")
    ready(page)


def run(args):
    from playwright.sync_api import Error, sync_playwright
    receipt = release.verify(args.root, args.expect)
    view = receipt["views"]["storm"]
    entry = args.root.absolute() / "current/index.html"
    water = storm.load(entry.with_name("storm.json"), view["pin"], view["known_from"])
    def read(name):
        raw = payload.verified(entry.with_name(name+".json"), view["pins"][name], assets.LIMIT)
        return assets.src.debris.decode_json(raw, name)
    base, epa = read("relief"), read("facilities")
    errors = []
    def new_page(browser, width, height):
        page = browser.new_page(offline=True, has_touch=width < 850, reduced_motion="reduce",
                                 viewport=dict(width=width, height=height))
        page.set_default_timeout(15000)
        page.set_default_navigation_timeout(50000)
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.on("console", lambda m: errors.append(m.text[:120]) if m.type == "error" else None)
        page.on("request", lambda r: errors.append(r.url[:60]) if not r.url.startswith(("file:", "blob:")) else None)
        return page
    try:
        with sync_playwright() as playwright:
            for gpu in (True, False):
                flags = ["--disable-background-networking", "--enable-unsafe-swiftshader" if gpu else "--disable-webgl"]
                with playwright.chromium.launch(channel="chrome", headless=True, args=flags) as browser:
                    if gpu:
                        page = new_page(browser, 1440, 970)
                        page.goto(entry.as_uri())
                        require(page.inner_text("#edition") == receipt["edition"]
                                and page.is_hidden("#archive") == (receipt["edition"] == "CURRENT")
                                and page.locator('article a, aside a, section a').count()
                                == len(receipt["views"]), "incomplete atlas landing")
                        page.click('a[href="facilities.html"]')
                        check_history(page, epa)
                        vertices = exercise(page, water, base)
                        snapshot = args.root.absolute() / "releases" / args.expect / "index.html"
                        page.goto(snapshot.as_uri())
                        require(page.inner_text("#edition") == "SNAPSHOT" and page.is_visible("#archive"),
                                "historical landing looks current")
                        page.click('a[href="facilities.html"]')
                        ready(page)
                        require(page.inner_text("#edition") == "SNAPSHOT" and page.is_visible("#archived"),
                                "historical facilities look current")
                        page.goto(snapshot.with_name("storm.html").as_uri()+"#unknown%3A0")
                        ready(page)
                        contains(page, "#status", "FWASTE-REF-253")
                        require(page.inner_text("#edition") == "SNAPSHOT" and page.is_visible("#archived"),
                                "historical storm page looks current")
                        page.close()
                    for width in ([768, 390] if gpu else [375, 320]):
                        small = new_page(browser, width, 854)
                        phone(small, entry, gpu)
                        small.close()
    except Error as exc:
        raise ValueError("Chrome failed an atlas interaction "+str(exc)[:380]) from exc
    require(not errors, "offline page failure "+str(errors[:1]))
    require(release.verify(args.root, args.expect) == receipt, "edition changed during replay")
    return dict(release=args.expect, vertices=vertices, widths=[1440, 768, 390, 375, 320], fallback=True,
                days=[365, 366], page_errors=0, external_requests=0, export_authorized=False, calibrated=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", default=Path("data/atlas"), type=Path)
    parser.add_argument("--expect", required=True)
    opts = parser.parse_args()
    sys.exit(payload.run(lambda: assets.src.debris.checked(lambda: run(opts))))
