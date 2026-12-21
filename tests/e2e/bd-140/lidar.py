"""Offline release replay of the complete repeat-lidar cohort and selected raster windows."""
import argparse
from collections import Counter
from decimal import Decimal
from math import isclose
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release
from atlas_release import payload, require


def expected(sample, width):
    """Recompute the account by direct row slices, independently of the builder's rings."""
    skip = (1000-width)//20
    a, b = sample["mm"]
    indices = [100*r+c for r in range(skip, 100-skip) for c in range(skip, 100-skip)]
    older = sum(a[i] is not None for i in indices)
    newer = sum(b[i] is not None for i in indices)
    diff = [b[i]-a[i] for i in indices if a[i] is not None and b[i] is not None]
    if not diff:
        return [0, older, newer, None, None, None]
    return [len(diff), older, newer, sum(max(d, 0) for d in diff)/10,
            sum(max(-d, 0) for d in diff)/10, sum(diff)/10]


def cohort(data, inv):
    rows, samples = data["records"], data["samples"]
    ranked = sorted((r for r in inv["records"] if r["id"] in rows and r["source"] == "hh"
                     and r["year"] == 2023 and r["annual_status"] == "reported"),
                    key=lambda r: (-Decimal(r["annual_t"]), int(r["reporter"])))
    ids = [r["id"] for r in ranked]
    repeat = [k for k in ids if rows[k]["repeat"]]
    require(len(ids) == 926 and [rows[k]["rank"] for k in ids] == list(range(1, 927))
            and [rows[k]["repeat_rank"] for k in repeat] == list(range(1, len(repeat)+1)), "ranking differs")
    require(sum(bool(rows[k]["repeat"]) for k in ids[:50]) == 37
            and sum(bool(rows[k]["short"]) for k in ids[:50]) == 8
            and sum(bool(rows[k]["short"]) for k in repeat[:50]) == 16
            and not any(k in samples for k in ids[:50]+repeat[:50]), "changed top 50 coverage")
    require((len(rows), sum(bool(r["units"]) for r in rows.values()),
             sum(bool(r["repeat"]) for r in rows.values()), sum(bool(r["short"]) for r in rows.values()))
            == (7595, 7051, 4184, 1004), "changed national denominators")
    require(set(samples) == {k for k, r in rows.items() if r["aligned"]} and len(samples) == 47,
            "dropped or unsupported samples")
    require(Counter(u.rsplit(".", 1)[-1] for u in data["manifest"]["files"]) == {"vrt": 41, "tif": 174},
            "changed original product population")
    paired, excluded, changes, windows = [], [], [], set()
    total = complete = 0
    for k, s in samples.items():
        if s["excluded"]:
            require(set(s) == {"pair", "origin", "excluded"}, "excluded sample contains terrain")
            excluded.append(k)
            continue
        paired.append(k)
        windows.add((*s["pair"], *s["origin"]))
        full = expected(s, 1000)
        total += full[0]
        complete += full[0] == 10000
        require(full == [s["full"][n] for n in ("valid", "earlier", "later", "rise_m3", "fall_m3", "net_m3")],
                "full window accounting drift")
        values = [w["net_m3"] for w in s["widths"] if w["valid"]]
        if min(values) < 0 < max(values):
            changes.append(k)
    require((len(paired), len(windows), complete, total, len(changes)) == (26, 25, 12, 219005, 6),
            "changed elevation support or sign reversals")
    return dict(all=list(rows), top=ids[:50], repeatTop=repeat[:50], paired=paired, excluded=excluded, flips=changes,
                short=[k for k in rows if rows[k]["short"]], missing=[k for k in rows if not rows[k]["point"]],
                none=[k for k in rows if rows[k]["point"] and not rows[k]["units"]])


def set_control(page, name, value):
    page.eval_on_selector("#"+name, "(e,v)=>{e.value=v;e.dispatchEvent(new Event('input'))}", value)


def read(page, name, attr):
    return page.eval_on_selector("#"+name, "(e,a)=>JSON.parse(e.dataset[a])", attr)


def models(page, data, paired, exhaustive):
    tested = totals = 0
    page.select_option("#filter", "paired")
    page.locator("#model").scroll_into_view_if_needed()
    page.click("#delta")
    for k in paired if exhaustive else ["lmop:11240", "hh:1005253", "lmop:897"]:
        page.select_option("#site", k)
        page.locator("#model").scroll_into_view_if_needed()
        page.wait_for_selector('#model[data-mode="delta"][data-id="'+k+'"][data-total]')
        s = data["samples"][k]
        actual = page.eval_on_selector("#model", "e=>[+e.dataset.count,+e.dataset.total]")
        full = expected(s, 1000)
        require(actual[0] == full[0] and isclose(actual[1], full[-1], abs_tol=.0001), "mesh count or volume drift")
        require(all(url in page.text_content("#sources") for files in s["tiles"] for url in files), "missing tile citation")
        tested += 1
        widths = list(range(200, 1001, 20)) if exhaustive else [200, 620, 1000]
        actual = page.eval_on_selector("#width", """(input,widths)=>widths.map(width=>{
          input.value=width;input.dispatchEvent(new Event('input'));
          const values=JSON.parse(document.querySelector('#account').dataset.values);
          const v=document.querySelector('#model').dataset.total;
          return [values,v===undefined?null:+v];
        })""", widths)
        require(len(actual) == len(widths), "missing widths")
        for w, (values, volume) in zip(widths, actual, strict=True):
            check = expected(s, w)
            require(check == values, "width calculation differs for "+k+" at "+str(w))
            require((volume is None and check[-1] is None) or
                    (volume is not None and check[-1] is not None and isclose(volume, check[-1], abs_tol=.0001)),
                    "rendered volume differs for "+k+" at "+str(w))
            totals += 1
    return tested, totals


def exercise(page, entry, data, groups, exhaustive):
    page.set_default_timeout(35000)
    page.goto(entry.as_uri())
    page.click("a[href='lidar.html']")
    page.wait_for_selector("#model[data-count]")
    require(page.inner_text("#edition") == atlas_release.edition_label(entry) and page.input_value("#site") == "lmop:11240"
            and "opposite" in page.inner_text("#contrast") and "2,334" in page.inner_text("#alternatives"),
            "lost linked program comparison")
    page.click("#earlier")
    page.click("#true")
    require("×1.0" in page.inner_text("#mode") and page.get_attribute("#model", "data-mode") == "earlier",
            "failed true-scale or earlier terrain switch")
    page.click("#plan", position={"x": 10, "y": 10})
    initial = int(page.get_attribute("#probe", "data-index"))
    page.press("#plan", "ArrowRight")
    require(int(page.get_attribute("#probe", "data-index")) == initial+1, "keyboard probe drift")
    page.click("#alternatives button")
    require(page.input_value("#site") == "hh:1005253" and "-19,095.4" in page.inner_text("#net")
            and "includes zero" in page.inner_text("#adjustment"), "missing alternate point or sensitivity")
    for control, value in (("bias", 12), ("settle", 40), ("tau", 30)):
        set_control(page, control, value)
    curve = data["responses"]["30"]
    predicted = [-19095.4+5287*(40*curve[t]+bias) for t, bias in ((1, -12), (5, 12))]
    require(all(isclose(a, b, abs_tol=1e-6) for a, b in zip(predicted, read(page, "adjustment", "bounds"), strict=True)),
            "wrong elapsed bounds, bias sign or settlement units")
    page.click("#national")
    page.click("#lidar")
    page.wait_for_selector("#selection")
    require(page.input_value("#site") == "hh:1005253", "record lost in national map round trip")
    page.fill("#q", "missing-site-no-result")
    require(page.is_visible("#empty") and not page.is_visible("#selection") and not page.is_visible("#national"),
            "stale evidence after empty search")
    page.click("#reset")
    for name, keys in groups.items():
        page.select_option("#filter", name)
        actual = page.eval_on_selector("#site", "e=>Array.from(e.options,o=>o.value)")
        require(len(actual) == len(keys) and set(actual) == set(keys), "incomplete selector "+name)
        if name in ("top", "repeatTop"):
            require(actual == keys, "top list sorted by a different key")
            require(not page.is_visible("#analysis"), "top record offered unsupported terrain")
    page.select_option("#filter", "excluded")
    for k in groups["excluded"]:
        page.select_option("#site", k)
        require(not page.is_visible("#analysis") and page.get_attribute("#account", "data-values") is None
                and all(reason in page.inner_text("#withheld") for reason in data["samples"][k]["excluded"].values()),
                "unsupported DEM pair or stale visible evidence")
    tested, totals = models(page, data, groups["paired"], exhaustive)
    page.goto(entry.with_name("lidar.html").as_uri()+"#invalid%ZZ")
    page.wait_for_selector("#empty")
    require(not page.is_visible("#selection") and not page.is_visible("#fatal"), "bad fragment silently resolved")
    return dict(records=len(groups["all"]), compared=tested, excluded=len(groups["excluded"]), width_checks=totals)


def run(args):
    from playwright.sync_api import Error, sync_playwright
    receipt = atlas_release.verify(args.root, args.expect)
    entry = args.root.absolute() / "current/index.html"

    def load(name):
        raw = payload.verified(entry.with_name(name+".json"), receipt["views"][name]["pin"], atlas_release.assets.LIMIT)
        return atlas_release.assets.src.debris.decode_json(raw, name+" browser replay")

    data = load("lidar")
    groups = cohort(data, load("national"))
    errors, external = [], []

    def watch(page):
        page.on("pageerror", lambda e: errors.append(e))
        page.on("request", lambda r: external.append(r) if not r.url.startswith(("file:", "blob:")) else None)
        return page

    try:
        with sync_playwright() as p:
            with p.chromium.launch(channel="chrome", headless=True,
                                   args=["--disable-background-networking", "--enable-unsafe-swiftshader"]) as browser:
                page = watch(browser.new_page(viewport=dict(width=1420, height=908), offline=True))
                result = exercise(page, entry, data, groups, args.all)
                phone = watch(browser.new_page(viewport=dict(width=390, height=844), has_touch=True, is_mobile=True,
                                                offline=True))
                phone.goto(entry.with_name("lidar.html").as_uri()+"#lmop%3A897")
                phone.wait_for_selector("#model[data-id='lmop:897']")
                phone.tap("#plan", position=dict(x=30, y=30))
                require(int(phone.get_attribute("#probe", "data-index")) < 1500, "touch probe did not move")
                phone.tap("#projects summary")
                require(phone.evaluate("document.documentElement.scrollWidth<=innerWidth")
                        and "reverses" in phone.inner_text("#sensitivity"), "mobile overflow or missing sign change")
    except Error as exc:
        raise ValueError("Chrome failed a lidar action "+str(exc)[:350]) from exc
    require(not errors and not external, "page errors or external requests")
    require(atlas_release.verify(args.root, args.expect) == receipt, "edition changed during replay")
    return dict(result, release=args.expect, page_errors=len(errors), external_requests=len(external),
                export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    parser.add_argument("--all", action="store_true", help="exercise all accepted windows at all 41 widths")
    sys.exit(payload.run(lambda: run(parser.parse_args())))
