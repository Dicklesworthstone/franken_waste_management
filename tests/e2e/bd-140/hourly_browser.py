"""Replay all paired annual results and inspect the measured and uniform hours in offline Chrome."""
import argparse
from collections import Counter
from datetime import date
import json
import math
from pathlib import Path
import sys
from urllib.parse import quote, unquote

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch_offline as offline
from dispatch_offline import atlas
from dispatch import assets, canonical, payload, require, src
import hourly
import hourly_model
import hourly_timing


def selected(page):
    return page.evaluate("HourlyStudy.selected()")


def follow_study(page, name, view):
    """A committed navigation can still be parsing the destination's embedded data."""
    folder = page.url.partition("#")[0].rsplit("/", 1)[0]
    marker = page.locator("html").get_attribute("data-selection")
    page.click("#"+name+"Link")
    page.wait_for_url(lambda url: url.partition("#")[0] == folder+"/"+name+".html")
    page.locator('body[data-ready="true"]').wait_for(state="attached")
    page.wait_for_function("document.documentElement.dataset.selectionState==='matched'")
    require(marker and marker == page.locator("html").get_attribute("data-selection")
            and page.is_hidden("#error"), "study link changed edition or failed to load "+name)
    proof = src.debris.decode_json(page.text_content("#proof"), name+" evidence")
    field, pin = ("dispatch", "dispatch_pin") if name == "dispatch" else ("study", "pin")
    require(proof[field] == view[pin], "study link opened different inputs for "+name)


def whole_years(page, data, report, counts):
    expected = {(k, y, n, kind) for y, entries in data["support"].items() for k, status in entries.items()
                if status == "complete" for n in (1, 2) for kind in ("outlet", "none")}
    for start in range(0, len(report["rows"]), 10):
        rows = report["rows"][start:start+10]
        cases = [(r["anchor"], r["year"], r["settings"]["fleet"], r["settings"]["outage"]) for r in rows]
        for case in cases:
            require(case in expected, "extra or duplicate hourly comparison")
            expected.remove(case)
        batch = page.evaluate("cases=>JSON.stringify(cases.map(c=>HourlyStudy.run(...c)))", cases)
        offline.same(rows, src.debris.decode_json(batch, "paired annual results"), counts, "annual."+str(start))
        counts["annual_cases"] += 2*len(rows)
    require(not expected, "missing supported hourly comparisons")


def clocks(page, data, counts):
    current = selected(page)
    args = [current[k] for k in ("key", "year", "trucks", "outage")]
    py = hourly_model.compare(data, *args, trace=True)
    for mode in ("measured", "uniform"):
        py[mode].pop("book")
        counts["hour_rows"] += sum(map(len, py[mode]["hours"]))
        counts["trips"] += py[mode]["trips"]
    browser = page.evaluate("a=>JSON.stringify(HourlyStudy.run(...a,true))", args)
    offline.same(py, src.debris.decode_json(browser, "selected hours"), counts, "hourly."+".".join(map(str, args)))
    wanted = py["measured"]["deficit_l"]/1000
    require(f"{wanted:,.3f} m³" == page.locator("#values b").nth(1).text_content(), "wrong annual shortfall")
    require(page.locator("#dailyRows tbody tr").count() == 24, "missing hourly entry")
    return py


def fit(page, width):
    page.set_viewport_size(dict(width=width, height=980))
    page.wait_for_function("""()=>document.querySelector('#timeline svg')?.viewBox.baseVal.width
        ===document.querySelector('#timeline').clientWidth""")
    require(page.evaluate("document.documentElement.scrollWidth <= innerWidth") and page.is_hidden("#error"),
            f"broken layout at {width}px")


def check_stocks(page, data, counts):
    """Sum the printed Python daily ledger over disjoint parts of the year, for each point and together."""
    current = selected(page)
    when = date.fromisoformat(page.input_value("#startDate"))
    case = hourly_timing.experiment(data, current["key"], current["year"], when, trace=True)["rows"][0]
    first = case["day"]
    end = first+4
    for i in (-1, 0, 1, 2):
        wanted = {}
        for mode in hourly_timing.MODES:
            sites = case[mode][current["trucks"]-1]["operation"]["sites"]
            chosen = sites if i == -1 else [sites[i]]
            rows = [r for s in chosen for r in s["rows"]]
            closed = [r for r in rows if r["outage"] == "outlet"]
            require(len(closed) == 4*len(chosen), "wrong number of interrupted cell days")
            opening = math.fsum(r["tank"]+r["sump"] for r in rows if r["day"] == first-1)
            closing = math.fsum(r["tank"]+r["sump"] for r in rows if r["day"] == end-1)
            wanted[mode] = dict(opening=opening, closing=closing, during=math.fsum(r["deficit"] for r in closed),
                                annual=math.fsum(s["deficit"] for s in chosen),
                                before=math.fsum(r["deficit"] for r in rows if r["day"] < first),
                                after=math.fsum(r["deficit"] for r in rows if r["day"] >= end),
                                **{k: math.fsum(r[k] for r in closed) for k in ("inlet", "treated", "hauled")})
        offline.same(wanted, page.evaluate("i=>HourlyStudy.balance(i)", i), counts, f"{when}.water.{i}")
        counts["water_books"] += 2
    return case


def stress_controls(page, data, counts):
    page.click("#denton")
    page.click("#showDates")
    page.click("#stockBook summary")
    require("4.809" in page.inner_text("#beforeOutage") and "18.146" in page.inner_text("#fourDayTable"),
            "opening stock or shortfall after treatment missing")
    check_stocks(page, data, counts)
    page.click("#testDates")
    page.locator("#calendarResults").wait_for(state="visible", timeout=150000)
    require("539.763" in page.inner_text("#peakRecorded") and "456.112" in page.inner_text("#peakUniform")
            and "350 starts" in page.inner_text("#wetReference"), "wrong worst window or storage count")
    page.click("#peakRecorded")
    require(page.input_value("#startDate") == "2024-06-01" and "891.725" in page.inner_text("#beforeOutage")
            and "258.629" in page.inner_text("#fourDayTable") and "281.134" in page.inner_text("#fourDayTable")
            and "89.154" in page.inner_text("#antecedent"), "June 1 carry-in missing")
    check_stocks(page, data, counts)
    page.select_option("#stockSite", "1")
    require("293.601" in page.inner_text("#beforeOutage") and "Point B" in page.inner_text("#fourDayTable"),
            "wrong member balance")
    page.select_option("#stockSite", "-1")
    for width in (320, 390, 920, 1440):
        fit(page, width)
        page.wait_for_function("""()=>document.querySelector('#stressPlot svg').viewBox.baseVal.width
            ===document.querySelector('#stressPlot').clientWidth""")
        require(page.locator("#stockDetails .tableframe").evaluate_all("xs=>xs.every(t=>t.scrollWidth<=t.clientWidth)"),
                f"water ledger cut off at {width}px")
        counts["stress_widths"] += 1
    page.click("#peakRecorded")
    require(page.input_value("#startDate") == "2024-06-02" and "468.466" in page.inner_text("#fourDayTable"),
            "second tied maximum missing")
    page.focus("#startTrack")
    page.keyboard.press("ArrowLeft")
    require(page.input_value("#startDate") == "2024-06-01", "start cursor failed")
    page.select_option("#trucks", "1")
    require("795.370" in page.inner_text("#peakRecorded") and "714.554" in page.inner_text("#peakUniform"),
            "stale truck-count extrema")
    page.focus("#startTrack")
    for key, when in (("End", "2024-12-28"), ("Home", "2024-01-01")):
        page.keyboard.press(key)
        require(page.input_value("#startDate") == when, "missing end date "+when)
        check_stocks(page, data, counts)
    page.select_option("#outage", "none")
    require(page.is_hidden("#fourDays") and page.evaluate("HourlyStudy.balance(-1)") is None,
            "a closed-outlet ledger remained under continuous treatment")
    page.click("#maxWindow")
    require(page.input_value("#startDate") == "2024-04-08" and page.is_visible("#fourDays"),
            "failed to restore wet window")
    page.click("#stockBook summary")


def calendar_controls(page, url, view, counts):
    page.click("#glencoe")
    page.click("#showDates")
    require(page.input_value("#startDate") == "2024-06-15" and "22.545" in page.inner_text("#dateEffect")
            and "9.320" in page.inner_text("#dateEffect"), "Glencoe reversal missing")
    page.click("#testDates")
    page.click("#endSweep")
    require(page.is_hidden("#calendarResults") and not page.is_disabled("#testDates"), "cannot stop calendar")
    page.click("#testDates")
    page.locator("#calendarResults").wait_for(state="visible", timeout=150000)
    text = page.inner_text("#calendarStatus")
    require("363 starts" in text and "359 dates" in text and "1 date." in text, "wrong daily effects")
    require(page.is_disabled("#peakRecorded") and "All starts tie" in page.inner_text("#peakRecorded")
            and "250.879" in page.inner_text("#peakRecorded"), "all-start tie was presented as one worst date")
    dates = page.locator("#differentDates tbody tr")
    require(dates.count() == 4 and "-22.545" in dates.nth(1).inner_text() and "+9.320" in dates.nth(1).inner_text(),
            "wrong calendar table")
    for width in (320, 390, 920, 1440):
        fit(page, width)
        require(page.locator("#differentDates .tableframe").evaluate("t=>t.scrollWidth<=t.clientWidth"),
                f"calendar columns lost at {width}px")
        counts["calendar_widths"] += 1
    page.click('#calendar button[data-effect="Reversal"]')
    require(page.input_value("#day") == "2024-06-15" and selected(page)["hour"] == 6
            and "hourly_timing.py" in page.text_content("#reproduce"), "missing manual replay")
    page.click("#nextMonth")
    page.locator("#calendar button").first.focus()
    page.keyboard.press("Enter")
    require(page.input_value("#startDate") == "2024-07-01" and page.input_value("#day") == "2024-07-01",
            "month control or keyboard chose wrong date")
    page.click("#prevMonth")
    page.locator("#differentDates button").nth(2).click()
    require(page.input_value("#startDate") == "2024-06-16" and "10.290" in page.inner_text("#dateEffect"),
            "table did not apply the selected date")
    page.select_option("#trucks", "1")
    page.click("#backToChart")
    page.click("#nextDay")
    saved = page.url
    fields = src.debris.decode_json(unquote(saved.split("#", 1)[1]), "calendar link")
    require(fields[4:] == [1,"outlet",0,168,6,view["timing"],167], "manual link lost its start or display day")
    page.reload()
    require(page.url == saved and page.input_value("#day") == "2024-06-17"
            and page.input_value("#startDate") == "2024-06-16", "reloaded a different outage")
    follow_study(page, "dispatch", view)
    shift = page.evaluate("DispatchStudy.selected()")
    require(shift["settings"]["start"] == 167 and shift["day"] == 168, "wrong daily dates")
    follow_study(page, "hourly", view)
    require(page.url == saved, "daily round trip silently selected a different treatment window")
    page.click("#allGroups")
    page.locator("#cases tbody tr").first.wait_for(timeout=150000)
    require(page.locator("#cases tbody tr").count() == 38, "manual outage population missing")
    page.locator("#cases button").first.click()
    require(page.input_value("#startDate") == "2024-06-16", "population link dropped the fixed date")
    page.click("#maxWindow")
    require(page.locator("#cases table").count() == 0 and "hourly.py compare" in page.text_content("#reproduce"),
            "stale population after changing the start")
    page.click("#denton")
    page.fill("#startDate", "2024-02-29")
    require(selected(page)["day"] == 59, "lost February 29")
    page.click("#testDates")
    page.select_option("#year", "2025")
    page.fill("#startDate", "2025-12-28")
    require(selected(page)["day"] == 361 and "2025-12-31" in page.inner_text("#calendarLabel")
            and page.is_hidden("#calendarResults") and not page.is_disabled("#testDates"), "stale leap calendar")
    page.fill("#startDate", "2025-12-29")
    require(page.input_value("#startDate") == "2025-12-28" and selected(page)["day"] == 361,
            "accepted a partial final outage")
    for position, value in ((9, "0"*64), (10, False), (10, -1), (10, 363), (5, "none")):
        bad = fields.copy()
        bad[position] = value
        page.goto(url+"#"+quote(json.dumps(bad, separators=(",",":"))))
        page.locator("#error").wait_for(state="visible")
        require(page.is_hidden("#studyBody") and "FWASTE-REF-531" in page.inner_text("#error"),
                "invalid calendar link accepted")
        counts["bad_calendar_links"] += 1
        page.goto(saved)
        page.locator('body[data-ready="true"]').wait_for(state="attached")
        require(page.is_hidden("#error") and page.input_value("#startDate") == "2024-06-16", "failed to recover")
    page.goto("about:blank")
    page.goto(url)


def exercise(page, url, data, view, report):
    counts = Counter()
    page.set_default_timeout(65000)
    page.goto(url)
    page.locator("body[data-ready=true]").wait_for(state="attached")
    proof = src.debris.decode_json(page.text_content("#proof"), "hourly evidence")
    require(proof["study"] == view["pin"] and proof["model"] == view["model"]
            and proof["timing"] == view["timing"] == hourly_timing.method()
            and proof["shared_haulage"] == view["dispatch_pin"] and proof["receipt"] == view["receipt"]
            and proof["known_from"] == view["known_from"], "changed browser observations")
    original = selected(page)
    require(original == dict(key="hh:1000372", year="2024", trucks=2, outage="outlet", at=0, day=99, hour=1,
                             available=True), "changed opening example")
    first = clocks(page, data, counts)
    require(first["uniform"]["feasible"] and not first["measured"]["feasible"]
            and first["change"]["deficit_l"] == 20420 and "33.782" in page.inner_text("#readout"),
            "Denton timing or storage changed")
    page.click("#gap")
    require((selected(page)["day"], selected(page)["hour"]) == (102, 0)
            and page.input_value("#day") == "2024-04-12" and "0.000 mm" in page.inner_text("#dayNote"),
            "missing delayed shortfall")
    page.focus("#timeline")
    page.keyboard.press("End")
    require(selected(page)["hour"] == 23, "hour 23 missing")
    page.keyboard.press("ArrowLeft")
    require(selected(page)["hour"] == 22, "hour navigation failed")
    saved = page.url
    page.reload()
    require(selected(page)["hour"] == 22 and selected(page)["day"] == 102, "lost selected hour")
    page.click("#prevDay")
    page.click("#nextDay")
    require(page.url == saved, "day buttons changed the saved hour")
    page.click("#pulse")
    require(selected(page) == original, "missing peak hour")
    page.click("#week button:last-child")
    require(selected(page)["day"] == 102, "wrong week button")
    page.click("#change")
    require(selected(page)["day"] != 102, "wrong first pickup change")
    page.locator("#stations button").nth(2).click()
    require(selected(page)["at"] == 2 and page.inner_text("#pointYear").startswith("C"), "wrong cell")
    page.click("#allDays summary")
    page.click("#evidence summary")
    page.click("#allGroups")
    page.locator("#cases tbody tr").first.wait_for(timeout=150000)
    require(page.locator("#cases tbody tr").count() == 38 and "6 of 38" in page.inner_text("#status")
            and "3 distinct sets" in page.inner_text("#status"), "wrong population count or independence claim")
    for width in (320, 390, 920, 1440):
        fit(page, width)
        counts["viewports"] += 1
    page.select_option("#year", "2025")
    require(page.locator("#cases table").count() == 0, "stale year results")
    page.select_option("#trucks", "1")
    page.select_option("#outage", "none")
    clocks(page, data, counts)
    follow_study(page, "dispatch", view)
    shift = page.evaluate("DispatchStudy.selected()")
    require(shift["id"] == original["key"] and shift["year"] == "2025" and shift["settings"]["fleet"] == 1
            and shift["settings"]["outage"] == "none", "lost dispatch controls")
    follow_study(page, "hourly", view)
    require(selected(page)["key"] == original["key"] and selected(page)["outage"] == "none"
            and selected(page)["year"] == "2025" and selected(page)["trucks"] == 1, "lost hourly link")
    page.click("#finder summary")
    page.fill("#query", "hh:1000046")
    page.click("#matches button")
    require(not selected(page)["available"] and page.is_hidden("#work") and page.is_visible("#unsupported")
            and "FWASTE-REF-253" in page.inner_text("#unsupported") and "inspect" in page.text_content("#reproduce"),
            "silently substituted Moreno Valley weather")
    page.reload()
    require(not selected(page)["available"] and page.is_hidden("#work"), "missing-case bookmark changed")
    for index, value in ((0,"0"*64), (1,"0"*64), (7,366), (8,24), (4,True), (2,"hh:9999999")):
        fields = src.debris.decode_json(unquote(saved.split("#",1)[1]), "hourly link")
        fields[index] = value
        page.goto(url+"#"+quote(json.dumps(fields, separators=(",",":"))))
        page.locator("#error").wait_for(state="visible")
        require(page.is_hidden("#studyBody") and "FWASTE-REF-531" in page.inner_text("#error"), "bad link accepted")
        counts["bad_links"] += 1
        if index == 0:
            page.goto(saved)
            page.locator('body[data-ready="true"]').wait_for(state="attached")
            require(page.is_hidden("#error") and selected(page)["hour"] == 22, "valid clock did not recover")
        page.goto("about:blank")
    page.goto(url)
    require(selected(page) == original, "clean reload did not recover the example")
    stress_controls(page, data, counts)
    calendar_controls(page, url, view, counts)
    require(selected(page) == original, "manual calendar leaked into the default case")
    whole_years(page, data, report, counts)
    return counts


def main():
    from playwright.sync_api import Error, sync_playwright
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--report-pin", required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    edition = atlas.verify(args.root, args.expect)
    folder = args.root.absolute()/"current"
    view = edition["views"]["hourly"]
    data = hourly.load(folder/"hourly.json", view["pin"], view["known_from"])
    report = src.debris.decode_json(payload.verified(args.report, args.report_pin, assets.LIMIT), "annual comparison")
    require(report["model"] == view["model"] == hourly_model.pin() and report["pin"] == view["pin"]
            and all(report[k] is v for k, v in hourly.CLAIMS.items()), "unrelated hourly report")
    errors = []
    try:
        with sync_playwright() as pw:
            with pw.chromium.launch(channel="chrome", headless=True,
                                    args=["--disable-background-networking", "--mute-audio"]) as browser:
                ctx = browser.new_context(offline=True, viewport=dict(width=1440, height=980))
                ctx.on("request", lambda r: errors.append(r) if not r.url.startswith("file:") else None)
                page = ctx.new_page()
                page.on("pageerror", lambda e: errors.append(e))
                detail = exercise(page, (folder/"hourly.html").as_uri(), data, view, report)
                page.wait_for_function("document.documentElement.dataset.selectionState==='matched'")
                require(not errors and page.is_hidden("#error"), "network request or hourly page error")
    except Error as exc:
        raise ValueError("offline hourly check failed "+str(exc)[:300]) from exc
    require(edition == atlas.verify(args.root, args.expect), "edition changed during hourly replay")
    result = dict(release=args.expect, study=view["pin"], model=view["model"], checks=detail,
                  decision_grade=False, export_authorized=False)
    assets.private(args.out, canonical(result))
    return result


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
