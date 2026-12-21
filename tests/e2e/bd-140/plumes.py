"""Exercise the offline NASA plume atlas, linked EPA records and coordinate changes in Chrome."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release
from atlas_release import assets, payload, require

HOME = "hh:1004010"


def setup(page, entry, data):
    page.goto(entry.as_uri())
    page.click("a[href='plumes.html']")
    page.wait_for_selector("#card[data-key='hh:1004010']")
    require(page.text_content("#edition").startswith(atlas_release.edition_label(entry)+" /")
            and data["known_from"] in page.text_content("#foot"),
            "stale or undated EMIT edition")
    require(page.evaluate("document.documentElement.scrollWidth<=innerWidth"), "page wider than viewport")
    require(page.evaluate("""[...document.querySelectorAll('#results button')].every(b=>b.scrollHeight<=b.clientHeight+1)"""),
            "a search result clips its source or counts")
    require(page.text_content("#title") == data["records"][HOME]["name"]
            and page.locator(".pass").count() == 24 and page.locator(".pass.plume").count() == 9,
            "wrong orbit aggregation at Forward")
    require(page.get_attribute("#map", "data-relief") == "true"
            and page.evaluate("""() => {
              const map=document.querySelector('#map');
              const pixels=map.getContext('2d').getImageData(0,0,map.width,map.height).data;
              let shaded=0,gold=0;
              for(let i=0;i<pixels.length;i+=4){
                if(pixels[i]>200&&pixels[i+1]>130&&pixels[i+2]<135)gold++;
                if(pixels[i+1]>60&&pixels[i+2]>55)shaded++
              }
              return gold>50&&shaded>5000
            }"""), "missing measured backdrop or plume outline")


def interactions(page, entry, data):
    setup(page, entry, data)
    page.click("#terrain")
    require(page.get_attribute("#map", "data-relief") == "false", "relief control had no effect")
    page.click("#terrain")
    page.click("#local")
    page.click("#zoomOut")
    page.click("#fit")
    page.select_option("#observation", "323")
    require("2023-06-22" in page.text_content("#facts") and "16% and 5%" in page.text_content("#sceneNote")
            and page.text_content("#reports .selected td") == "2023" and page.locator("#passInfo>div").count() == 2,
            "split source scenes, cloud disagreement or filing year lost")
    page.click("#receipts summary")
    for scene in data["plumes"]["323"]["scenes"]:
        require(scene in page.text_content("#refs"), "missing source scene citation")
    page.locator(".pass:not(.plume)").first.click()
    require(page.is_hidden("#preview") and page.is_hidden("#related") and not page.locator("#reports .selected").count()
            and "No nearby complex" in page.text_content("#explain"), "unlinked orbit retained a previous observation")
    page.click("#next")
    require(page.get_attribute("#observations", "data-plume") == "323", "observation navigation lost the first plume")
    page.click("#newton")
    require(page.is_hidden("#preview") and page.locator("#alternates [aria-current=true]").count() == 1,
            "unexpected Newton County HH proximity")
    page.click("#alternates button[data-key='lmop:2421']")
    require(page.locator("#observation option").count() == 5 and page.is_hidden("#gas"),
            "coordinate switch inherited the previous gas report")
    page.fill("#query", "hh:1007953")
    page.select_option("#radius", "5000")
    require("Outside the cited" in page.text_content("#explain") and page.locator("#observation option").count() == 2,
            "nearby plume incorrectly labeled as covering the point")
    page.select_option("#radius", "1000")
    require(page.is_hidden("#preview") and page.locator("#other button").count() == 0, "stale wide-radius evidence")
    page.fill("#query", "no such facility in the index")
    require(page.is_hidden("#card") and page.is_visible("#message"), "no-result search retained a record")
    page.click("#restore")
    page.click("#gas")
    page.wait_for_selector("#plumes")
    require(HOME in page.text_content("#identity"), "link changed methane record")
    page.click("#plumes")
    page.wait_for_selector("#card[data-key='hh:1004010']")
    page.click("#record")
    page.wait_for_selector("#plumes")
    page.click("#plumes")
    page.wait_for_selector("#card[data-key='hh:1004010']")


def expect(data, key, radius):
    row = data["records"][key]
    if row["grid"] is None:
        return [key, [None]*4, [], 0, False]
    sample = data["samples"][row["grid"]]
    orbits = {data["scenes"][name]["orbit"] for name in sample["scenes"]}
    nearby = sorted([k for k, d in sample["near"].items() if d <= radius*1000], key=int)
    plume_orbits = {data["plumes"][i]["orbit"] for i in nearby}
    return [key, [len(sample["scenes"]), len(orbits), len(nearby), len(plume_orbits)], nearby, len(orbits), True]


def population(page, data, exhaustive):
    rows = data["records"]
    keys = [k for k, row in rows.items() if row["grid"] is not None and data["samples"][row["grid"]]["near"]]
    unlocated = next(k for k, r in rows.items() if r["grid"] is None)
    outside = next(k for k, r in rows.items() if r["grid"] is not None and not data["samples"][r["grid"]]["scenes"])
    require(len(rows) == 7595 and len(keys) == 263, "unexpected record or proximity denominator")
    tests = 0
    for radius in (1000, 250, 500, 2000, 5000):
        page.select_option("#radius", str(radius))
        s = data["summary"]["sensitivity"][str(radius)]
        actual = page.locator("#sensitivityRows .selected td").all_text_contents()
        require([int(n) for n in actual[1:]] == [s[k] for k in
                ("points", "records", "repeat", "complexes", "multiple", "links", "shared")],
                "national comparison differs from source replay")
        cases = (list(rows) if radius == 1000 else keys) if exhaustive else [unlocated, outside, HOME, "lmop:2421"]
        for i in range(0, len(cases), 48):
            batch = cases[i:i+48]
            read = page.eval_on_selector("#query", """(input,ids)=>ids.map(id=>{
                input.value=id;input.dispatchEvent(new Event('input'));
                const get=k=>document.getElementById(k),m=get("metrics");
                return [get("card").dataset.key,[...m.querySelectorAll("strong")].map(e=>e.textContent==="—"?null:Number(e.textContent)),
                        [...get("observation").options].map(o=>o.value).sort((a,b)=>a-b),get("timeline").querySelectorAll(".pass").length,!get("mapArea").hidden]
            })""", batch)
            for key, row in zip(batch, read, strict=True):
                require(row == expect(data, key, radius), "record differs at "+key+" using "+str(radius)+" m")
                tests += 1
    return tests


def gallery(page, data, exhaustive):
    page.click("#reset")
    page.select_option("#cohort", "gallery")
    labels = sorted(data["plumes"], key=int) if exhaustive else ["323", "3114", "3634", "5255"]
    require(len(data["plumes"]) == 663, "changed plume denominator")
    for i in range(0, len(labels), 32):
        batch = labels[i:i+32]
        actual = page.eval_on_selector("#query", """async (input,ids)=>{
          const read=[];
          for(const id of ids){
            input.value=id;input.dispatchEvent(new Event('input'));
            const img=document.getElementById("quicklook");await img.decode();
            const c=document.getElementById("map");
            read.push([document.getElementById("observations").dataset.plume,
                      img.naturalHeight>0&&img.naturalWidth>0,+c.dataset.vertices,
                      Array.from(document.querySelectorAll("#other [data-key]"),b=>b.dataset.key).sort()])
          }
          return read
        }""", batch)
        for k, found in zip(batch, actual, strict=True):
            plume = data["plumes"][k]
            ids = sorted(n for n, d in plume["candidates"].items() if d <= 1000000)
            require(found == [k, True, len(plume["ring"]), ids], "incorrect complex, image or records for "+k)
    return len(labels)


def phone_checks(page, entry, data):
    setup(page, entry, data)
    page.tap("#map", position=dict(x=40, y=70))
    require(" m from " in page.text_content("#pointer"), "touch probe did not move")
    page.tap("#previous")
    require(page.get_attribute("#observations", "data-plume") == "5425", "mobile navigation failed")
    page.tap("#filters summary")
    page.select_option("#cohort", "missing")
    require(page.is_hidden("#mapArea") and page.is_hidden("#preview"), "missing coordinates acquired a map")
    page.goto(entry.with_name("plumes.html").as_uri()+"#missing-program")
    page.wait_for_selector("#message")
    require(page.is_hidden("#card"), "unknown deep link opened a different point")


def run(args):
    from playwright.sync_api import Error, sync_playwright
    receipt = atlas_release.verify(args.root, args.expect)
    entry = args.root.absolute() / "current/index.html"
    pin = receipt["views"]["plumes"]["pin"]
    data = assets.src.debris.decode_json(payload.verified(entry.with_name("plumes.json"), pin, assets.LIMIT),
                                        "plume browser study")
    errors, external = [], []

    def watch(page):
        page.set_default_timeout(45000)
        page.on("pageerror", lambda e: errors.append(str(e)))
        page.on("request", lambda r: external.append(r) if not r.url.startswith(("file:", "data:", "blob:")) else None)
        return page

    try:
        with sync_playwright() as pw:
            with pw.chromium.launch(channel="chrome", headless=True, args=["--disable-background-networking",
                                                                         "--mute-audio"]) as browser:
                page = watch(browser.new_page(viewport=dict(width=1420, height=938), offline=True))
                interactions(page, entry, data)
                inspected = population(page, data, args.all)
                shown = gallery(page, data, args.all)
                phone = watch(browser.new_page(viewport=dict(width=390, height=844), has_touch=True, is_mobile=True,
                                                offline=True))
                phone_checks(phone, entry, data)
    except Error as exc:
        raise ValueError(str(exc)[:500]) from exc
    require(not errors and not external, "page errors or external requests in EMIT view")
    require(atlas_release.verify(args.root, args.expect) == receipt, "edition changed during replay")
    return dict(release=args.expect, plumes=shown, record_radius_checks=inspected, page_errors=len(errors),
                external_requests=len(external), export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    parser.add_argument("--all", action="store_true", help="Check every record, close pair, radius and plume preview")
    sys.exit(payload.run(lambda: assets.src.debris.checked(lambda: run(parser.parse_args()))))
