"""Compare the installed precipitation dashboard with the Python water ledger, offline."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release
from atlas_release import payload, require, weather


def audit_year(page):
    """Exercise every distinct retained complete series once, including second choices."""
    return page.evaluate("""() => {
      const totals = {series:0, days:0, outage_increase:0, timing_increase:0};
      for(const [k, g] of Object.entries(db.gauges)){
        const s=g.years[year()];
        if(!s || !full(s))continue;
        const raw=values(k), start=Math.min(raw.length-3, raw.indexOf(Math.max(...raw)));
        const base=calculate(raw,0,0,false), test=calculate(raw,start,3,false), flat=calculate(raw,0,0,true);
        const amount=raw.reduce((a,n)=>a+Math.max(0,n),0)/10;
        if([base,test,flat].some(r=>Math.abs(r.rain-amount)>1e-6||r.peak>10||r.needed<r.peak-1e-7||
             ((r.needed>10+1e-7)!==(r.excess>1e-7)))||
           base.excess>test.excess+1e-7||base.needed>test.needed+1e-7)
          throw Error('Invalid annual ledger for '+k+' '+year());
        totals.series++;totals.days+=raw.length;
        if(test.excess>base.excess+1e-7)totals.outage_increase++;
        if(base.excess>flat.excess+1e-7)totals.timing_increase++;
      }
      return totals;
    }""")


def exercise(page, receipt, exhaustive):
    page.set_default_timeout(15000)
    url = Path(receipt["entry"]).absolute().as_uri()
    page.goto(url)
    page.click('a[href="weather.html"]')
    page.locator("#title").filter(has_text="BOURNE LANDFILL").wait_for()
    require(page.inner_text("#stamp").upper().startswith(receipt["edition"]+" ·")
            and "US1MABA0111" in page.inner_text("#status")
            and "1.94 km" in page.inner_text("#status") and "117.6 mm" in page.inner_text("#peak")
            and page.inner_text("#peakDate") == "2025-05-23", "wrong release, gauge fallback or peak")

    def check(station, year, share, capacity, pump, start, days):
        require(page.input_value("#station") == station and page.input_value("#year") == str(year),
                "wrong station or year")
        data = page.evaluate("series($('station').value).daily")
        seq = weather.unpack(data, year)
        actual = page.evaluate("result")
        expected = weather.balance(seq, share, capacity, pump, start, days)
        for key in ("rain", "peak", "pumped", "held", "end", "excess", "runoff", "needed"):
            require(abs(actual[key]-expected[key]) < 1e-7, "wrong annual "+key)
        previous = 0
        for row, day in zip(expected["rows"], actual["rows"], strict=True):
            require(abs(day["tank"]-row[2]) < 1e-7 and abs(day["over"]-(row[3]-previous)) < 1e-7,
                    "daily storage or unhandled water changed")
            previous = row[3]

    check("USC00192451", 2025, 55, 10, 3, 142, 3)
    audit = {}
    if exhaustive:
        for year in ("2024", "2025"):
            page.select_option("#year", year)
            audit[year] = audit_year(page)
            require(audit[year]["series"] > 0, "no complete gauges tested")
    cases = page.locator("#cases tr").all_inner_texts()
    require(len(cases) == 4 and "581.25" in cases[0] and "72.52" in cases[1]
            and "81.39" in cases[2] and "68.02" in cases[3] and "24,179" in page.inner_text("#volume"),
            "lost timing, outage, polygon scaling or second gauge")
    page.select_option("#share", "85")
    page.fill("#cap", "40")
    page.fill("#pump", "1.5")
    page.select_option("#length", "7")
    page.fill("#start", "2025-10-12")
    page.press("#start", "Tab")
    check("USC00192451", 2025, 85, 40, 1.5, 284, 7)
    page.fill("#day", "142")
    page.click("#replay")
    page.wait_for_selector("#model[data-vertices]")
    require(page.input_value("#share") == "85" and page.input_value("#stormDate") == "2025-05-23"
            and page.input_value("#gauge") == "2025/USC00192451" and page.input_value("#time") == "48"
            and page.inner_text("#rain") == "34,935.1 m³" and "117.6 mm" in page.inner_text("#forcingText")
            and "m³" in page.inner_text("#allocation"), "wrong 3D replay")
    page.fill("#stormDate", "2025-10-10")
    page.press("#stormDate", "Tab")
    require(page.inner_text("#rain") == "0.0 m³", "dry day retained the wet pulse")
    page.select_option("#gauge", "")
    require(page.input_value("#time") == "12" and page.inner_text("#rain") == "14,853.4 m³", "storm reset failed")
    page.click("#weather")
    page.wait_for_selector("#chart")
    page.select_option("#station", "US1MABA0111")
    require(page.is_hidden("#compare") and page.is_hidden("#settings") and page.is_hidden("#replay")
            and "171 missing" in page.inner_text("#flags") and "Incomplete year" in page.inner_text("#message"),
            "incomplete station produced a simulation")
    page.select_option("#year", "2024")
    page.fill("#day", "59")
    require("2024-02-29" in page.inner_text("#readout"), "leap day shifted")
    page.select_option("#length", "0")
    check("USC00192372", 2024, 55, 10, 3, 0, 0)
    page.set_viewport_size(dict(width=390, height=844))
    page.select_option("#filter", "area")
    page.select_option("#sort", "week")
    require("593" in page.inner_text("#matches") and "mm" in page.locator("#sites option").first.inner_text()
            and page.evaluate("document.documentElement.scrollWidth<=innerWidth"), "mobile layout or ranking")
    page.select_option("#year", "2025")
    require("619" in page.inner_text("#matches"), "wrong 2025 scaled coverage")
    page.select_option("#filter", "all")
    page.select_option("#sort", "id")

    def search(key):
        page.fill("#find", key)
        page.press("#find", "Enter")
        page.locator("#identity").filter(has_text=key.split("/")[1]).wait_for()

    search("national/ddrt:01170b3f-bd66-4120-b52f-1a0249eff523")
    require("No mapped point" in page.inner_text("#message") and page.is_hidden("#data"), "invented point")
    search("national/ddrt:00751f5d-6c01-4ad5-80c1-9e6458e42069")
    require("No reporting gauge" in page.inner_text("#message") and page.is_hidden("#data"), "exceeded radius")
    search("terrain/644")
    require("Incomplete year" in page.inner_text("#message") and page.is_hidden("#compare"), "infilled gap")
    for key in ("national/hh:1000090", "massachusetts/ma:172356"):
        search(key)
        require(page.is_hidden("#replay") and "Depth only" in page.inner_text("#identity"), "misapplied polygon")
        page.click("#back")
        page.wait_for_selector("#side a#history")
        page.click("#history")
        page.locator("#identity").filter(has_text=key.split("/")[1]).wait_for()
    page.click("summary")
    require(receipt["views"]["weather"]["pin"] in page.inner_text("#source"), "lost study pin")
    return audit


def run(opts):
    try:
        from playwright.sync_api import Error, sync_playwright
    except ImportError as exc:
        raise payload.Refusal(253, 5, "missing browser driver", "Install Playwright for Python.") from exc
    receipt = atlas_release.verify(opts.root, opts.expect)
    require(receipt["views"]["weather"]["stations"] == 15817, "wrong precipitation release")
    errors, external = [], []
    try:
        with sync_playwright() as p:
            with p.chromium.launch(channel="chrome", headless=True,
                                   args=["--disable-background-networking", "--enable-unsafe-swiftshader"]) as browser:
                page = browser.new_page(viewport=dict(width=1400, height=930), offline=True)
                page.on("pageerror", lambda error: errors.append(error))
                page.on("request", lambda r: external.append(r) if not r.url.startswith(("file:", "blob:")) else None)
                audit = exercise(page, receipt, opts.all)
    except Error as exc:
        raise ValueError("Weather browser step failed "+str(exc)[:240]) from exc
    require(not errors and not external, "page error or external request")
    require(atlas_release.verify(opts.root, opts.expect) == receipt, "release changed during replay")
    return dict(release=receipt["release"], page_errors=len(errors), external_requests=len(external),
                daily_balances=1096, station_years=audit, viewport_widths=[1400, 390], export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    parser.add_argument("--all", action="store_true", help="check every complete retained gauge and year")
    opts = parser.parse_args()
    sys.exit(payload.run(lambda: run(opts)))
