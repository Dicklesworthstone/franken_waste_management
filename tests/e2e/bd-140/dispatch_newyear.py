"""Check a calendar-spanning replay against every recorded case and inspect the actual two-year controls."""
from collections import Counter
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch_offline as offline
import dispatch_browser as ui
import dispatch_continuity_review as review
from dispatch import require
from dispatch_continuity import method, supported


def draw(page, mode, event, fleet, expected, counts):
    name = "one" if fleet == 1 else "two"
    for control, value in (("spanWeather", mode), ("spanEvent", event), ("spanFleet", str(fleet))):
        if page.input_value("#"+control) != value:
            page.select_option("#"+control, value)
    page.locator("#spanResult").wait_for(state="visible", timeout=60000)
    result = page.evaluate("DispatchStudy.newYear()")
    require((result["mode"], result["event"], result["fleet"]) == (mode, event, fleet), "unapplied calendar choice")
    offline.same(expected[mode][event][name], result["row"], counts)
    require(" --mode "+mode+" --expect-method "+method() in page.text_content("#spanCommand")
            and page.locator("#spanOpening tbody tr").count() == 3
            and page.locator("#spanMonths tbody tr").count() == 12
            and page.locator("#spanShift tbody tr").count() == 6, "incomplete schedule or balances")
    labels = ["Opening water, m³", "Incoming, m³", "Excluded, m³", "Surface, m³", "Treated, m³", "Hauled, m³",
              "Unmet, m³", "Closing water, m³", "Opening tracer, kg", "Incoming, kg", "Treated, kg", "Hauled, kg",
              "Unmet, kg", "Closing tracer, kg", "Trips", "December calls served", "Trip minutes", "Bay wait, min"]
    require(page.locator("#spanBalance tbody td:first-child").all_text_contents() == labels, "wrong balance rows")
    for column, calendar in enumerate(["reset", "continued"], 2):
        values = page.locator(f"#spanBalance tbody td:nth-child({column})").all_text_contents()
        calculated = expected[mode][event][name][calendar]
        require([int(s.replace(",", "")) for s in values[-4:]] ==
                [calculated[k] for k in ("trips", "prior_calls", "duty_min", "queue_min")],
                "displayed trips or trip minutes differ from the book")
    for kind, buttons in (("pickups", ("spanFirst", "spanLast")), ("unmet", ("spanLoss", "spanEnd"))):
        for edge, button in zip(("first", "last"), buttons, strict=True):
            d = result["row"]["changes"][kind][edge]
            require(page.is_disabled("#"+button) == (d is None), "wrong day navigation")
            if d is not None:
                page.click("#"+button)
                require(int(page.input_value("#spanRange")) == d, "wrong date on the timeline")
    return result


def interact(page, data, rows):
    counts = Counter()
    key = "hh:1000046"
    starting = ui.selected(page)
    require(starting["id"] == key and key in rows and "snow" in rows[key], "the worked anchor lacks coverage")
    page.locator("#newYear>summary").click()
    first = draw(page, "liquid", "normal", 1, rows[key], counts)
    require(first["id"] == key and " --id "+key+" " in page.text_content("#spanCommand"), "wrong group command")
    page.locator("#spanRange").press("Home")
    require(page.text_content("#spanDate") == "Jan 1, 2025", "wrong first calendar day")
    page.locator("#spanRange").press("End")
    require(page.text_content("#spanDate") == "Dec 31, 2025", "wrong last calendar day")
    page.locator("#stockLines").click()
    require(178 <= int(page.input_value("#spanRange")) <= 186, "plot hit testing")
    page.locator("#spanRange").press("ArrowLeft")
    draw(page, "snow", "interrupted", 2, rows[key], counts)
    require(starting == ui.selected(page), "calendar comparison affected the shift book")
    page.locator("#newYear details:has(#spanBalance) summary").click()
    page.locator("#newYear details:has(#spanCommand) summary").click()
    widths = [320, 390, 620, 744, 1024, 1440]
    for width in widths:
        page.set_viewport_size({"width": width, "height": 945})
        ui.fits(page)
        require(page.is_visible("#spanShift") and page.is_visible("#spanOpening")
                and page.is_visible("#spanBalance"), "hidden continuity content")
    key = next(k for k in sorted(rows) if "snow" not in rows[k])
    ui.choose(page, key)
    page.locator("#spanStatus").filter(has_text="No common thermometer").wait_for()
    require(page.is_hidden("#spanResult") and page.evaluate("DispatchStudy.newYear()") is None,
            "previous thermal results persisted")
    draw(page, "liquid", "interrupted", 1, rows[key], counts)
    missing = next(k for k in sorted(data["groups"]) if not supported(data, k))
    ui.choose(page, missing)
    page.locator("#spanStatus").filter(has_text="no retained rain station").wait_for()
    require(page.is_hidden("#spanResult") and not page.text_content("#spanCommand")
            and page.evaluate("DispatchStudy.newYear()") is None, "stale unmatched group results")
    page.click("#example")
    draw(page, "liquid", "interrupted", 1, rows["hh:1000046"], counts)
    page.locator("#newYear>summary").click()
    page.locator("#spanResult[hidden]").wait_for(state="attached")
    require(page.evaluate("DispatchStudy.newYear()") is None, "comparison left open after dismissal")
    return dict(widths=widths, **counts)


def audit(page, view, data, args):
    rows = review.checked(data, view["pin"], args.calendars, args.calendars_pin)
    require(json.loads(page.text_content("#proof"))["continuity"] == method(), "different study implementation")
    counts = Counter()
    controls = interact(page, data, rows)
    keys = sorted(rows)
    for i in range(0, len(keys), 8):
        sample = {k: list(rows[k]) for k in keys[i:i+8]}
        got = page.evaluate("""sample => Object.fromEntries(Object.entries(sample).map(([key,modes])=>
            [key,Object.fromEntries(modes.map(m=>[m,DispatchStudy.carryover(key,m)]))]))""", sample)
        offline.same({k: rows[k] for k in sample}, got, counts, "calendars")
        for modes in got.values():
            counts["calendars"] += 12*len(modes)
            counts.update(modes.keys())
        if i % 80 == 0:
            print(i+len(sample), "of", len(keys), "calendar pairs", file=sys.stderr, flush=True)
    return dict(controls=controls, cohorts=dict(counts), sha256=args.calendars_pin, method=method())


if __name__ == "__main__":
    offline.main(__doc__, audit, review.add_files)
