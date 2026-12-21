"""Compare offline US terrain routing with a separate vectorized endpoint calculation."""
import argparse
import base64
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release
from atlas_release import payload, require


def fraction(grids):
    """Trace each origin to its terminal node by pointer doubling, without summing upstream mass."""
    import numpy as np
    count, n, _ = grids.shape
    ids = np.arange(count*n*n).reshape(grids.shape)
    nxt = ids.copy()
    inner = grids[:, 1:-1, 1:-1]
    slope = np.zeros(inner.shape)
    for dx in (-1, 0, 1):
        for dz in (-1, 0, 1):
            if dx == dz == 0:
                continue
            other = grids[:, 1+dz:n-1+dz, 1+dx:n-1+dx]
            grade = (inner-other)/np.hypot(dx, dz)
            np.copyto(nxt[:, 1:-1, 1:-1], ids[:, 1:-1, 1:-1]+dx+dz*n, where=grade > slope)
            slope = np.maximum(slope, grade)
    for _ in range((n*n).bit_length()):
        dest = nxt.ravel()[nxt]
        if np.array_equal(dest, nxt):
            break
        nxt = dest
    else:
        raise ValueError("downhill cycle")
    reached = np.ones_like(ids)
    reached[:, 1:-1, 1:-1] = 0
    hit = reached.ravel()[nxt]
    return (hit[:, :-1, :-1]+hit[:, 1:, :-1]+hit[:, :-1, 1:]+hit[:, 1:, 1:]).mean(axis=(1, 2))*25


def reference(receipt):
    import numpy as np
    from pyproj import Geod
    folder = Path(receipt["entry"]).parent
    data = atlas_release.assets.src.debris.decode_json((folder/"relief.json").read_bytes(), "relief")
    points = sorted({tuple(r["point"]) for r in data["records"].values() if r["point"]})
    require(len(points) == len(data["patches"]) == 7010, "wrong population")
    geod = Geod(ellps="WGS84")
    max_error = 0
    for p in points:
        x, y = atlas_release.relief.coordinates(p)
        require((x[32, 32], y[32, 32]) == p, "displaced center")
        for r in (0, 64):
            for c in (0, 64):
                _, _, distance = geod.inv(*p, x[r, c], y[r, c])
                max_error = max(max_error, abs(distance-800*2**.5))
    require(max_error < .3, "excessive spacing distortion")
    valid = [i for i, g in enumerate(data["patches"]) if g["valid"] == 4225]
    require(len(valid) == 7007, "incomplete patches changed")
    scores = {}
    for start in range(0, len(valid), 80):
        batch = valid[start:start+80]
        values = [np.frombuffer(base64.b64decode(data["patches"][i]["heights"]), "<i2") for i in batch]
        grids = np.array(values, dtype=np.int32).reshape(-1, 65, 65)
        require(np.min(grids) == 0, "unexpected void or negative delta")
        for i, a, b in zip(batch, fraction(grids), fraction(grids[:, ::2, ::2]), strict=True):
            scores[i] = (a, b)
    return data, scores, max_error


def compare(page, data, scores):
    page.click("#review summary")
    page.click("#run")
    page.wait_for_selector("#screen", timeout=65000)
    ranked = sorted(((k, *scores[r["grid"]]) for k, r in data["records"].items() if r["grid"] in scores),
                    key=lambda row: -abs(row[1]-row[2]))
    require(len(ranked) == 7270, "lost a program")
    for limit in (10, 25, 50, 0):
        page.select_option("#limit", str(limit))
        report = page.eval_on_selector_all("#rank option", "opts=>opts.map(o=>[o.value,o.text])")
        expected = {k: (a, b) for k, a, b in ranked if abs(a-b) >= limit}
        require(len(expected) == len(report) and expected.keys() == {k for k, _ in report}, "wrong review cohort")
        last = 100
        for k, label in report:
            a, b = expected[k]
            left, right = label.split(" · ")[0].split(" → ")
            require(abs(float(left[:-1])-a) <= .050001 and abs(float(right[:-1])-b) <= .050001
                    and abs(a-b) <= last, "incorrect edge fraction or order")
            last = abs(a-b)
    page.select_option("#area", "CA")
    page.select_option("#rank", "hh:1000046")
    page.click("#jump")
    require(page.input_value("#sites") == "hh:1000046", "comparison lost the source")
    return {n: sum(1 for a, b in scores.values() if abs(a-b) >= n) for n in (10, 25, 50)}


def render_all(page, data):
    ids = list(data["records"])
    for start in range(0, len(ids), 100):
        batch = ids[start:start+100]
        actual = page.eval_on_selector("#sites", """(select,ids)=>ids.map(id=>{
          select.value=id;
          select.dispatchEvent(new Event("change"));
          const el=k=>document.getElementById(k);
          if(!el("error").hidden||el("detail").hidden||select.value!==id)throw Error(id+" "+el("error").textContent);
          return [el("title").textContent,Number(el("model").dataset.vertices||0),el("probe").textContent,
                  !el("gap").hidden,!el("analysis").hidden];
        })""", batch)
        for k, (title, n, probe, gap, shown) in zip(batch, actual, strict=True):
            r = data["records"][k]
            patch = data["patches"][r["grid"]] if r["grid"] is not None else None
            full = patch is not None and patch["valid"] == 4225
            require(title == r["name"] and gap != full and shown == full and
                    (n > 24000 and probe.startswith(f"{patch['center_dm']/10:,.1f} m ·") if full else n == 0),
                    "wrong selection, mesh or center at "+k)
        if start % 500 == 0:
            print(f"Checked {start+len(batch)}/{len(ids)} records", file=sys.stderr, flush=True)
    return len(ids)


def exercise(page, receipt, data, scores, exhaustive):
    page.set_default_timeout(18000)
    page.goto(Path(receipt["entry"]).absolute().as_uri())
    page.click('a[href="relief.html"]')
    page.wait_for_selector("#model[data-vertices]")
    require(page.locator("#sites option").count() == 7595 and page.locator("#state option").count() == 57
            and page.inner_text("#edition").upper() == receipt["edition"]
            and receipt["views"]["relief"]["pin"] in page.text_content("#proof"), "wrong terrain edition")
    require("736.4 m" in page.inner_text("#probe") and page.inner_text("#rain") == "128,000.0 m³"
            and "55.6%" in page.inner_text("#sensitivity") and "37.9%" in page.inner_text("#sensitivity"),
            "bad initial screen")
    for d in (25, 50, 100):
        page.select_option("#depth", str(d)+" mm")
        for s in (20, 55, 85):
            page.select_option("#share", str(s)+"%")
            for i in (0, 7, 12, 54, 96):
                page.fill("#time", str(i))
                def cubic(key):
                    return float(page.inner_text("#"+key).split()[0].replace(",", ""))
                rain = d*min(i/12, 1)*2560
                require(abs(cubic("rain")-rain) < .051 and abs(cubic("edge")+cubic("stops")-cubic("fast")) < .16
                        and abs(cubic("stored")+cubic("fast")+cubic("slow")-rain) < .16,
                        "rain or partition mismatch")
    page.click("#plan")
    page.click("#model")
    page.press("#model", "ArrowRight")
    require("25 m E" in page.inner_text("#probe"), "probe did not move")
    page.click("#home")
    page.select_option("#axis", "z")
    require("south" in page.inner_text("#probe"), "wrong section")
    page.select_option("#scale", "2")
    page.click("#paths")
    page.click("#side")
    changes = compare(page, data, scores)
    page.click("#review summary")
    checked = render_all(page, data) if exhaustive else None
    page.select_option("#status", "part")
    require(page.locator("#sites option").count() == 3 and not page.is_visible("#analysis")
            and "FWASTE-REF-253" in page.inner_text("#gap"), "partial grid was used")
    page.select_option("#status", "none")
    require(page.locator("#sites option").count() == 322 and "no location" in page.inner_text("#gap"),
            "missing location was filled")
    page.set_viewport_size(dict(width=390, height=844))
    page.select_option("#status", "cross")
    page.select_option("#sites", "hh:1005834")
    require(all(k in page.text_content("#proof") for k in ("n33w097", "n33w098", "n34w097", "n34w098"))
            and "166.5 m" in page.inner_text("#probe"), "four-tile seam")
    page.click("#clear")
    for k in ("hh:1007084", "lmop:2083", "hh:1000090"):
        page.fill("#find", k)
        page.press("#find", "Enter")
        require(page.input_value("#sites") == k and int(page.get_attribute("#model", "data-vertices")) > 24000
                and not page.is_visible("#error") and page.evaluate("document.body.scrollWidth <= innerWidth"),
                "mobile mesh, selection or overflow")
    require("132.8 m" in page.inner_text("#probe")
            and page.get_attribute("#weather", "href") == "weather.html#national%2Fhh%3A1000090"
            and page.get_attribute("#gas", "href") == "methane.html#hh%3A1000090", "source links")
    page.click("#record")
    page.wait_for_selector("#side #relief")
    page.click("#side #relief")
    page.wait_for_selector("#model[data-vertices]")
    require(page.input_value("#sites") == "hh:1000090", "different source on return")
    page.evaluate("location.hash='unknown'")
    page.wait_for_selector("#error")
    require(not page.is_visible("#detail"), "unknown id selected another record")
    return changes, checked


def run(opts):
    from playwright.sync_api import Error, sync_playwright
    receipt = atlas_release.verify(opts.root, opts.expect)
    data, scores, error = reference(receipt)
    errors, external = [], []
    try:
        with sync_playwright() as p:
            with p.chromium.launch(channel="chrome", headless=True,
                                   args=["--disable-background-networking", "--enable-unsafe-swiftshader"]) as browser:
                page = browser.new_page(viewport=dict(width=1420, height=908), offline=True)
                page.on("pageerror", lambda e: errors.append(e))
                page.on("request", lambda r: external.append(r) if not r.url.startswith(("file:", "blob:")) else None)
                changes, checked = exercise(page, receipt, data, scores, opts.all)
    except Error as exc:
        raise ValueError("Chrome failed a terrain action "+str(exc)[:320]) from exc
    require(not errors and not external, "page errors or remote requests")
    require(atlas_release.verify(opts.root, opts.expect) == receipt, "edition changed during replay")
    return dict(release=receipt["release"], grids=len(scores), thresholds=changes, max_corner_error_m=error,
                records_exercised=checked,
                page_errors=len(errors), external_requests=len(external), export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    parser.add_argument("--all", action="store_true", help="select every record and exercise all available meshes")
    opts = parser.parse_args()
    sys.exit(payload.run(lambda: run(opts)))
