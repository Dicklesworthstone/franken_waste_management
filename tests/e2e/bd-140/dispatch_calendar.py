"""Pair all possible four-day starts with two whole-year browser replays and reopen selected plans."""
from collections import Counter
from datetime import date, timedelta
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch_offline as offline
import dispatch_timing as timing
from dispatch import YEARS, assets, canonical, require, payload, src


def replay(page, view, year, path, sha):
    raw = payload.verified(path, sha, assets.LIMIT)
    data = src.debris.decode_json(raw, "calendar experiment")
    require(canonical(data) == raw and data["study"] == view["pin"] and data["method"] == timing.method()
            and data["model"] == view["model"] and data["year"] == year and data["comparison"] == "extra_truck"
            and data["anchor"] == "hh:1000046" and data["settings"] == timing.fleet.DEFAULT
            and data["annual_reset"] is True
            and data["probability_model"] is data["decision_grade"] is data["export_authorized"] is data["calibrated"]
            is False, "different calendar experiment")
    rows = data["results"]
    start = date(int(year), 1, 1)
    expected = (date(int(year), 12, 31)-start).days+2-data["settings"]["days"]
    require(len(rows) == expected and all(r["start"] == str(start+timedelta(days=i)) for i, r in enumerate(rows))
            and data["summary"] == timing.summary(rows), "missing or changed dates")
    page.click("#example")
    page.select_option("#year", year)
    if not page.locator("#timing").evaluate("d=>d.open"):
        page.click("#timing summary")
    require(page.evaluate("DispatchStudy.calendarResults()===null"), "retained prior results")
    page.click("#testDates")
    page.click("#stopDates")
    require("Stopped" in page.text_content("#windowStatus") and page.is_hidden("#calendarResults")
            and page.evaluate("DispatchStudy.calendarResults()===null"), "retained partial results")
    page.click("#testDates")
    page.wait_for_selector("#calendarResults:visible", timeout=240000)
    result = json.loads(page.evaluate("JSON.stringify(DispatchStudy.calendarResults())"))
    counts = Counter()
    offline.same(dict(results=rows, summary=data["summary"]), result, counts, "calendar."+year)
    require(page.input_value("#windowCursor") == str(data["wettest"]) == str(data["selected"])
            and data["method"] in page.text_content("#timeCommand"), "unclear date or method")
    page.set_viewport_size(dict(width=320, height=870))
    require(page.evaluate("document.documentElement.scrollWidth<=innerWidth")
            and page.locator("#localStarts [data-start]").count() == 7, "missing narrow date detail")
    tomorrow = data["selected"]+1
    page.click(f'#localStarts [data-start="{tomorrow}"]')
    require(int(page.input_value("#windowCursor")) == tomorrow and
            page.locator("#localStarts [aria-pressed=true]").get_attribute("data-start") == str(tomorrow),
            "adjacent date control changed the wrong plan")
    page.set_viewport_size(dict(width=1440, height=960))
    for button, field in (("windowMax","high_change"), ("windowMin","low_change"), ("windowPeak","peak_base")):
        page.click("#"+button)
        require(int(page.input_value("#windowCursor")) == data["summary"][field], "wrong timing jump")
    page.locator("#windowCursor").press("End")
    require(page.input_value("#windowCursor") == str(expected-1), "last start missing")
    page.click("#windowOpen")
    s = page.evaluate("DispatchStudy.selected()")
    require(s["day"] == s["settings"]["start"] == expected-1 and page.input_value("#calendar") == rows[-1]["start"]
            and page.evaluate("DispatchStudy.calendarResults().results.length") == expected, "fixed date lost on replay")
    page.click("#windowWet")
    page.click("#windowOpen")
    require(page.evaluate("DispatchStudy.selected().settings.start") == data["wettest"], "different wettest date")
    page.select_option("#versus", "no_outage")
    require(page.is_hidden("#calendarResults") and page.evaluate("DispatchStudy.calendarResults()===null"),
            "old sensitivity shown under new comparison")
    return dict(values=counts, starts=expected, sha256=sha)


def exercise(page, view, _, args):
    checked = {}
    for year in YEARS:
        checked[year] = replay(page, view, year, getattr(args, "year"+year), getattr(args, "year"+year+"_pin"))
    page.click("#example")
    page.click("#configure")
    page.select_option("#set-outage", "none")
    page.click("#apply")
    require(page.is_disabled("#testDates") and page.is_hidden("#calendarResults"),
            "moved an absent interruption")
    return checked


def add_files(parser):
    for y in YEARS:
        parser.add_argument("--year"+y, required=True, type=Path)
        parser.add_argument("--year"+y+"-pin", required=True)


if __name__ == "__main__":
    offline.main(__doc__, exercise, add_files)
