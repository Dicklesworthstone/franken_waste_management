"""Check the isolated Georgia view against every county, every reporting year and selected evidence cards."""
import argparse
from collections import Counter
from pathlib import Path
import sys
from urllib.parse import quote

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release as atlas
from georgia import load, payload, require, src, trends


def ready(page):
    page.locator('body[data-ready="true"]').wait_for(state="attached", timeout=45000)
    require(page.is_hidden("#error"), "failed to read offline Georgia study")


def fits(page):
    require(page.evaluate("document.documentElement.scrollWidth<=innerWidth"), "page overflows viewport")


def county_checks(page, data):
    require(page.locator("#state path").count() == len(data["counties"]) == 159, "map denominator")
    ids = set(page.locator("#county option").evaluate_all("opts=>opts.map(o=>o.value)"))
    require(ids == set(data["counties"]), "missing keyboard county choices")
    checks = 0
    for field in ("landfill", "operating", "municipal", "named"):
        page.select_option("#definition", field)
        for same in ((False, True) if field != "named" else (False,)):
            if field != "named":
                page.set_checked("#agree", same)
            else:
                require(page.is_hidden("#agree"), "county label mode permits a point requirement")
            groups = {}
            for k, c in data["counties"].items():
                rows = [data["records"][i] for i in c[field]]
                if same:
                    rows = [r for r in rows if r["named_county"] == k and not r["issues"]]
                groups[k] = 0 if c["national"] or c["echo"] else 1 if rows else 2
            bins = page.locator("#state path").evaluate_all(
                "paths=>Object.fromEntries(paths.map(p=>[p.dataset.fips,Number(p.dataset.bin)]))")
            totals = Counter(groups.values())
            require(groups == bins and page.locator("#legend strong").all_text_contents() ==
                    [str(totals[i]) for i in range(3)], "wrong county map or legend "+field)
            checks += len(groups)
    page.select_option("#definition", "operating")
    page.uncheck("#agree")
    code = next(k for k, c in data["counties"].items() if c["operating"] and not (c["national"] or c["echo"]))
    path = page.locator(f'#state path[data-fips="{code}"]')
    path.dispatch_event("click")
    require(page.input_value("#county") == code and page.locator("#state path[data-selected]").count() == 1,
            "county selection lost")
    page.click("#countyData .primary")
    expected = data["counties"][code]["operating"]
    require(page.inner_text("#count").endswith("of "+f"{len(expected):,}")
            and set(page.locator("#list button").evaluate_all("list=>list.map(b=>b.dataset.key)")) <= set(expected),
            "county drilldown included a different population")
    page.select_option("#county", next(k for k, c in data["counties"].items() if not c["landfill"]))
    require(page.locator("#countyData .primary").count() == 0 and "No state row" in page.inner_text("#countyData"),
            "empty county presented as evidence")
    page.select_option("#county", next(k for k, c in data["counties"].items() if c["national"] and c["echo"]))
    require(page.locator("#origins a[href^='national.html#']").count() > 0
            and page.locator("#origins a[href^='facilities.html#']").count() > 0, "lost parent links")
    return checks


def position_checks(page, data):
    spots = data["positions"]
    records = data["records"]
    page.click("#positions summary")
    tested = 0
    for mode in ("keys", "statuses", "types", "shared", "all"):
        page.select_option("#pointMode", mode)
        eligible = {k for k, p in spots.items() if mode == "all" or
                    (len(p["rows"]) if mode == "shared" else p[mode]) > 1}
        choices = page.locator("#position option").evaluate_all("opts=>opts.map(o=>o.value)")
        require(set(choices) == eligible and len(choices) == len(eligible), "position filter drift "+mode)
        tested += len(choices)
        fits(page)
    mixed = next(k for k, p in spots.items() if p["statuses"] > 1 and p["keys"] > 1)
    county = spots[mixed]["county"]
    page.select_option("#pointCounty", county)
    page.select_option("#position", mixed)
    shown = page.locator("#localMap circle").evaluate_all("nodes=>nodes.map(n=>n.dataset.at)")
    require(set(shown) == {k for k, p in spots.items() if p["county"] == county} and shown[-1] == mixed,
            "county plot mixed locations or concealed selection")
    other = next(k for k in shown if k != mixed)
    page.locator(f'#localMap circle[data-at="{other}"]').dispatch_event("click")
    require(page.input_value("#position") == other, "location click did not change selection")
    page.select_option("#position", mixed)
    rows = spots[mixed]["rows"]
    rendered = page.locator("#pointRows tbody tr").evaluate_all(
        "lines=>lines.map(r=>[r.querySelector('button').dataset.key,...Array.from(r.cells).slice(1).map(c=>c.textContent)])")
    require(rendered == [[k, *(records[k][v] or "—" for v in ("permit", "status", "type", "name"))] for k in rows],
            "shared point substituted a permit history or dropped rows")
    page.locator("#pointRows button").first.click()
    require(page.inner_text("#ref").endswith(rows[0]), "location row link drift")
    page.select_option("#pointMode", "statuses")
    empty = next(c for c in data["counties"] if not any(p["county"] == c and p["statuses"] > 1
                                                         for p in spots.values()))
    page.select_option("#pointCounty", empty)
    require(page.is_disabled("#position") and page.locator("#localMap *").count() == 0 and
            page.locator("#pointRows table").count() == 0 and "No locations" in page.inner_text("#pointCounts"),
            "empty location filter left stale evidence")
    page.click("#positions summary")
    page.click("#reason .plot")
    require(page.is_visible("#localMap") and page.input_value("#position") == mixed
            and page.input_value("#pointCounty") == county and page.input_value("#pointMode") == "all",
            "source row did not restore the point group")
    page.select_option("#county", county)
    page.click("#countyData .plot")
    require(page.input_value("#pointCounty") == county and page.locator("#position option").count() == len(shown),
            "missing locations from county action")
    fits(page)
    page.click("#positions summary")
    return tested


def year_checks(page, data):
    records = data["records"]
    lines = 0
    for year, s in data["summary"]["tonnage"]["years"].items():
        page.select_option("#year", year)
        visible = page.locator("#braid path").evaluate_all(
            "paths=>paths.map(p=>[Number(p.dataset.row),Number(p.dataset.match)])")
        expected = []
        for r in records.values():
            if r["kind"] != "tonnage" or str(r["year"]) != year:
                continue
            if "matches_to" in r:
                expected.append([r["row"], records[r["matches_to"]]["row"]])
            elif r["check"] == "agrees" and r["match_count"] == r["reverse_count"] == 1:
                expected.append([r["row"], r["row"]])
        require(sorted(expected) == sorted(visible), "wrong amount matches "+year)
        totals = s["checks"]
        failed = totals.get("conflict", 0)
        require(f"{failed} of {failed+totals.get('agrees', 0)} complete" in page.inner_text("#finding"),
                "incomplete reports in denominator")
        lines += len(visible)
    page.select_option("#year", "2019")
    require("85 of 87" in page.inner_text("#finding") and "86 cross-row" in page.inner_text("#caption"),
            "aggregate obscures conflicts")
    before = page.inner_text("#walkText")
    page.click("#forward")
    require(page.inner_text("#walkText") != before, "row navigation stuck")
    page.click("#back")
    require(page.inner_text("#walkText") == before, "row navigation failed to reverse")
    picked = page.locator("#braid .picked")
    first, second = [picked.get_attribute("data-"+k) for k in ("row", "match")]
    require(first != second, "default link does not expose a conflict")
    page.click("#review .primary")
    require(page.inner_text("#ref").endswith("t:2019:"+first) and "withheld" in page.inner_text("#reason"),
            "lost disputed source")
    values = records["t:2019:"+first]
    require(page.locator("#difference dd").all_text_contents()[:3] ==
            [values["values"]["total"], values["quarters_sum"], values["difference"]], "amounts lost precision")
    page.locator("#reason button").first.click()
    require(page.inner_text("#ref").endswith("t:2019:"+second), "wrong arithmetic counterpart")
    page.locator("#review button", has_text="Disagreements").click()
    require(page.inner_text("#count").endswith("of 85"), "conflict drilldown")
    page.click("#series summary")
    require(page.locator("#yearRows tbody tr").count() == 23, "missing year in summary")
    page.click('#yearRows button[aria-label^="2022 · tonnage · conflict"]')
    require(page.inner_text("#count").endswith("of 2") and page.input_value("#period") == "2022",
            "annual report drilldown mixed years")
    page.click("#series summary")
    return lines


def all_windows(page, data):
    """Drive each real select and compare its entire population, displayed errors and plotted points."""
    review = data["comparisons"]
    count = points = 0
    for cohort in ("all", "near", "labels", "bounded", "continuous"):
        page.select_option("#cohort", cohort)
        actual = page.locator("#loss rect[data-value]").evaluate_all(
            "bars=>bars.map(b=>[b.dataset.horizon,b.dataset.rule,b.dataset.value])")
        expected = [[t, k, r[cohort][k]] for t, r in review["horizons"].items() if r[cohort]["n"]
                    for k in ("median_error", "median_unchanged_error")]
        require(sorted(actual) == sorted(expected), "wrong median bars "+cohort)
        for length in range(1, 13):
            page.select_option("#elapsed", str(length))
            for start in range(2013, 2026-length):
                page.select_option("#anchor", str(start))
                end = start+length
                span = review["spans"][f"{start}-{end}"]
                members = {k: p for k, p in span["cases"].items() if cohort == "all" or p.get(cohort)}
                expected = {k: [p["expected"], p["later"]] for k, p in members.items() if p["check"] == "compared"}
                screen = page.evaluate("""() => ({
                  keys:Array.from(document.querySelector('#permit').options).map(o=>o.value),
                  marks:[...document.querySelectorAll('#spanMap circle')].map(o=>[o.dataset.key,[o.dataset.x,o.dataset.y]]),
                  title:document.querySelector('#windowTitle').textContent,
                  hidden:document.querySelector('#caseDetail').hidden,
                  fits:document.documentElement.scrollWidth<=innerWidth
                })""")
                require(set(screen["keys"]) == members.keys() and len(screen["keys"]) == len(members)
                        and len(screen["marks"]) == len(expected) and dict(screen["marks"]) == expected
                        and screen["title"] == f"{start} → {end} · {len(expected)} paired estimates"
                        and screen["hidden"] == (not members) and screen["fits"],
                        f"wrong permit set, evidence or marks {start} to {end} {cohort}")
                count += 1
                points += len(expected)
    page.select_option("#cohort", "all")
    return count, points


def watchlist(page, data, full):
    """Check each direction, including keys outside the initial list and the two-file return rule."""
    review = data["comparisons"]
    series = review["series"]
    page.select_option("#cohort", "continuous")
    page.click("#shortReports > summary")
    total = 0
    for t in (range(12, 0, -1) if full else [12, 5, 1]):
        page.select_option("#elapsed", str(t))
        report = trends.followup(review, t)
        items = report["items"]
        groups = {"all": items}
        for flag in ("returned", "unresolved", "censored"):
            groups[flag] = [r for r in items if r.get("gap") == flag]
        for side, other, counts in [("before", "after", "at_start"), ("after", "before", "at_end")]:
            for state in report[counts]:
                groups[side+"-"+state] = [r for r in items if r[side] == state and r[other] == "short"]
        counts = page.locator("#shortReports button[data-group]").evaluate_all(
            "bs=>bs.map(b=>[b.dataset.group,Number(b.dataset.count),b.disabled])")
        require(sorted(counts) == sorted([[k, len(v), not v] for k, v in groups.items()]), "watchlist filters")
        for bar, side, denom in [("shortForward", "at_end", "starts"), ("shortReverse", "at_start", "ends")]:
            drawn = page.locator("#"+bar+" .shortBar").evaluate("""plot=>[plot.getBoundingClientRect().width,
                [...plot.children].map(b=>[+b.dataset.count,b.getBoundingClientRect().width])]""")
            total_width, marks = drawn
            sizes = [report[side][k] for k in ("short", "long", "absent", "conflict", "missing") if k in report[side]]
            require(total_width > 0 and [n for n, width in marks] == sizes and
                    all(abs(width-total_width*n/report[denom]) < .1 for n, width in marks),
                    "disagreement between watchlist counts and plotted share")
        require(page.locator("#shortReports").evaluate("e=>e.scrollWidth<=e.clientWidth"), "clipped watchlist")
        require(page.input_value("#unknownCount") == "0"
                and int(page.get_attribute("#unknownCount", "max")) == report["unknown"], "stale sensitivity")
        page.locator("#unknownCount").press("End")
        require(str(report["repeated_bounds"][1])+" of "+str(report["starts"])+" would repeat"
                in page.inner_text("#scenario"), "missing extremes")
        page.locator("#unknownCount").press("Home")
        require(str(report["repeated_bounds"][0])+" of "+str(report["starts"])+" would repeat"
                in page.inner_text("#scenario"), "repeated count changed")
        page.click("#shortReports details > summary")
        expected = report["margin_bounds"]

        def signed(v):
            return ("+" if v > 0 else "")+str(v)

        require(signed(expected[0])+" to "+signed(expected[1]) in page.inner_text("#margin")
                and page.inner_text("#errorLimits").count("no finite upper bound") ==
                sum(report[k][1] is None for k in ["countdown_bounds", "unchanged_bounds"]), "error bounds")
        fits(page)
        page.click("#shortReports details > summary")
        for key, cases in groups.items():
            if not cases or not full and key != "all":
                continue
            page.click(f'#shortReports button[data-group="{key}"]')
            actual = page.locator("#shortRows tbody tr").evaluate_all("""rs=>rs.map(r=>[
                +r.dataset.start,+r.dataset.end,r.dataset.key,
                [...r.querySelectorAll('button[data-key]')].map(b=>b.dataset.key),
                !!r.querySelector('button:not([data-key])')])""")
            wanted = []
            for item in cases:
                permit = item["key"]
                years = [item[k] for k in ("start", "end", "return_year") if k in item]
                ids = [code for y in years for code in series[str(y)].get(permit, {}).get("rows", [])]
                wanted.append([*years[:2], permit, ids, item["before"] != "absent"])
            require(actual == wanted, f"wrong short-report references {t} {key}")
        total += len(items)
    require("90 of 99" in page.inner_text("#shortSummary") and "61 of 151" in page.inner_text("#shortSummary")
            and "60.0% to 94.0%" in page.inner_text("#uncertain"), "starting and ending counts mixed")
    page.click('#shortReports button[data-group="returned"]')
    example = page.locator('#shortRows tr:has(button[data-key="c:2018:98"])')
    require(example.count() == 1 and "36.39 yr" in example.inner_text(), "return value or choice")
    example.locator('button[data-key="c:2021:76"]').click()
    require(page.inner_text("#ref").endswith("c:2021:76"), "wrong return row")
    example.locator('button:not([data-key])').click()
    require(page.input_value("#anchor") == "2018" and page.input_value("#cohort") == "near"
            and page.input_value("#permit") == data["records"]["c:2018:98"]["key"]
            and "No qualifying entry" in page.inner_text("#endpoints"), "future value filled a missing estimate")
    page.click('#shortReports button[data-group="before-absent"]')
    require(page.locator("#shortRows tbody tr").count() == 33 and
            page.locator("#shortRows tbody button:not([data-key])").count() == 0, "new key acquired an earlier row")
    page.click('#shortReports button[data-group="all"]')
    page.click("#backCounts")
    require(page.locator("#shortReports > summary").evaluate("n=>n===document.activeElement"), "count focus lost")
    page.click("#shortReports > summary")
    return total


def interval_checks(page, data, pin):
    page.click("#example")
    k = data["records"]["c:2023:70"]["key"]
    require(page.input_value("#permit") == k and page.locator("#caseHistory tbody tr").count() == 13
            and page.locator("#endpoints button").evaluate_all("bs=>bs.map(b=>b.dataset.key)") ==
            ["c:2023:70", "c:2024:63"], "example lost its two sources")
    require(page.locator("#caseMetrics strong").all_text_contents() ==
            ["3.56 yr", "2.56 yr", "1,288.27 yr", "1,285.71 yr"] and
            "135,168.70" in page.inner_text("#caseMetrics"), "wrong forecast or units")
    for mode, answer in (("earlier", "3.5564"), ("held_stock", "445.6692"), ("held_rate", "10.2804"),
                         ("later", "1,288.2664")):
        page.click(f'#mix button[data-mode="{mode}"]')
        require(page.locator('#mix button[aria-pressed="true"]').count() == 1 and
                answer in page.inner_text("#quotient"), "substitution drift "+mode)
    fits(page)
    page.click("#nextCase")
    require(page.input_value("#permit") != k, "permit step did not move")
    page.click("#prevCase")
    require(page.input_value("#permit") == k, "permit step lost selection")
    page.locator("#endpoints button").first.click()
    require(page.inner_text("#ref").endswith("c:2023:70"), "wrong source for interval")
    page.click("#reason .historyLink")
    require(page.input_value("#permit") == k and page.input_value("#anchor") == "2023", "lost permit on return")
    page.select_option("#cohort", "near")
    page.select_option("#caseFilter", "increase")
    require(page.input_value("#permit") == k, "stock increase filter lost example")
    page.click("#caseLink")
    key = quote("compare:2023:2024:70:near:increase|"+pin)
    page.wait_for_url(page.url.split("#")[0]+"#"+key)
    page.reload()
    ready(page)
    require(page.input_value("#permit") == k and page.input_value("#caseFilter") == "increase"
            and page.input_value("#cohort") == "near" and page.inner_text("#ref").endswith("c:2023:70"),
            "comparison bookmark drift")
    for altered, code in ((key[:-64]+"0"*64, "530"), (key.replace("increase", "absent"), "253"),
                          (key.replace("2024", "2070", 1), "253")):
        page.goto(page.url.split("#")[0]+"#"+altered)
        page.locator("#status", has_text="FWASTE-REF-"+code).wait_for()
        require(page.is_hidden("#testing") and page.is_hidden("#record"), "bad comparison showed another case")
        page.click("#reset")
    page.click("#example")
    page.select_option("#caseFilter", "absent")
    require(page.is_visible("#caseDetail") and "No qualifying" in page.inner_text("#endpoints") and
            page.is_hidden("#decomposition") and page.locator("#caseMetrics strong").count() == 0, "absent key scored")
    page.select_option("#caseFilter", "conflict")
    require("No pair is preferred" in page.inner_text("#caseMetrics")
            and page.locator("#endpoints button").count() >= 3, "conflict selected a winner")
    page.locator("#spanMap circle").first.dispatch_event("click")
    require(page.input_value("#caseFilter") == "all" and page.locator("#caseMetrics strong").count() == 4,
            "plot selection mixed filter states")
    page.select_option("#anchor", "2024")
    page.select_option("#caseFilter", "increase")
    require(page.is_disabled("#permit") and page.is_hidden("#caseDetail") and page.is_hidden("#caseLink")
            and page.locator("#mix button").count() == 0, "empty comparison kept stale point or controls")
    page.select_option("#caseFilter", "all")
    page.select_option("#cohort", "continuous")
    page.select_option("#elapsed", "12")
    require(page.input_value("#anchor") == "2013" and page.locator("#permit option").count() == 23,
            "missing 12-year observations")
    fits(page)
    page.click("#example")


def cards(page, data, pin):
    page.click("#toRows")
    require(page.inner_text("#count") == "1–24 of 10,790", "incomplete state index")
    first = page.locator("#list button").first.get_attribute("data-key")
    page.click("#next")
    require(page.inner_text("#count").startswith("25–48"), "missing next page")
    page.click("#prev")
    require(page.locator("#list button").first.get_attribute("data-key") == first, "missing first page")
    page.fill("#query", "no record could contain this entire synthetic search")
    require(page.is_visible("#empty") and page.is_hidden("#record"), "empty filter left stale evidence")
    page.fill("#query", "r:6464")
    require(page.inner_text("#count") == "1–1 of 1" and "withheld" in page.inner_text("#name"), "shifted row leaked")
    page.click("#toCapacity")
    require(page.input_value("#period") == "2025" and page.inner_text("#count").endswith("of 81")
            and "omits" in page.inner_text("#reason"), "missing unit or latest capacity count")
    page.select_option("#check", "repeated")
    require(page.inner_text("#count").endswith("of 8") and page.locator("#reason button.nudge").count() == 2,
            "capacity repeats collapsed")
    page.select_option("#period", "2023")
    page.select_option("#check", "wrong year")
    require(page.inner_text("#ref").endswith("c:2023:36") and "2024" in page.inner_text("#reason"),
            "misdated report not flagged")
    page.select_option("#period", "2019")
    page.select_option("#check", "")
    page.click("#papertrail summary")
    require(page.locator("#source table").count() == 2 and page.locator("#source table").last.locator("tbody tr").count() == 3,
            "missing overlapping reports")
    page.click("#papertrail summary")
    row_id = page.inner_text("#ref").split()[-1]
    matches = data["groups"][data["records"][row_id]["key"]]
    require(page.locator("#timeline tbody tr").count() == len(matches), "incorrect permit history")
    page.locator("#timeline button").last.click()
    require(page.inner_text("#ref").endswith(matches[-1]), "jump selected wrong permit entry")
    require(page.url.endswith("#"+quote(matches[-1]+"|"+pin)), "row link missing study digest")
    page.reload()
    ready(page)
    require(page.inner_text("#ref").endswith(matches[-1]), "lost stable row link")
    for suffix in ("", "|"+"0"*64, "|"+pin+"|extra"):
        page.goto(page.url.split("#")[0]+"#"+quote(matches[-1]+suffix))
        page.locator("#status", has_text="FWASTE-REF-530").wait_for()
        require(page.is_hidden("#record") and page.is_visible("#empty") and page.inner_text("#count") == "0 matches"
                and not page.text_content("#ref"), "stale link reused a row from this study")
        page.click("#reset")
        require(page.is_visible("#record") and page.is_hidden("#status"), "mismatched link recovery failed")
    fits(page)


def run(args):
    from playwright.sync_api import sync_playwright, Error
    receipt = atlas.verify(args.root, args.expect)
    view = receipt["views"]["georgia"]
    current = args.root.absolute() / "current"
    data = load(current / "georgia.json", view["pin"], view["known_from"])
    errors = []
    widths = (1390, 820, 390, 320)
    try:
        with sync_playwright() as pw, pw.chromium.launch(channel="chrome", headless=True,
                args=["--disable-background-networking"]) as browser:
            for width in widths:
                page = browser.new_page(offline=True, has_touch=width < 850, reduced_motion="reduce",
                                        viewport=dict(width=width, height=940))
                page.set_default_timeout(30000)
                page.on("pageerror", lambda e: errors.append(str(e)))
                page.on("request", lambda r: errors.append("external") if not r.url.startswith("file:") else None)
                page.on("console", lambda m: errors.append(m.type) if m.type == "error" else None)
                page.goto((current / "index.html").as_uri())
                require(page.locator('a[href="georgia.html"]').count() == 1 and
                        page.locator("article a, aside a, section a").count() == len(receipt["views"]), "landing links")
                page.click('a[href="georgia.html"]')
                ready(page)
                require(page.inner_text("#edition") == receipt["edition"]
                        and page.is_hidden("#archived") == (receipt["edition"] == "CURRENT")
                        and view["pin"] in page.text_content("#proof"), "study pin or edition mismatch")
                fits(page)
                if width == widths[0]:
                    bins = county_checks(page, data)
                    lines = year_checks(page, data)
                    windows, marks = all_windows(page, data)
                else:
                    page.check("#agree")
                    page.select_option("#definition", "operating")
                    require(page.locator("#legend strong").all_text_contents() == ["79", "31", "49"],
                            "narrow county controls")
                    page.click("#review .primary")
                    require("withheld" in page.inner_text("#reason"), "narrow dispute drilldown")
                positions = position_checks(page, data)
                checked = watchlist(page, data, width == widths[0])
                if width == widths[0]:
                    short_rows = checked
                interval_checks(page, data, view["pin"])
                cards(page, data, view["pin"])
                snapshot = (args.root.absolute() / "releases" / args.expect / "georgia.html").as_uri()
                page.goto(snapshot+"#"+quote("unknown:row"))
                ready(page)
                require(page.inner_text("#edition") == "SNAPSHOT" and page.is_visible("#archived")
                        and page.is_hidden("#record") and "FWASTE-REF-253" in page.inner_text("#status"),
                        "invalid saved row showed current results")
                page.click("#reset")
                require(page.is_visible("#record") and page.is_hidden("#status"), "unknown row recovery failed")
                fits(page)
                page.close()
    except Error as e:
        raise ValueError("Georgia browser replay failed "+str(e)[:240]) from e
    require(not errors and receipt == atlas.verify(args.root, args.expect), "browser error, external request or release drift")
    return dict(release=args.expect, pin=view["pin"], widths=widths, county_checks=bins, amount_lines=lines,
                position_choices_per_width=positions, interval_cohorts=windows, interval_points=marks,
                watchlist_rows=short_rows,
                years=len(data["summary"]["tonnage"]["years"]), external_requests=0, page_errors=0, export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    sys.exit(payload.run(lambda: src.debris.checked(lambda: run(parser.parse_args()))))
