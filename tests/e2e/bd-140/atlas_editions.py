"""Check both paths to every installed or staged atlas page in real offline Chrome."""
import argparse
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release as atlas
from atlas_release import payload, require

READY = {"terrain": "#model[data-vertices]", "relief": "#model[data-vertices]", "airspace": "#selection",
         "lidar": "#model[data-count]", "methane": "#timeline svg", "plumes": "#card[data-key]"}


def route(page, entry, views, label, *, historical=False):
    page.set_default_timeout(30000)
    page.set_default_navigation_timeout(90000)
    page.goto(entry.as_uri())
    def marker():
        if "dispatch" in views and label != "SNAPSHOT":
            page.wait_for_function("document.documentElement.dataset.selectionState==='matched'", timeout=55000)
            return page.evaluate("document.documentElement.dataset.selection")
        return None
    expected_marker = marker()
    require(page.inner_text("#edition") == label, "wrong landing label")
    # The first editions had a snapshot label and no separate archive banner.
    if historical:
        require(label == "SNAPSHOT", "retained version presented as current")
    if not historical or page.locator("#archive").count():
        require(page.is_visible("#archive") == (label != "CURRENT"), "wrong landing warning")
    if label == "CANDIDATE":
        require("Staged copy" in page.inner_text("#archive"), "unmarked rehearsal")
    links = page.locator("article a, aside a, section a").evaluate_all("nodes=>nodes.map(a=>a.getAttribute('href'))")
    require(sorted(links) == sorted(name+".html" for name in views), "wrong study links")
    for name in sorted(views):
        page.click(f'a[href="{name}.html"]')
        expected = entry.with_name(name+".html").as_uri()
        page.wait_for_url(lambda url: url.partition("#")[0] == expected)
        # A static snapshot placeholder is visible while the embedded 3D modules load.
        if name in READY:
            page.wait_for_selector(READY[name], timeout=55000)
        if name in atlas.STUDIES:
            page.locator('body[data-ready="true"]').wait_for(state="attached", timeout=55000)
        require(marker() == expected_marker, name+" has a different edition marker")
        token = "#stamp" if name in {"weather", "national", "massachusetts"} else "#edition"
        page.wait_for_function("s=>document.querySelector(s)?.textContent.trim().length>0", arg=token)
        actual = page.text_content(token).strip().split()[0].upper()
        require(actual == label, name+" shows "+actual+" instead of "+label)
        if name in {"national", "massachusetts", "weather", "plumes", "methane"}:
            require(views[name]["pin"][:8] in page.text_content(token), name+" stamp lost its input")
        if name in atlas.STUDIES:
            require(page.is_visible("#archived") == (label != "CURRENT"),
                    name+" archive warning conflicts with "+label)
            require(views[name]["pin"][:12] in page.text_content("#pin"), name+" lost its input digest")
            if label == "CANDIDATE":
                require("Staged copy" in page.inner_text("#archived"), "study shows snapshot warning for rehearsal")
        require(page.is_hidden("#error"), "study error in "+name)
        page.locator('a[href="index.html"]').first.click()
        page.wait_for_url(entry.as_uri())
        require(page.inner_text("#edition") == label, name+" returned to another edition")
    return 1+len(views)


def retained(page, root, releases):
    """Check each older release by digest, without requiring the older software to equal today's."""
    checked = {}
    for digest in releases:
        manifest = atlas.inspect(root, digest)
        entry = root.absolute() / "releases" / digest / "index.html"
        checked[digest] = route(page, entry, manifest["views"], "SNAPSHOT", historical=True)
        require(manifest == atlas.inspect(root, digest), "snapshot changed while open")
    return checked


def run(opts):
    from playwright.sync_api import Error, sync_playwright
    receipt = atlas.verify(opts.root, opts.expect)
    require(receipt["edition"] == opts.role, "unexpected selected edition role")
    checked, errors, older = {}, [], {}
    snapshots = atlas.editions(opts.root, opts.expect)["snapshots"] if opts.history else []
    try:
        with sync_playwright() as pw, pw.chromium.launch(channel="chrome", headless=True, args=[
                "--disable-background-networking", "--enable-unsafe-swiftshader"]) as browser:
            for label, directory in [(opts.role, opts.root/"current"), ("SNAPSHOT", opts.root/"releases"/opts.expect)]:
                page = browser.new_page(offline=True, reduced_motion="reduce", viewport=dict(width=1440, height=1000))
                page.on("pageerror", lambda e: errors.append(str(e)[:120]))
                page.on("request", lambda r: None if r.url.startswith(("file:", "blob:")) else errors.append("external"))
                page.on("console", lambda m: errors.append(m.type) if m.type == "error" else None)
                checked[label] = route(page, directory.absolute()/"index.html", receipt["views"], label)
                if label == "SNAPSHOT" and snapshots:
                    older = retained(page, opts.root, [m["release"] for m in snapshots])
                page.close()
    except Error as exc:
        raise ValueError("Chrome failed an edition check "+str(exc)[:360]) from exc
    require(not errors and receipt == atlas.verify(opts.root, opts.expect),
            "browser errors, external requests or changed edition")
    if opts.history:
        require(snapshots == atlas.editions(opts.root, opts.expect)["snapshots"], "retained editions changed")
    return dict(release=opts.expect, checked=checked, older=older, page_errors=0, external_requests=0,
                export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    parser.add_argument("--role", choices=("CURRENT", "CANDIDATE"), required=True)
    parser.add_argument("--history", action="store_true", help="also open all older snapshots by digest")
    sys.exit(payload.run(lambda: run(parser.parse_args())))
