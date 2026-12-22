"""Check every supported interruption date on the same offline atlas against the saved Python evidence."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from hourly_browser import (atlas, assets, canonical, check_stocks, hourly, hourly_timing, offline, payload,
                            require, selected, src, whole_years)
import hourly_review


def exercise(page, key, year, rows, counts):
    # Recompute each browser result once. Test the derived extrema against the very rows used by the chart.
    values = []
    for start in range(0, len(rows), 28):
        chunk = rows[start:start+28]
        args = [key, year, start, start+len(chunk)]
        raw = page.evaluate("a=>JSON.stringify(HourlyStudy.calendar(...a))", args)
        batch = src.debris.decode_json(raw, "browser calendar")
        offline.same(chunk, batch, counts, f"{year}.{key}.{start}")
        values.extend(batch)
        counts["starts"] += len(chunk)
        counts["annual_cases"] += 4*len(chunk)
    counts["group_years"] += 1
    return page.evaluate("a=>HourlyStudy.bounds(...a)", [key, year, values])


def trace_controls(page, data, combined, counts):
    """Follow each new disagreement in the UI. Locate loss before, during and after the four days."""
    results = []
    for item in combined["open_outlet"]["disagreements_after_both_fit"]["dates"]:
        start, key, trucks = item["start"], item["anchor"], item["trucks"]
        year = start[:4]
        page.select_option("#year", year)
        page.select_option("#anchor", key)
        page.select_option("#trucks", str(trucks))
        page.fill("#startDate", start)
        current = selected(page)
        require((current["key"], current["year"], current["trucks"], current["outage"]) ==
                (key, year, trucks, "outlet") and page.input_value("#startDate") == start
                and page.is_visible("#fourDays"), "wrong interruption in the browser")
        case = check_stocks(page, data, counts)
        balances = page.evaluate("HourlyStudy.balance(-1)")
        first = {}
        for mode in hourly_timing.MODES:
            trial = case[mode][trucks-1]
            require(trial["deficit_l"] == item[mode+"_l"] and trial["feasible"] == (item["fits"] == mode+"_only"),
                    "different storage outcome in detailed replay")
            first[mode] = min((s["first"] for s in trial["operation"]["sites"] if s["first"] is not None),
                              default=None)
            require(balances[mode]["before"] <= 1e-9, "shortfall before interruption despite feasible control")
        results.append(dict(**item, first_hour=first, balances=balances))
    require(counts["water_books"] == 8*len(results), "incomplete water ledgers")
    return results


def main():
    from playwright.sync_api import Error, sync_playwright
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    parser.add_argument("--review", type=Path, required=True)
    parser.add_argument("--review-pin", required=True)
    parser.add_argument("--out", type=Path, required=True)
    hourly_review.options(parser)
    args = parser.parse_args()
    edition = atlas.verify(args.root, args.expect)
    folder = args.root.absolute()/"current"
    view = edition["views"]["hourly"]
    data = hourly.load(folder/"hourly.json", view["pin"], view["known_from"])
    review = hourly_review.read(args.review, args.review_pin)
    require(review["format"] == hourly_review.FORMAT and hourly_review.same_reviewer(review.get("reviewer"))
            and review["method"] == view["timing"] == hourly_timing.method()
            and review["study"] == view["pin"] and review["model"] == view["model"]
            and review["report"] == args.report_pin and review["manifest"] == args.manifest_pin,
            "wrong calendar review or edition")
    controls = hourly_review.read(args.report, args.report_pin)
    errors, counts, annual, detailed = [], Counter(), Counter(), Counter()
    try:
        with sync_playwright() as pw:
            with pw.chromium.launch(channel="chrome", headless=True,
                                    args=["--disable-background-networking", "--mute-audio"]) as browser:
                ctx = browser.new_context(offline=True)
                ctx.on("request", lambda r: errors.append(r) if not r.url.startswith("file:") else None)
                page = ctx.new_page()
                page.on("pageerror", lambda e: errors.append(e))
                page.set_default_timeout(90000)
                page.goto((folder/"hourly.html").as_uri())
                page.locator('body[data-ready="true"]').wait_for(state="attached")
                page.wait_for_function("document.documentElement.dataset.selectionState==='matched'")
                proof = src.debris.decode_json(page.text_content("#proof"), "browser evidence")
                require(all(proof[field] == view[label] for field, label in
                            (("study", "pin"), ("model", "model"), ("timing", "timing"), ("receipt", "receipt"))),
                        "browser opened a different calendar")
                # An annual failure can precede every simulated closure. Check continuous operation
                # against the engines too, even when it is absent from all saved outage calendars.
                whole_years(page, data, controls, annual)

                def replay(k, y, r):
                    got = exercise(page, k, y, r, counts)
                    wet = hourly_review.model.prepare(data, k, y, 1, "outlet")[3]["start"]
                    expected = {f"{mode}-{n}": hourly_review.stress(r, wet, n, mode)
                                for mode in hourly_timing.MODES for n in (1, 2)}
                    offline.same(expected, got, counts, f"{y}.{k}.maxima")
                    counts["extrema"] += len(expected)

                rebuilt = hourly_review.review(data, view["pin"], args, replay)
                require(canonical(rebuilt) == canonical(review), "review changed during replay")
                windows = trace_controls(page, data, rebuilt["combined"], detailed)
                require(counts["annual_cases"] == review["combined"]["annual_runs"]
                        and counts["starts"] == review["combined"]["starts"]
                        and counts["group_years"] == review["combined"]["group_years"]
                        and annual["annual_cases"] == 8*counts["group_years"], "missing calendar comparisons")
                require(not errors and page.is_hidden("#error")
                        and page.evaluate("document.documentElement.dataset.selectionState==='matched'"),
                        "stale selection, network request or calendar page error")
    except Error as exc:
        raise ValueError("offline calendar check failed "+str(exc)[:300]) from exc
    require(edition == atlas.verify(args.root, args.expect), "edition changed during calendar replay")
    info = dict(release=args.expect, review=args.review_pin, study=view["pin"], method=view["timing"],
                reviewer=review["reviewer"], checks=counts, annual_reference_checks=annual, stock_checks=detailed,
                disagreements_after_both_fit=windows, probability_model=False, **hourly.CLAIMS)
    assets.private(args.out, canonical(info))
    return info


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
