"""Exercise an actual file-URL pointer change with a scratch successor and a missing marker."""
import argparse
import os
from pathlib import Path
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import atlas_release as atlas
import atlas_watch
from atlas_release import assets, payload, require


def route(browser, scratch, source, views, trigger):
    # The first tab uses a real installed or staged study. The next pointer is strictly a test page.
    # Only the pointer created here moves. Both targets and all scratch files remain available.
    folder = Path(tempfile.mkdtemp(prefix="switch-", dir=scratch))
    assets.private(folder/"README.md", b"Scratch switch test only. The target is a reduced test page. "
                   b"Use data/atlas/current/index.html in the original project.\n")
    pointer = folder / "current"
    pointer.symlink_to(source)
    after = folder / "test-landing"
    after.mkdir(mode=0o700)
    files = {"index.html": atlas.landing({k: views[k] for k in ("national", "massachusetts")})}
    next_key = atlas_watch.bind(files)
    for name, raw in files.items():
        assets.private(after/name, raw)
    no_marker = folder / "no-marker"
    no_marker.mkdir(mode=0o700)
    missing = trigger == "visibility"
    pending = folder / "pending"
    pending.symlink_to(no_marker if missing else after)
    errors = []
    with browser.new_context(offline=True, viewport=dict(width=390 if missing else 1400, height=890)) as context:
        page = context.new_page()
        page.on("pageerror", lambda e: errors.append(e))
        page.on("request", lambda r: errors.append(r) if not r.url.startswith("file:") else None)
        page.goto((pointer / ("index.html" if missing else "dispatch.html")).as_uri(), timeout=90000)
        page.wait_for_function("document.documentElement.dataset.selectionState==='matched'")
        before = page.evaluate("document.documentElement.dataset.selection")
        require(page.inner_text("#edition") == "CANDIDATE" and before != next_key, "stale test setup")
        require(pointer.is_symlink() and pointer.readlink() == source, "scratch selection changed")
        if trigger == "pageshow":
            page.evaluate("window.dispatchEvent(new PageTransitionEvent('pagehide',{persisted:true}))")
        os.replace(pending, pointer)
        if trigger == "pageshow":
            page.evaluate("window.dispatchEvent(new PageTransitionEvent('pageshow',{persisted:true}))")
        elif trigger == "focus":
            page.evaluate("window.dispatchEvent(new Event('focus'))")
        elif missing:
            page.evaluate("document.dispatchEvent(new Event('visibilitychange'))")
        else:
            require(trigger == "timer", "unknown switch exercise")
            # No prompt, synthetic tick or background tab. Wait for the next real marker check.
        modal = page.locator("#editionChanged")
        modal.wait_for(state="visible", timeout=95000 if trigger == "timer" else 30000)
        page.keyboard.press("Escape")
        expected = "cannot confirm" if missing else "different edition"
        require(page.inner_text("#edition") == "REOPEN" and expected in modal.inner_text()
                and page.evaluate("document.documentElement.dataset.selectionState==='reopen'"
                                  " && document.querySelector('#editionChanged').matches(':modal')"
                                  " && document.documentElement.scrollWidth<=innerWidth"),
                "retired tab remained usable")
        if missing:
            # Restore a readable destination as an operator would after an interrupted local install.
            restored = folder / "restored"
            restored.symlink_to(after)
            os.replace(restored, pointer)
        modal.locator("a").click()
        page.wait_for_url(lambda url: "/current/index.html?reopen=" in url)
        page.wait_for_function("document.documentElement.dataset.selectionState==='matched'")
        require(page.evaluate("document.documentElement.dataset.selection") == next_key and not errors
                and page.inner_text("#edition") == "CANDIDATE" and not page.locator("#editionChanged").count(),
                "reopen failed to bring in the selected marker")
    return dict(original=before, reopened=next_key, missing=missing, trigger=trigger)


def run(args):
    from playwright.sync_api import Error, sync_playwright
    receipt = atlas.verify(args.root, args.expect)
    folder = args.root.absolute() / "releases" / args.expect
    scratch = args.scratch.resolve(strict=True)
    require(not scratch.is_relative_to(args.root.resolve()), "scratch must be outside the release store")
    try:
        with sync_playwright() as playwright:
            with playwright.chromium.launch(channel="chrome", headless=True, args=[
                    "--disable-background-networking"]) as browser:
                runs = [route(browser, scratch, folder, receipt["views"], trigger)
                        for trigger in ("focus", "visibility", "pageshow", "timer")]
    except Error as exc:
        raise ValueError("offline edition switch failed "+str(exc)[:300]) from exc
    require(receipt == atlas.verify(args.root, args.expect), "selection changed outside scratch")
    return dict(release=args.expect, scratch_tests=runs, installed_pointer_moved=False, export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=Path("data/atlas"))
    parser.add_argument("--expect", required=True)
    parser.add_argument("--scratch", type=Path, required=True)
    options = parser.parse_args()
    sys.exit(payload.run(lambda: assets.src.debris.checked(lambda: run(options))))
