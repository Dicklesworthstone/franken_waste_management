"""Rebind an intact atlas to a new selection without re-creating its large unchanged studies."""

import os
import subprocess
import sys
from hashlib import sha256
from hmac import compare_digest

import atlas_watch
import capacity_pages
import us_assets as assets
from us_assets import canonical, payload, require


def digest(content):
    return sha256(content).hexdigest()


def original(page, key):
    """Recover the pre-guard page only if today's insertion reproduces every byte."""
    atlas_watch.marker(key)
    token = key.encode()
    script = b"<script>" + atlas_watch.script().replace(b"__SELECTION__", token) + b"</script>\n"
    policy = b"style-src 'unsafe-inline'"
    require(page.count(token) == 1 and page.count(script) == 1, "ambiguous or different tab guard")
    raw = page.replace(script, b"", 1).replace(policy + b" 'self'", policy, 1)
    require(compare_digest(atlas_watch.insert(raw, key), page), "unrecognized page binding")
    return digest(raw), page.index(token)


def clone(source, target):
    """Prefer independent copy-on-write files on the Mac. Never write through a link to the source."""
    require(source.is_file() and not source.is_symlink(), "missing or linked source")
    require(not target.is_symlink() and not target.exists(), "expected a fresh output path")
    if sys.platform == "darwin" and source.stat().st_dev == target.parent.stat().st_dev:
        try:
            subprocess.run(
                ["/bin/cp", "-c", "-n", str(source.absolute()), str(target.absolute())],
                check=True,
                timeout=45,
            )
        except subprocess.SubprocessError as exc:
            raise ValueError("could not clone the retained study") from exc
    else:
        with source.open("rb") as stream:
            content = stream.read(2 * assets.LIMIT + 1)
        require(len(content) <= 2 * assets.LIMIT, "oversized retained study")
        assets.private(target, content)
    require(
        target.is_file()
        and not target.is_symlink()
        and target.stat().st_nlink == 1
        and not target.samefile(source),
        "shared, linked or missing output",
    )
    target.chmod(0o600)


def bind(folder, base, views, additions):
    """Make the same manifest as a full package, and prepare only the changed bytes for the installer."""
    require(not capacity_pages.NAMES.intersection(base["views"]), "base already includes capacity studies")
    require(
        set(additions) == {"index.html", "capacity.json", "capacity.html", "intake.json", "intake.html"}
        and set(views) == set(base["views"]) | capacity_pages.NAMES
        and all(canonical(views[k]) == canonical(v) for k, v in base["views"].items()),
        "unexpected capacity extension or changed parent",
    )
    capacity_pages.check_inputs(views)
    old = base["selection"]
    atlas_watch.marker(old)
    files = base["files"]
    hashes, offsets = {}, {}
    for name, pin in files.items():
        require("/" not in name and "\\" not in name and name not in {"", ".", ".."}, "invalid atlas filename")
        if name.endswith(".html"):
            raw = payload.verified(folder / name, pin, 2 * assets.LIMIT)
            hashes[name], offsets[name] = original(raw, old)
        elif name.endswith(".json"):
            hashes[name] = pin
        else:
            require(name == "edition.css" and digest(atlas_watch.marker(old)) == pin, "different tab marker")
    require(
        compare_digest(digest(canonical(hashes) + atlas_watch.script()), old), "base selection does not replay"
    )
    hashes.update({k: digest(v) for k, v in additions.items()})
    new = digest(canonical(hashes) + atlas_watch.script())
    fresh = {k: atlas_watch.insert(v, new) if k.endswith(".html") else v for k, v in additions.items()}
    fresh["edition.css"] = atlas_watch.marker(new)
    require(all(len(v) <= 2 * assets.LIMIT for v in fresh.values()), "oversized new page")
    inherited = sorted(files.keys() - fresh.keys())
    result = {k: digest(v) for k, v in fresh.items()}
    for name in inherited:
        if name not in offsets:
            result[name] = files[name]
            continue
        raw = payload.verified(folder / name, files[name], 2 * assets.LIMIT)
        result[name] = digest(raw.replace(old.encode(), new.encode(), 1))

    def write(stage):
        for name in inherited:
            path = stage / name
            clone(folder / name, path)
            if name in offsets:
                with path.open("r+b") as stream:
                    stream.seek(offsets[name])
                    require(stream.read(len(old)) == old.encode(), "source selection changed during preparation")
                    stream.seek(offsets[name])
                    stream.write(new.encode())
                    stream.flush()
                    os.fsync(stream.fileno())
            payload.verified(path, result[name], 2 * assets.LIMIT)
        for name, content in fresh.items():
            assets.private(stage / name, content)

    return canonical(dict(base, files=result, views=views, selection=new)), write
