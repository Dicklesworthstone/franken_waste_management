"""Exercise the offline controls, saved links, actual bookings and origin-by-origin fleet comparisons."""

import sys
from hashlib import sha256
from pathlib import Path
from urllib.parse import unquote

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import capacity_parity as parity
import intake_fleets
import intake_flow
import intake_shifts
import intake_timing
import truck_ledger as ledger
from us_assets import canonical, require, src

GATE = "1007693"


def get(page, expr):
    return src.debris.decode_json(page.evaluate("JSON.stringify(" + expr + ")").encode(), "browser day book")


def verify(page, data, ids=ledger.HOME, ignored=(), settings=None, **opts):
    plan = intake_flow.compare(data, ids, excluded=ignored, **(settings or {}))
    parity.equal(get(page, "IntakeStudy.selected()"), plan, "truck assignment")
    record = get(page, "IntakeStudy.book()")
    parity.equal(record, intake_shifts.schedule(plan, **opts), "shift " + str(ids) + " " + str(opts))
    require(page.locator("#loadTally tbody tr").count() == len(record["lanes"]), "lost a displayed route")
    return record


def timing(page, data, full, text, resize, role):
    plan = intake_flow.compare(data, ledger.HOME)
    page.click("#seeTiming")
    require(page.input_value("#timingGate") == GATE, "busiest assigned gate")
    ids = ["1002134", "1004692", "1007682", GATE, "1010207"] if full else [GATE]
    h = sha256()
    for gate in ids:
        page.select_option("#timingGate", gate)
        require(
            page.is_hidden("#timingOut") and page.evaluate("IntakeStudy.timing()===null"), "stale date result"
        )
        page.click("#timingRun")
        page.locator("#timingOut").wait_for(state="visible", timeout=150000)
        result = get(page, "IntakeStudy.timing()")
        parity.equal(result, intake_timing.compare(plan, gate), "closure calendar " + gate)
        h.update(canonical(result))
    if full:
        page.select_option("#timingGate", GATE)
        page.click("#timingRun")
        page.locator("#timingOut").wait_for(state="visible", timeout=150000)
    text(page, "#timingNote", "Day 4", "62 trips", "898,263 kg")
    text(page, "#timingRules", "58,660,732", "57,431,672", "62,868,302")
    page.click("#timingBest")
    text(page, "#timingNote", "Day 30", "weaker original booking order")
    text(page, "#timingChoices", "+506,000")
    page.select_option("#timingRule", "quick")
    text(page, "#timingNote", "Day 1")
    page.select_option("#timingRule", "far")
    page.click("#timingBest")
    text(page, "#timingNote", "Day 29")
    page.select_option("#timingRule", "oldest")
    page.click("#timingWorst")
    page.locator("#timingRows").evaluate("el=>el.parentElement.open=true")
    require(page.locator("#timingRows tbody tr").count() == 26, "missing dates")
    widths = resize(page, role)
    page.locator("#timingChoices button").nth(1).click()
    verify(page, data, day=4, closed=GATE, lost_day=4, response="cancel")
    text(page, "#moved", "57,296,732")
    require(page.locator("#cancellations tbody tr").count() == 62, "omitted cancellations")
    page.select_option("#t-response", "rebook")
    verify(page, data, day=4, closed=GATE, lost_day=4)
    text(page, "#moved", "56,398,469")
    page.select_option("#t-trucks", "32")
    require(page.is_hidden("#timingOut") and page.evaluate("IntakeStudy.timing()===null"), "old date comparison")
    return {"timing_widths": widths, "timing_sha256": h.hexdigest(), "timing_cases": len(ids) * 26 * 3}


def exercise(page, data, role, full, text, resize, ready, reject):
    page.click("#toTrucks")
    base = verify(page, data)
    text(page, "#moved", "58,660,732")
    text(page, "#truckHeadline", "101,581,989 kg assigned", "42,921,257", "52,246,954", "95,168,211")
    text(page, "#truckBounds", "25,378,323", "2,681", "58,232")
    text(page, "#yardSummary", "11,719,394", "33,308,220")
    page.click("#seeHolding")
    page.locator("#yardLimits button").last.click()
    require(page.input_value("#t-day") == "19", "holding space link")
    page.focus("#t-day")
    page.keyboard.press("Home")
    page.keyboard.press("ArrowRight")
    verify(page, data, day=2)
    page.click("#yesterday")
    page.click("#toTrips")
    text(page, "#journey", "A1", "22,000", "14 min", "01:16")
    page.locator('#gantt [aria-pressed="true"]').focus()
    page.keyboard.press("ArrowRight")
    require(page.input_value("#trip") == "1", "arrow did not select the second booking at A")
    text(page, "#journey", "A2", "22,000")
    page.click("#zoomTrips")
    require(page.get_attribute("#zoomTrips", "aria-pressed") == "true", "failed to zoom")
    page.click("#zoomTrips")
    page.select_option("#resource", GATE)
    text(page, "#journey", "El Sobrante", "Bay")
    page.click("#bookingLedger summary")
    require(page.locator("#tripList tbody tr").count() == len(base["detail"]["trips"]) == 100, "missing trip")
    page.locator("#tripList button").first.click()
    require(page.input_value("#resource") == "0" and page.input_value("#trip") == "0", "ledger lost selection")
    page.locator("#yardLog summary").click()
    require(page.locator("#yardDays tbody tr").count() == 60, "missing yard day")
    widths = resize(page, role)
    page.focus("#t-day")
    for _ in range(6):
        page.keyboard.press("ArrowRight")
    text(page, "#dayLabel", "Day 7", "Off")
    require(page.is_disabled("#trip") and page.is_hidden("#journey"), "old truck after day off")
    page.click("#tryClosure")
    verify(page, data, day=8, closed=GATE, lost_day=8)
    page.click("#shiftReset")
    checks = timing(page, data, full, text, resize, role)
    page.select_option("#t-hold", "16")
    page.select_option("#t-response", "cancel")
    page.select_option("#t-lost", "5")
    check = {"day": 5, "closed": GATE, "lost_day": 5, "hold": 16, "trucks": 32, "response": "cancel"}
    verify(page, data, **check)
    address = page.url
    page.reload()
    ready(page, role)
    verify(page, data, **check)
    require(page.url == address, "replaced stored truck assumptions")
    encoded = unquote(address).split("/intake/")[-1]
    invalid = [
        encoded.replace("~16~cancel", "~32~cancel"),
        encoded.replace("~5~" + GATE + "~5~", "~5~" + GATE + "~7~"),
        encoded.replace("~cancel", "~ignore"),
        encoded.replace("~32,22", "~032,22"),
    ]
    checks["truck_refusals"] = 0
    for case in invalid:
        require(case != encoded, "unchanged negative test")
        checks["truck_refusals"] += reject(page, "intake", role, case)
    verify(page, data, **check)
    page.select_option("#t-weekday", "Wed")
    text(page, "#controlFeedback", "day off")
    require(page.is_disabled("#t-response") and page.input_value("#t-closed") == "", "retained invalid closure")
    page.select_option("#t-trucks", "4")
    text(page, "#controlFeedback", "Rebooking all")
    require(page.input_value("#t-hold") == "0", "retained invalid commitment")
    custom = {
        "payload_t": 18,
        "loaders": 1,
        "bays": 4,
        "hours": 8,
        "load_min": 25,
        "unload_min": 40,
        "speed": 35,
        "detour": 160,
        "week": 7,
        "strategy": "far",
    }
    for k, v in custom.items():
        page.select_option("#t-" + k, str(v))
    verify(page, data, trucks=4, weekday="Wed", day=5, **custom)
    page.click("#changePlan")
    page.click("#toggle-1007682")
    page.select_option("#priority", "second")
    page.click("#trucksTab")
    verify(page, data, ignored=["1007682"], settings={"priority": "second"})
    page.click("#changePlan")
    page.click("#isolated")
    page.click("#toTrucks")
    verify(page, data, ledger.ISLAND)
    require(
        page.is_disabled("#t-closed") and page.is_disabled("#timingRun") and page.is_disabled("#trip"),
        "controls offered an absent gate",
    )
    text(page, "#truckHeadline", "No trips to schedule")
    page.click("#colorado")
    verify(page, data, ledger.CO, trucks=32)
    text(page, "#fleetFinding", "3,146,000", "567,267")
    page.locator("#scenarioTable button").last.click()
    verify(page, data, ledger.CO, trucks=32, hold=16)
    page.click("#texasPair")
    verify(page, data, ledger.TX, trucks=32, hold=16)
    text(page, "#fleetFinding", "2,993,733 kg less")
    checks["truck_widths"] = widths
    checks.update(national(page, data, role, text, resize))
    page.click("#changePlan")
    page.click("#example")
    return checks


def national(page, data, role, text, resize):
    page.click("#toFleet")
    page.locator("#fleetResults").wait_for(state="visible", timeout=200000)
    text(page, "#fleetTotals", "15 / 830", "170", "916 singles", "830 pairs")
    actual = get(page, "IntakeStudy.fleets()")
    expected = intake_fleets.sweep(data)
    parity.equal(actual, expected, "all 5,238 simulated fleets")
    text(page, "#fleetCount", "of 15")
    widths = resize(page, role)
    page.click("#fleetNext")
    text(page, "#fleetCount", "9 – 15")
    page.click("#fleetBack")
    page.select_option("#fleetFilter", "gain")
    text(page, "#fleetCount", "of 12")
    page.select_option("#fleetGroup", "1")
    text(page, "#fleetCount", "of 916")
    page.select_option("#fleetGroup", "2")
    text(page, "#fleetCount", "of 830")
    page.select_option("#fleetFilter", "help")
    text(page, "#fleetCount", "of 29")
    page.select_option("#fleetFilter", "trade")
    text(page, "#fleetCount", "of 142")
    page.fill("#fleetFind", "1003911 1006044")
    text(page, "#fleetCount", "No matches")
    page.select_option("#fleetFilter", "loss")
    text(page, "#fleetCount", "of 1")
    page.locator("#fleetRows button").nth(2).click()
    verify(page, data, ledger.CO, trucks=32, hold=16)
    return {
        "fleet_widths": widths,
        "fleet_rows_sha256": ledger.digest(actual["rows"]),
        "fleet_sha256": sha256(canonical(actual)).hexdigest(),
        "national_schedules": len(actual["rows"]) * 3,
    }
