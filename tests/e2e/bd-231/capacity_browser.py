"""Exercise the installed or staged capacity studies, including failed saved links, in offline Chrome."""

import argparse
import sys
from pathlib import Path
from urllib.parse import quote, unquote

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release as atlas
import capacity_data
import capacity_parity as parity
import capacity_trucks as trucks
import intake_flow
from us_assets import canonical, payload, require, src

HOME = ["1000046", "1003918"]
WIDTHS = (320, 390, 750, 900, 1062, 1234, 1680)
SAVED = "document.documentElement.dataset.selectionState==='matched' && document.body.dataset.ready==='true'"


def text(page, selector, *parts):
    found = page.locator(selector).inner_text()
    require(
        all(part in found for part in parts), "missing " + repr(parts) + " in " + selector + " · " + found[:150]
    )


def ready(page, role):
    page.wait_for_function(SAVED, timeout=45000)
    require(page.locator("#error").is_hidden() and page.is_visible("#studyBody"), "unexpected page refusal")
    text(page, "#edition", role)
    require(page.is_visible("#archived") == (role != "CURRENT"), "archive warning conflicts with " + role)
    if role == "CANDIDATE":
        text(page, "#archived", "Staged copy")


def resize(page, role):
    for w in WIDTHS:
        page.set_viewport_size({"width": w, "height": 825})
        page.evaluate("()=>new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(()=>done(true))))")
        ready(page, role)
        require(page.evaluate("document.documentElement.scrollWidth<=innerWidth"), f"overflow at {w}px")
    page.set_viewport_size({"width": 1390, "height": 975})
    return len(WIDTHS)


def reject(page, view, role, invalid):
    address = page.url
    pin = page.evaluate("document.documentElement.dataset.selection")
    base = address.split("#", 1)[0]
    # Mutate an open link, then revisit the original without a reload. No stale result should be readable.
    for key, code in (("0" * 64 + "/" + view + "/1000046", 530), (pin + "/" + view + "/" + invalid, 531)):
        page.goto(base + "#" + quote(key, safe=""))
        page.wait_for_function(
            "document.body.dataset.ready==='false' && document.getElementById('studyBody').hidden"
        )
        text(page, "#error", "FWASTE-REF-" + str(code))
        require(unquote(page.url.split("#", 1)[1]) == key, "invalid case silently rewritten")
        page.goto(address)
        ready(page, role)
    return 2


def audit_directory(page, data):
    # Use the real search event and table display for every original reporter, including nonmatches.
    rows = page.evaluate(
        r"""ids=>{
          const search=document.getElementById("search");
          return ids.map(id=>{
            search.value=id;
            search.dispatchEvent(new Event("input"));
            const node=document.getElementById("evidenceInfo");
            const t=node.innerText;
            return {site:CapacityStudy.selected().site,
              invalid:/\b(?:NaN|null|undefined|Infinity)\b/.test(t),
              first:t.split("\n")[0],last:node.querySelector("a[href*='intake.html']")?.getAttribute("href"),
              rows:[...node.querySelectorAll("table:first-of-type tbody tr")].map(r=>r.cells[0].innerText)};
          });
        }""",
        list(data["sites"]),
    )
    for (key, site), result in zip(data["sites"].items(), rows, strict=True):
        require(
            result["site"] == key
            and not result["invalid"]
            and result["first"].startswith(key + " · " + site["state"])
            and unquote(result["last"]).endswith("/intake/" + key),
            "wrong selected filing " + key,
        )
        state = "texas" if site["state"] == "TX" else "california"
        link = data[state]["sites"].get(key)
        expected = [v["permit" if state == "texas" else "swis"] for v in link["records"]] if link else []
        require(result["rows"][: len(expected)] == expected, "different permit or SWIS rows for " + key)
    return len(rows)


def review(page, data, role, full):
    ready(page, role)
    default = page.evaluate("CapacityStudy.selected()")
    require(default["ids"] == ["1002514", "1006465", "1006817"], "changed default choice")
    text(page, "#subtitle", "60 of 172")
    text(page, "#lead", "62642058900/4084600589%")
    text(page, "#scorecards", "60", "58", "56", "40")
    page.focus("#grid")
    page.keyboard.press("ArrowRight")
    require(page.evaluate("CapacityStudy.selected().pair") != default["pair"], "keyboard did not change pair")
    page.keyboard.press("Enter")
    require(page.evaluate("CapacityStudy.selected().site===CapacityStudy.selected().pair[0]"), "pair link lost")
    page.click("#nominal")
    page.select_option("#width", "20")
    text(page, "#lead", "Ranges touch or overlap")
    page.select_option("#width", "0")
    page.select_option("#rule", "gap")
    text(page, "#subtitle", "26 of 172")
    page.select_option("#file1", "1000090")
    require(page.input_value("#rule") == "custom", "a manual file stayed labeled optimal")
    choice = page.evaluate("CapacityStudy.selected().ids")
    page.select_option("#width", "10")
    require(choice == page.evaluate("CapacityStudy.selected().ids"), "manual order changed with width")
    page.select_option("#countPicks", "2")
    require(page.is_hidden("#file3"), "inactive slot remained visible")
    page.select_option("#countPicks", "3")
    page.click("#nominal")
    page.click("#rateExample")
    text(page, "#evidenceInfo", "1193", "1,200 lb/yd³", "0%\t22\t16\t0\t6")
    page.select_option("#rate", "800")
    selection = page.evaluate("CapacityStudy.selected()")
    page.reload()
    ready(page, role)
    parity.equal(page.evaluate("CapacityStudy.selected()"), selection, "restored review")
    require(page.input_value("#rate") == "800", "conversion lost")
    page.click("#mandatoryExample")
    text(page, "#count", "of 2")
    text(page, "#evidenceInfo", "Mandatory review")
    page.click("#mixed")
    text(page, "#evidenceInfo", "2002-06-01", "2020-01-31", "No single-date screen")
    page.click("#badlands")
    text(page, "#evidenceInfo", "4,900,000", "48,702,861", "33-AA-0006")
    page.fill("#search", "no such record with this identifier")
    text(page, "#count", "0 matches")
    text(page, "#evidenceInfo", "No matching records")
    page.fill("#search", "1002514")
    page.click("#scope > summary")
    text(page, "#coverage", "Texas\t98\t76\t22\t22\t54", "California\t93\t71\t14\t22\t57")
    checks = {"widths": resize(page, role), "reporters": audit_directory(page, data)}
    page.click("#nominal")
    checks.update(parity.compare_selections(page, data, full))
    checks["refusals"] = reject(page, "capacity", role, "0~custom~1002514,1002514~1002514,1000090~1002514~1200")
    page.click("#badlands")
    page.locator('#evidenceInfo a[href^="intake.html"]').click()
    page.wait_for_url(lambda url: "/intake.html#" in url)
    ready(page, role)
    require(
        page.evaluate("IntakeStudy.selected().origins") == [HOME[0]], "state to federal link lost the reporter"
    )
    page.locator('#sourceNames a[href^="capacity.html"]').click()
    page.wait_for_url(lambda url: "/capacity.html#" in url)
    ready(page, role)
    text(page, "#evidenceInfo", "4,900,000", "48,702,861")
    return checks


def local(page, data, role):
    ready(page, role)
    checks = {}
    defaults = intake_flow.settings()
    baseline = intake_flow.compare(data, HOME)
    parity.equal(page.evaluate("IntakeStudy.selected()"), baseline, "Badlands and Mid-Valley")
    text(page, "#mass", "52,246,954 kg unserved")
    text(page, "#summary", "Each fits separately")
    checks["cells"] = parity.check_grid(page, data, HOME, defaults, [])
    page.focus("#step")
    page.keyboard.press("Home")
    text(page, "#frameLabel", "Step 0 of 7", "0 kg assigned")
    for i, s in enumerate(baseline["steps"], 1):
        page.keyboard.press("ArrowRight")
        text(page, "#frameLabel", f"Step {i} of 7")
        prefix = page.evaluate("step=>IntakeStudy.prefix(step).flow", i)
        if s["reassign_to"]:
            text(page, "#commentary", "1,043,568 kg of A", "California Street", "El Sobrante")
            require(prefix["1010207"] == [0, 1043568], "exchange did not free the right slot")
            checks["flow_widths"] = resize(page, role)
            page.focus("#step")
    parity.equal(prefix, baseline["allocation_kg"], "final replay")
    page.click("#map")
    text(page, "#mapNote", "great circles")
    checks["map_widths"] = resize(page, role)
    page.click("#flows")
    page.select_option("#priority", "first")
    require(
        page.evaluate("IntakeStudy.selected().tests.reserve.quota_kg") == [65220132, 36361857], "first priority"
    )
    page.select_option("#priority", "second")
    require(
        page.evaluate("IntakeStudy.selected().tests.reserve.quota_kg") == [12973178, 88608811], "second priority"
    )
    page.select_option("#mode", "pace")
    text(page, "#mass", "14,290,934")
    page.click("#example")
    page.click("#record-1007682")
    text(page, "#evidence", "inert", "Verify the permitted material")
    page.click("#toggle-1007682")
    text(page, "#mass", "73,350,948")
    checks["cells"] += parity.check_grid(page, data, HOME, defaults, ["1007682"])
    page.click("#toggle-1007693")
    withheld = intake_flow.compare(data, HOME, excluded=["1007682", "1007693"])
    parity.equal(page.evaluate("IntakeStudy.selected()"), withheld, "two withheld")
    page.reload()
    ready(page, role)
    parity.equal(page.evaluate("IntakeStudy.selected()"), withheld, "restored withheld list")
    page.click("#test-100-50")
    larger = dict(defaults, radius=100, surge=50)
    parity.equal(
        page.evaluate("IntakeStudy.selected()"),
        intake_flow.compare(data, HOME, excluded=["1007682", "1007693"], **larger),
        "larger radius",
    )
    checks["cells"] += parity.check_grid(page, data, HOME, larger, ["1007682", "1007693"])
    page.select_option("#radius", "25")
    text(page, "#excluded", "0 withheld")
    page.click("#example")
    page.click("#toggle-1007693")
    text(page, "#mass", "113,089,277")
    page.click("#restore")
    parity.equal(page.evaluate("IntakeStudy.selected()"), baseline, "restored receivers")
    page.click("#fragile")
    text(page, "#summary", "A single refusal")
    page.click("#toggle-1007693")
    text(page, "#mass", "57,925,535")
    page.click("#isolated")
    text(page, "#summary", "No other active point")
    require(page.is_disabled("#step") and page.is_disabled("#priority"), "zero-step controls")
    page.click("#together")
    require(page.evaluate("IntakeStudy.selected().origins") == ["1007212", "1007725"], "two IDs conflated")
    page.click("#example")
    checks["refusals"] = reject(page, "intake", role, "local~30,50,100,25,reserve,first~1000046,1000046~~1000046")
    parity.equal(page.evaluate("IntakeStudy.selected()"), baseline, "recovery")
    return checks


def survey(page, role):
    page.click("#surveyTab")
    text(page, "#surveySummary", "94 / 830", "33", "21", "232 / 916")
    text(page, "#totals", "830 pairs", "Reserve a year\t94\t21\t378\t33")
    page.fill("#search", "1000046 1003918")
    text(page, "#count", "of 1")
    text(page, "#sampleInfo", "52,246,954")
    page.locator("#sampleInfo button").click()
    text(page, "#stageHeading", "Badlands", "Mid-Valley")
    page.click("#surveyTab")
    page.fill("#search", "")
    page.select_option("#filter", "pairs")
    page.select_option("#survey-radius", "150")
    text(page, "#surveySummary", "656 / 830", "584")
    page.select_option("#surveyMode", "peak")
    page.select_option("#sort", "name")
    page.click("#next")
    page.locator("#list button").first.click()
    saved = page.inner_text("#sampleInfo")
    page.reload()
    ready(page, role)
    require(
        saved == page.inner_text("#sampleInfo") and page.input_value("#survey-radius") == "150",
        "national link drift",
    )
    page.click("#resetSurvey")
    text(page, "#count", "of 33")
    return resize(page, role)


def history(page, role):
    page.click("#historyTab")
    page.click("#quarantine")
    text(page, "#bridge", "7948535.0211", "-302008.8382", "8194052.7937", "38 years changed")
    text(page, "#outcomes", "12,146", "1,001", "233", "768", "6,007 of 11,494")
    page.select_option("#startYear", "2022")
    page.select_option("#allPct", "10")
    text(page, "#outcomes", "919", "182", "Starting years 2022")
    require(page.input_value("#pct") == "10", "local and national historical thresholds differ")
    page.select_option("#reporter", "1000331")
    text(page, "#historyNote", "No 2023 report")
    page.select_option("#reporter", "1002140")
    text(page, "#historyNote", "Zero intake")
    page.select_option("#reporter", "1007853")
    text(page, "#historyNote", "Annual intake missing")
    page.select_option("#year", "2010")
    text(page, "#bridge", "no starting report")
    page.locator("#annualNumbers").evaluate("n=>n.parentElement.open=true")
    require(page.locator("#annualNumbers tbody tr").count() == 14, "missing calendar years")
    widths = resize(page, role)
    page.reload()
    ready(page, role)
    page.click("#localTab")
    text(page, "#inactive", "Paris Landfill", "cannot serve")
    require(not page.is_visible("#scenario"), "a different record appeared instead of a withheld result")
    page.click("#example")
    text(page, "#mass", "52,246,954")
    return widths


def run(args):
    from playwright.sync_api import Error, sync_playwright

    verified = atlas.verify(args.root, args.expect)
    require(verified["edition"] == args.role, "wrong release role")
    root = args.root.absolute()
    data = capacity_data.read(root / "releases" / args.expect, verified["views"])
    errors = []
    try:
        with (
            sync_playwright() as app,
            app.chromium.launch(
                channel="chrome",
                headless=True,
                args=["--disable-background-networking", "--enable-unsafe-swiftshader"],
            ) as browser,
        ):
            page = browser.new_page(
                viewport={"width": 1390, "height": 975}, offline=True, reduced_motion="reduce"
            )
            page.set_default_timeout(25000)
            page.set_default_navigation_timeout(85000)
            page.on("pageerror", lambda e: errors.append(str(e)[:160]))
            page.on("request", lambda r: None if r.url.startswith("file:") else errors.append("external request"))
            page.on("console", lambda m: errors.append(m.text[:180]) if m.type == "error" else None)
            base = root / "current"
            page.goto((base / "capacity.html").as_uri())
            state = review(page, data["capacity"], args.role, args.full)
            page.goto((base / "intake.html").as_uri())
            checks = local(page, data["intake"], args.role)
            checks["survey_widths"] = survey(page, args.role)
            checks["history_widths"] = history(page, args.role)
            checks["trucks"] = trucks.exercise(
                page, data["intake"], args.role, args.full, text, resize, ready, reject
            )
            checks.update(parity.compare_plans(page, data["intake"], args.full))
            checks.update(parity.compare_surveys(page, data["intake"], args.full))
            ready(page, args.role)
            require(not errors, "browser error " + str(errors[:1]))
            page.close()
    except Error as exc:
        raise ValueError("offline capacity replay failed " + str(exc)[:450]) from exc
    require(
        canonical(verified) == canonical(atlas.verify(args.root, args.expect)), "changed during browser replay"
    )
    return {
        "release": args.expect,
        "edition": args.role,
        "study_pins": {name: verified["views"][name]["pin"] for name in capacity_data.NAMES},
        "full": args.full,
        "capacity": state,
        "intake": checks,
        "external_requests": 0,
        "page_errors": 0,
        "export_authorized": False,
        "decision_grade": False,
    }


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    parser.add_argument("--role", choices=["CURRENT", "CANDIDATE"], required=True)
    parser.add_argument(
        "--full", action="store_true", help="all review lists, default cases and 192 national settings"
    )
    opts = parser.parse_args()
    sys.exit(payload.run(lambda: src.debris.checked(lambda: run(opts))))
