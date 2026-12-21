"""Exercise the pinned municipal history, independent layer volumes and synthetic monument experiment."""
import argparse
from decimal import Decimal
from math import fsum, isclose
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release
from atlas_release import payload, require


def check_population(data):
    """Require one use of every input position and recompute mass closure without the study builder."""
    annual, historic, sheets = set(), set(), set()
    pairs = revised = crossings = 0
    for site in data["records"].values():
        previous = None
        for f in site["reports"]:
            sheets.add(tuple(f["ref"]))
            for value in f["undated"]+[i for _, _, refs in f["cohorts"] for i in refs]:
                seen = annual if value > 0 else historic
                require(abs(value) not in seen, "duplicate table position")
                seen.add(abs(value))
            if f["submitted_t"] is not None:
                require([y for y, _, _ in f["cohorts"]] == list(range(f["start"], f["year"]+1)),
                        "supported span contains gaps")
                total = sum(Decimal(t) for _, t, _ in f["cohorts"])
                require(Decimal(f["submitted_t"]) == total, "submitted mass did not close")
                if f["design"] is not None:
                    require(Decimal(f["balance_t"]) == Decimal(f["design"])-total, "mass balance drift")
            else:
                require(f["issues"] and f["balance_t"] is None, "unexplained missing balance")
            b = f["bridge"]
            if b["status"] == "comparable":
                change = Decimal(f["submitted_t"])-Decimal(previous["submitted_t"])-Decimal(f["annual_t"])
                require(change == Decimal(b["revision_t"]) and f["start"] == previous["start"]
                        and f["year"] == previous["year"]+1, "historical revision differs")
                pairs += 1
                revised += b["revised_years"] > 0
                crossings += (Decimal(previous["balance_t"]) < 0) != (Decimal(f["balance_t"]) < 0)
            previous = f
    require(len(sheets) == 16444 and annual == set(range(1, 116620)) and historic == set(range(1, 689313))
            and len(data["records"]) == 1335 and (pairs, revised, crossings) == (11494, 2061, 267),
            "municipal population or source rows changed")
    stats = data["stats"]["listings"]
    require([stats[k] for k in ("unique", "ambiguous", "missing")] == [1326, 1, 8]
            and [stats[k]["pairs"] for k in ("stock", "intake")] == [997, 996]
            and [stats[k]["rounded"] for k in ("stock", "intake")] == [801, 827],
            "program link or comparison counts changed")


def layers(data, f, actual, count, tau=8, density=.8, cover=.12, strain=.15):
    if not (float(f["submitted_t"] or 0) and float(f["area"] or 0)):
        require(actual is None and count == 0, "unsupported filing retained an earlier mesh")
        return 0
    trace = next(t["result"]["samples"] for t in data["traces"] if t["tau"] == tau)
    expected = fsum(float(t)*(1+cover-strain*(1-trace[2*(f["year"]-y)+1]["values"]["spring.extension_m"]))
                    for y, t, _ in f["cohorts"])/density
    require(count == (2 if cover else 1)*sum(float(t) > 0 for _, t, _ in f["cohorts"])
            and actual is not None and isclose(float(actual), expected, rel_tol=1e-8), "wrong layer count or volume")
    return 1


def exercise(page, entry, data, exhaustive):
    page.set_default_timeout(20000)
    url = entry.with_name("airspace.html").as_uri()
    page.goto(entry.as_uri())
    page.click("a[href='airspace.html']")
    page.wait_for_selector("#selection")
    require(page.inner_text("#edition") == atlas_release.edition_label(entry) and page.input_value("#site") == "hh:1000090"
            and "5,508,637" in page.inner_text("#stats") and "862.074" in page.inner_text("#pairs"),
            "wrong starting filing or unit conversion")
    page.click("#pairs button")
    require(page.input_value("#year") == "2022", "listing did not open its own year")
    page.select_option("#year", "2023")
    page.select_option("#placement", "1978")
    require("hh_hist_yr_waste_qty" in page.inner_text("#source"), "historical citation lost")
    page.click("#side")
    page.check("#split")
    page.check("#trueScale")
    for id_, value in (("tau", 30), ("density", 1), ("cover", 0), ("strain", 25)):
        page.eval_on_selector("#"+id_, "(e,x)=>{e.value=x;e.dispatchEvent(new Event('input'))}", value)
    f = data["records"]["hh:1000090"]["reports"][-1]
    layers(data, f, page.get_attribute("#model", "data-volume"), int(page.get_attribute("#model", "data-layers")),
           30, 1, 0, .25)
    for readings, outcome in (("", "Rank 1"), ("18,22", "case A"), ("36,44", "case B"), ("18,44", "Neither")):
        page.select_option("#reading", readings)
        require(outcome in page.inner_text("#identified"), "incorrect monument identification")
    require(page.locator("#worlds tr").count() == 5 and all(a == b for a, b in
            (s.split(" / ") for s in page.locator("#worlds td:nth-child(5)").all_text_contents())),
            "synthetic surveys differ")
    page.fill("#q", "unknown-record-does-not-exist")
    require(page.is_visible("#empty") and not page.is_visible("#selection"), "empty search retained evidence")
    page.click("#reset")
    page.select_option("#state", "PA")
    page.fill("#q", "1007615")
    require(page.locator("#pairs tr").count() == 4 and "Ambiguous" in page.inner_text("#program"),
            "ambiguous listing silently resolved")
    page.set_viewport_size(dict(width=390, height=844))
    require(page.evaluate("document.documentElement.scrollWidth<=innerWidth"), "phone layout overflow")
    page.select_option("#year", "2023")
    page.click("#national")
    page.click("#airspace")
    page.wait_for_selector("#selection")
    require(page.input_value("#site") == "hh:1007615", "lost HH ID on round trip")
    page.goto(url+"#tt%3A1000000")
    page.wait_for_selector("#empty")
    page.click("#reset")
    page.set_viewport_size(dict(width=840, height=800))
    keys = list(data["records"]) if exhaustive else ["hh:1000090", "hh:1007615", "hh:1010693",
             "hh:1003865", "hh:1005384", "hh:1004446", "hh:1002655"]
    checked = models = changes = 0
    for start in range(0, len(keys), 12):
        batch = keys[start:start+12]
        actual = page.evaluate("""ids=>{
          const pick=(e,k)=>{e.value=k;e.dispatchEvent(new Event("change"))};
          const results=[], site=document.querySelector("#site"), year=document.querySelector("#year"),
                mesh=document.querySelector("#model");
          for(const id of ids){
            pick(site,id);
            for(const option of year.options){
              pick(year,option.value);
              const change=document.querySelector("#annualDelta").dataset.change;
              results.push([site.value,+year.value,mesh.dataset.volume??null,+mesh.dataset.layers,change?JSON.parse(change):null]);
            }
          }
          return results;
        }""", batch)
        expected = [(key, f) for key in batch for f in data["records"][key]["reports"]]
        require(len(actual) == len(expected), "incomplete filing selector")
        for (id_, year, v, count, change), (key, f) in zip(actual, expected):
            require(id_ == key and year == f["year"], "unexpected reporting year")
            models += layers(data, f, v, count)
            if f["bridge"]["status"] == "comparable":
                prior = next(p for p in data["records"][key]["reports"] if p["year"] == year-1)
                trace = next(t for t in data["traces"] if t["tau"] == 8)
                account = atlas_release.airspace.volume_change(prior, f, trace, .8, .12, .15)
                require(change and len(change) == 5 and all(isclose(account[k], x, rel_tol=1e-9, abs_tol=1e-5)
                        for k, x in zip(("prior_m3", "new_cohort_m3", "revised_m3", "older_settlement_m3",
                                         "net_change_m3"), change)), "annual volume breakdown differs")
                changes += 1
            else:
                require(change is None, "incomparable pair has an annual volume change")
            checked += 1
    if exhaustive:
        require((checked, models, changes) == (16444, 12738, 11494), "changed population with usable geometry")
    return dict(records=len(keys), filings=checked, models=models, withheld=checked-models, volume_changes=changes)


def run(args):
    from playwright.sync_api import sync_playwright, Error
    receipt = atlas_release.verify(args.root, args.expect)
    entry = Path(receipt["entry"]).absolute()
    pin = receipt["views"]["airspace"]["pin"]
    raw = payload.verified(entry.with_name("airspace.json"), pin, atlas_release.assets.LIMIT)
    data = atlas_release.assets.src.debris.decode_json(raw, "airspace replay")
    check_population(data)
    errors, external = [], []
    try:
        with sync_playwright() as p:
            with p.chromium.launch(channel="chrome", headless=True,
                                   args=["--disable-background-networking", "--enable-unsafe-swiftshader"]) as browser:
                page = browser.new_page(viewport=dict(width=1420, height=908), offline=True)
                page.on("pageerror", lambda e: errors.append(e))
                page.on("request", lambda r: external.append(r) if not r.url.startswith(("file:", "blob:")) else None)
                result = exercise(page, entry, data, args.all)
    except Error as exc:
        raise ValueError("Chrome failed an airspace action "+str(exc)[:300]) from exc
    require(not errors and not external, "page errors or external requests")
    require(atlas_release.verify(args.root, args.expect) == receipt, "edition changed during replay")
    return dict(result, release=args.expect, page_errors=len(errors), external_requests=len(external),
                export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    parser.add_argument("--all", action="store_true", help="exercise every municipal filing")
    opts = parser.parse_args()
    sys.exit(payload.run(lambda: run(opts)))
