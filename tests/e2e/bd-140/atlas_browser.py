"""Drive the pinned private atlas offline. Run through tests/e2e/harness.py step for ADR-VER-04."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release
from atlas_release import payload, require


def exercise(page, receipt):
    page.set_default_timeout(6000)
    page.goto(Path(receipt["entry"]).absolute().as_uri(), timeout=30000)
    require(page.locator("#edition").inner_text() == receipt["edition"]
            and page.is_hidden("#archive") == (receipt["edition"] == "CURRENT"), "wrong edition or warning")
    page.click("a[href='national.html']")

    def count(n):
        require(page.locator("#metrics strong").first.inner_text() == f"{n:,}", "wrong record count")
        require(page.evaluate("document.documentElement.scrollWidth <= innerWidth"), "page wider than viewport")

    def contains(selector, text):
        page.locator(selector).filter(has_text=text).first.wait_for(state="visible", timeout=15000)
        require(text in page.locator(selector).inner_text(), "missing evidence in " + selector)

    def button(label):
        page.get_by_text(label, exact=True).click()

    def mobile(enabled):
        width, height = (390, 844) if enabled else (1420, 908)
        page.set_viewport_size(dict(width=width, height=height))

    contains("#stamp", receipt["views"]["national"]["pin"][:8])
    count(34267)
    button("Receipts")
    count(411)
    contains("#side", "6,074,351.3210108")
    page.click("[data-trend]")
    contains("#matrix .note", "−184,162.4002070")
    page.select_option("#trend-method", "H132")
    contains("#matrix .note", "−30,278.1922551")
    mobile(True)
    require(page.evaluate('[...document.querySelectorAll(".receivers button")].every('
                          'b=>b.scrollWidth<=b.clientWidth+2)'), "clipped receipt amounts")
    page.click("[data-receiver='rcra:IND980503890'][data-year='2023']")
    require(page.input_value("#year") == "RCRA 2023" and page.input_value("#management") == "H132",
            "changed year or method during drilldown")
    contains("#side", "239,222.115")
    mobile(False)
    button("Receipts")
    page.select_option("#management", "S132")
    contains("#side", "236.2651242")
    button("Landfill receipts")
    count(30)
    contains("#side", "990,492.6709462")
    page.select_option("#origin", "PA")
    count(13)
    page.select_option("#state", "OK")
    count(1)
    page.click("[data-id='rcra:OKD065438376']")
    contains("#side", "66,576.9975")
    contains("#side", "1/186144")
    page.select_option("#year", "RCRA 2023")
    require(not page.input_value("#management") and not page.input_value("#origin"), "stale receipt filters")
    page.select_option("#origin", "PA")
    page.select_option("#management", "H132")
    page.click("[data-id='rcra:OKD065438376']")
    contains("#side", "636.6345")
    page.click("#clear")
    page.fill("#q", "rcra:OKD065438376")
    page.click("[data-id='rcra:OKD065438376']")
    contains("#side", "Same ID across cycles")
    page.click("#clear")
    page.locator(".toolbar button", has_text="Fuel changes").click()
    contains("#matrix", "-859,638")
    page.click("[data-fuel='LFG']")
    require(page.locator("[data-plant]").count() == 37, "fuel drift")
    page.click("[data-plant='eia:50570']")
    require(page.input_value("#year") == "EIA 2025", "wrong power year")
    button("Energy")
    count(499)
    page.fill("#q", "eia:50290")
    page.click("[data-id='eia:50290']")
    contains("#side", "1,019,271")
    page.select_option("#year", "EIA 2023")
    page.click("[data-id='eia:50290']")
    contains("#side", "1,061,845")
    page.click("#clear")
    page.select_option("#year", "2010")
    count(1235)
    page.click("#clear")
    page.fill("#q", "hh:1000090")
    page.click("[data-id='hh:1000090']")
    require(page.locator("#sensitivity").count() == 1, "missing disposal sensitivity")
    page.click(".identity a")
    page.click("a[href='massachusetts.html']")
    contains("#stamp", receipt["views"]["massachusetts"]["pin"][:8])
    count(1717)
    button("Active landfills")
    count(16)
    page.click("#coverage")
    contains("#matrix", "1,410")
    page.click("[data-landfill='25003']")
    count(55)
    page.select_option("#operation", "Active")
    count(1)
    page.select_option("#waste", "MSW")
    count(0)
    page.select_option("#waste", "SLUDGE")
    count(1)
    page.click("[data-id='ma:343090']")
    contains("#side", "SLUDGE")
    button("Recycling flows")
    count(9)
    page.click("[data-report='mrf:2025:2']")
    contains("#side", "18,120.07")
    mobile(True)
    button("Active landfills")
    page.select_option("#waste", "MSW")
    count(8)


def run(opts):
    try:
        from playwright.sync_api import Error, sync_playwright
    except ImportError as exc:
        raise payload.Refusal(253, 5, "missing browser driver", "Run with the Playwright Python package.") from exc

    receipt = atlas_release.verify(opts.root, opts.expect)
    errors, external = [], []
    try:
        with sync_playwright() as p:
            with p.chromium.launch(channel="chrome", headless=True, args=["--disable-background-networking"]) as browser:
                page = browser.new_page(viewport=dict(width=1420, height=908), offline=True)
                page.on("pageerror", lambda error: errors.append(error))
                page.on("request", lambda r: external.append(r) if not r.url.startswith("file:") else None)
                exercise(page, receipt)
    except Error as exc:
        raise ValueError("Chrome failed an offline action. Check the installed browser and page controls.") from exc
    require(not errors and not external, "page errors or remote requests")
    require(atlas_release.verify(opts.root, opts.expect) == receipt, "release changed during replay")
    return dict(release=receipt["release"], external_requests=len(external), page_errors=len(errors),
                viewport_widths=[1420, 390], export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    opts = parser.parse_args()
    sys.exit(payload.run(lambda: run(opts)))
