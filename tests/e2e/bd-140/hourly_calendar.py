"""Check every supported interruption date on the same offline atlas against the saved Python evidence."""
import argparse
from collections import Counter
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from hourly_browser import atlas, assets, canonical, hourly, hourly_timing, offline, payload, require, src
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
    require(review["method"] == view["timing"] == hourly_timing.method()
            and review["study"] == view["pin"] and review["model"] == view["model"]
            and review["report"] == args.report_pin and review["manifest"] == args.manifest_pin,
            "wrong calendar review or edition")
    errors, counts = [], Counter()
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
                def replay(k, y, r):
                    got = exercise(page, k, y, r, counts)
                    wet = hourly_review.model.prepare(data, k, y, 1, "outlet")[3]["start"]
                    expected = {f"{mode}-{n}": hourly_review.stress(r, wet, n, mode)
                                for mode in hourly_timing.MODES for n in (1, 2)}
                    offline.same(expected, got, counts, f"{y}.{k}.maxima")
                    counts["extrema"] += len(expected)

                rebuilt = hourly_review.review(data, view["pin"], args, replay)
                require(canonical(rebuilt) == canonical(review), "review changed during replay")
                require(counts["annual_cases"] == review["combined"]["annual_runs"]
                        and counts["starts"] == review["combined"]["starts"]
                        and counts["group_years"] == review["combined"]["group_years"], "missing calendar comparisons")
                require(not errors and page.is_hidden("#error")
                        and page.evaluate("document.documentElement.dataset.selectionState==='matched'"),
                        "stale selection, network request or calendar page error")
    except Error as exc:
        raise ValueError("offline calendar check failed "+str(exc)[:300]) from exc
    require(edition == atlas.verify(args.root, args.expect), "edition changed during calendar replay")
    info = dict(release=args.expect, review=args.review_pin, study=view["pin"], method=view["timing"], checks=counts,
                probability_model=False, **hourly.CLAIMS)
    assets.private(args.out, canonical(info))
    return info


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
