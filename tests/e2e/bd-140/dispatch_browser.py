"""Exercise saved shifts, busy days, filtered cohorts, keyboard tickets and all ledger fields in offline Chrome."""
from collections import Counter
import json
from pathlib import Path
import sys
from urllib.parse import quote, unquote

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch_offline as offline
from dispatch import require
import dispatch_book
import dispatch_fleet as fleet
import dispatch_review as review


def selected(page):
    return page.evaluate("DispatchStudy.selected()")


def compare(page, data, counts):
    s = selected(page)
    key, y, p = s["id"], s["year"], s["settings"]
    py = fleet.run(data, key, y, p, trace=True, compare=True)
    sent = page.evaluate("items=>JSON.stringify(DispatchStudy.run(...items))", [key, y, p])
    offline.same(py, json.loads(sent), counts, key+"."+y)
    counts["scenarios"] += 1
    js = page.evaluate("DispatchStudy.inspect().book")
    checked = dispatch_book.check(py)
    variant = "interrupted" if py["settings"]["start"] <= s["day"] < py["settings"]["start"]+p["days"] else "normal"
    require(page.evaluate("DispatchStudy.ceiling()") == checked["ceiling"][variant], "incorrect physical ceiling")
    for name, bound in checked["bounds"].items():
        if bound["required"]:
            require(js[name] == dict(bound, pool=""), "fixed booking requirement differs for "+name)
        else:
            require(name not in js, "empty book unexpectedly used "+name)
    proof = json.loads(page.text_content("#proof"))
    require(proof["settings"] == py["settings"] and proof["model"] == fleet.model_pin()
            and page.locator("#locations .location").count() == 3, "control state or location missing")
    calendar = py["operation"]["sites"][0]["rows"]
    require(len(calendar) == int(page.locator("#cursor").get_attribute("max"))+1, "wrong calendar")
    return py


def fits(page):
    require(page.evaluate("document.documentElement.scrollWidth<=innerWidth"), "page overflow")


def choose(page, key):
    if not page.is_visible("#finder"):
        page.click("#browse")
    page.select_option("#support", "ready")
    page.fill("#find", key)
    page.locator(f'[data-key="{key}"]').click()
    require(selected(page)["id"] == key, "finder did not select the anchor")


def links(page, view):
    saved = selected(page)
    url = page.url
    loc = json.loads(unquote(url.split("#")[1]))
    require(loc[:2] == [view["pin"], view["model"]] and page.eval_on_selector("#share", "a=>a.href") == url,
            "link missing study or model")
    page.reload()
    page.wait_for_function("document.body.dataset.ready==='true'")
    require(saved == selected(page), "saved shift changed on reload")
    # A fresh tab on each invalid locator prevents a failed lookup reusing the previous result.
    invalid = ["%Z8", "[]"]
    for index, value in ((0, "0"*64), (1, "1"*64), (2, "hh:missing"), (3, 2025),
                         (4, {"fleet": True}), (4, {"outage": "all"}), (4, {"unknown": 1}),
                         (4, {"days": 2, "start": 365}), (5, "invalid"), (6, 366)):
        changed = loc.copy()
        changed[index] = value
        invalid.append(quote(json.dumps(changed, separators=(",", ":"))))
    for fragment in invalid:
        tab = page.context.new_page()
        tab.goto(url.split("#")[0]+"#"+fragment)
        tab.wait_for_selector("#error:visible", timeout=12000)
        require("FWASTE-REF-531" in tab.text_content("#error") and tab.is_hidden("#studyBody")
                and not tab.evaluate("Boolean(document.body.dataset.ready)"), "stale or invalid shift reopened")
        tab.close()
    return len(invalid)


def browse(page, data):
    before = selected(page)
    summary = data["summary"]
    page.click("#browse")
    year = summary["years"][before["year"]]
    for kind, total in dict(ready=summary["groups"], common=summary["common"], thermal=year["temperature"],
                            second=year["alternate"], shared=year["shared"], all=summary["anchors"],
                            omitted=summary["anchors"]-summary["groups"]).items():
        page.select_option("#support", kind)
        require(page.text_content("#count").endswith(f"of {total:,}"), "incorrect coverage "+kind)
    page.locator("#list button").first.click()
    require("cannot anchor" in page.text_content("#unavailable") and before == selected(page),
            "excluded record replaced the case")
    page.fill("#find", "absent-record-zz")
    require(page.is_visible("#unavailable") and page.locator("#list button").count() == 0, "empty search")
    page.fill("#find", "")
    page.select_option("#support", "ready")
    page.select_option("#region", "CA")
    require(page.locator("#list button").count() > 0, "missing state choices")
    page.select_option("#region", "")
    page.click("#next")
    require(page.text_content("#count").startswith("25"), "pagination")
    page.click("#prev")
    page.click("#browse")


def replay_settings(page, data, counts):
    page.select_option("#year", "2024")
    page.click("#configure")
    page.select_option("#set-start", "365")
    page.click("#apply")
    require("not applied" in page.inner_text("#feedback") and selected(page)["settings"]["start"] == -1,
            "cross-year interruption accepted")
    page.fill("#set-days", "1")
    page.click("#apply")
    page.click("#stormStart")
    require(page.input_value("#calendar") == "2024-12-31" and page.is_disabled("#ahead"), "leap day count")
    page.select_option("#year", "2025")
    require(page.input_value("#year") == "2024" and "not applied" in page.inner_text("#feedback"),
            "switched years with an invalid day")
    page.click("#cancel")
    page.click("#reset")
    page.select_option("#year", "2025")
    for mode, field in (("second", "rain"), ("thermal", "temp")):
        def has(k):
            members = data["groups"][k]["members"]
            return all(len(data["records"][i][field].get("2025", [])) >= 2 for i in members)
        for possible in (False, True):
            key = next(k for k in sorted(data["groups"]) if has(k) == possible)
            choose(page, key)
            page.click("#configure")
            if mode == "thermal":
                page.check("#set-thermal")
            else:
                page.select_option("#set-gauge", mode)
            page.click("#apply")
            if possible:
                compare(page, data, counts)
            else:
                require("not applied" in page.inner_text("#feedback")
                        and selected(page)["settings"] == fleet.DEFAULT, "unsupported weather used")
                page.click("#cancel")
            page.click("#reset")
    page.click("#example")
    page.click("#yard")
    compare(page, data, counts)
    page.click("#reserve")
    page.select_option("#policy", "oldest")
    page.click("#configure")
    page.select_option("#set-booking", "reserve")
    page.select_option("#set-outage", "pump")
    page.select_option("#set-interruption", "truck")
    for field, n in dict(shift=13, days=17, tank=170, trigger=32, unload=67, speed=38).items():
        page.fill("#set-"+field, str(n))
    page.click("#apply")
    page.select_option("#loads", "5")
    page.select_option("#bays", "2")
    page.select_option("#versus", "open")
    compare(page, data, counts)
    page.click("#configure")
    page.fill("#set-pump", "0")
    page.click("#apply")
    case = compare(page, data, counts)
    require(not case["operation"]["tickets"], "dry tank sent a truck")
    page.click("#example")


def region(page, data):
    page.click("#compareAll")
    page.click("#scan")
    page.click("#stopScan")
    require("Stopped" in page.inner_text("#batchStatus") and page.is_hidden("#chartResults")
            and not page.evaluate("DispatchStudy.regionResults().length"), "partial totals retained")
    page.click("#scan")
    page.wait_for_selector("#chartResults:visible", timeout=240000)
    rows = page.evaluate("DispatchStudy.regionResults()")
    require(sorted(r["id"] for r in rows) == sorted(data["groups"]), "wrong scan population")
    inputs = {r["id"]: {"2025": dict(gauges=r["stations"])} for r in rows}
    for mode, population in review.subsamples(data, inputs, "2025").items():
        page.select_option("#overlap", mode)
        members = [r for r in rows if r["id"] in population]
        signs = [sum(test(r["change"]) for r in members)
                 for test in (lambda n: n < 0, lambda n: n == 0, lambda n: n > 0)]
        require([int(s) for s in page.locator("#batchFigures strong").all_text_contents()] == signs
                and f"of {len(population)} groups" in page.text_content("#changeCount"),
                "incorrect overlap choice "+mode)
    page.select_option("#overlap", "all")
    states = dict(worse=lambda r: r["change"] > 0, better=lambda r: r["change"] < 0,
                  masked=lambda r: r["change"] < 0 < max(r["pointChanges"]),
                  mixed=lambda r: min(r["pointChanges"]) < 0 < max(r["pointChanges"]),
                  tie=lambda r: not r["change"], solved=lambda r: r["from"] > 0 == r["to"],
                  lost=lambda r: r["to"] > 0 == r["from"])
    for k, predicate in states.items():
        page.select_option("#changeFilter", k)
        actual = page.text_content("#changeCount")
        sample = [r for r in rows if predicate(r)]
        desc = f"of {len(sample):,} groups · {len({r['key'] for r in sample}):,} distinct triples"
        require((desc in actual) if sample else ("No groups" in actual), "wrong regional filter for "+k)
    page.select_option("#changeFilter", "worse")
    page.set_viewport_size(dict(width=320, height=820))
    fits(page)
    page.set_viewport_size(dict(width=1440, height=930))
    page.click("#newer")
    page.click("#older")
    page.select_option("#changeState", "CA")
    chosen = page.locator("#differences [data-anchor]").first
    key = chosen.get_attribute("data-anchor")
    chosen.click()
    case = fleet.run(data, key, "2025", {}, compare=True)
    a, b = case["operation"]["sites"], case["comparisons"]["extra_truck"]["by_site"]
    expected = [int(other*1000+.5)-int(site["deficit"]*1000+.5) for site, other in zip(a, b, strict=True)]
    require(next(r["pointChanges"] for r in rows if r["id"] == key) == expected, "wrong point changes")
    require([int(round(float(text.replace(",", ""))*1000))
             for text in page.locator("#pointEffects tbody strong").all_text_contents()] == expected,
            "point changes differ from the group list")
    require(selected(page)["id"] == key and data["records"][key]["state"] == "CA"
            and len(rows) == page.evaluate("DispatchStudy.regionResults().length"), "regional drill-down failed")
    page.select_option("#policy", "nearest")
    require(page.is_hidden("#chartResults") and not page.evaluate("DispatchStudy.regionResults().length"),
            "results from a different policy remained active")
    return len(rows)


def exercise(page, view, data, _):
    counts = Counter()
    first = compare(page, data, counts)
    require(first["anchor"] == "hh:1000046" and page.input_value("#calendar") == "2025-02-16"
            and "17:00" in page.text_content("#atQuota") and "12:00" in page.text_content("#atQuota")
            and page.locator("#lanes [data-ticket]").count() == 12, "worked case changed")
    page.locator("#lanes [data-ticket]").last.press("Enter")
    require("Loaded 12:00" in page.text_content("#ticket"), "keyboard ticket")
    page.click("#delayCaption")
    require(page.locator("#waitList tbody tr").count() > 0, "missing delay book")
    page.locator("#dispatchDay details:has(#dayCap) summary").click()
    require(page.locator("#dayCap b").all_text_contents() == ["6", "6"], "wrong trip ceilings")
    page.click("#stormStart")
    require(page.input_value("#calendar") == "2025-02-13", "wrong storm day")
    page.click("#ahead")
    page.click("#back")
    page.locator("#cursor").press("Home")
    require(page.is_disabled("#back"), "first day")
    page.locator("#cursor").press("End")
    require(page.is_disabled("#ahead"), "last day")
    page.click("#split")
    page.click('[data-case="dedicated"]')
    require(selected(page)["versus"] == "dedicated" and "per yard" in page.inner_text("#capacity"),
            "dedicated policy not selected")
    page.select_option("#versus", "extra_truck")
    widths = [1440, 960, 768, 620, 390, 320]
    for width in widths:
        page.set_viewport_size(dict(width=width, height=920))
        fits(page)
    browse(page, data)
    fits(page)
    page.set_viewport_size(dict(width=1440, height=960))
    replay_settings(page, data, counts)
    groups = region(page, data)
    page.select_option("#year", "2024")
    page.click("#ahead" if not page.is_disabled("#ahead") else "#back")
    invalid = links(page, view)
    compare(page, data, counts)
    return dict(values=counts, widths=widths, regional=groups, invalid=invalid)


if __name__ == "__main__":
    offline.main(__doc__, exercise)
