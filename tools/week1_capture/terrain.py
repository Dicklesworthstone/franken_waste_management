"""Capture and authenticate the seven 1/3 arc-second 3DEP tiles covering the MassGIS study."""
import argparse
from datetime import datetime
import hashlib
import os
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
from admission import canonical, require
import debris
from operations import now
import payload
import refresh
import stage

ROOT = "https://prd-tnm.s3.amazonaws.com/StagedProducts/Elevation/13/TIFF/current/"
SHA = {
    "n42w070": "c113d511e269edbbc99d5b6eb7840a533b52e04f8c8930c50082e91dda4cebf3",
    "n42w071": "2305a2bbe3f6a0d6cc8f0ec275c4094eda9cce685d3b0ed02742dec977d80d18",
    "n42w072": "93b981ba78732e549f606b394a4593eeaafc2cbab65c3abd5921f029d9205023",
    "n43w071": "104d96bba5229b2ddf7122f510329b0ccbe8315737bc112110f707d33e78589c",
    "n43w072": "a744485fe14c8d236de9125472a527ada76171551bb7a464fa32375ec001c7ad",
    "n43w073": "9a9f6aedb09eda57355f852f6299c4a5feca5ccdcd881ce9e79dd4ca080f4996",
    "n43w074": "ab1c6e53cda85dcd83afd036f66d4966254afd7f1fe261d63314f75bdda843d9",
}
FILES = [key+ext for key in SHA for ext in (".warc.gz", ".cdx")]


def url(key):
    return ROOT + key + "/USGS_13_" + key + ".tif"


def receipt(files, cut):
    return canonical(dict(format="fwaste-3dep-v1", export_authorized=False, received_at=cut, files=files))


def read(directory, pin):
    manifest = directory / "observation.json"
    require(not directory.is_symlink() and not manifest.is_symlink(), "linked terrain capture")
    raw = payload.verified(manifest, pin, 8192)
    data = debris.decode_json(raw, "3DEP observation")
    files, cut = data["files"], data["received_at"]
    require(raw == receipt(files, cut) and set(files) == set(FILES)
            and datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z" == cut <= now(),
            "invalid 3DEP manifest")
    return cut, files


def pages(directory, files, cut):
    previous = ""
    for key, sha in SHA.items():
        warc, cdx = key+".warc.gz", key+".cdx"
        require(all((directory / f).is_file() and not (directory / f).is_symlink() for f in (warc, cdx)),
                "missing or linked 3DEP source")
        page, = stage.responses(key, (directory / warc, files[warc], directory / cdx, files[cdx]))
        require(page["url"] == url(key) and page["status"] == 200 and previous <= page["date"] <= cut,
                "wrong 3DEP response for "+key)
        if page["sha256"] != sha:
            refresh.drift("different 3DEP vintage for "+key)
        previous = page["date"]
        yield key, page
        del page


def seal(directory):
    files = {name: refresh.sha(directory / name) for name in FILES}
    raw = receipt(files, now())
    with (directory / "observation.json").open("xb") as out:
        out.write(raw)
        out.flush()
        os.fsync(out.fileno())
    pin = hashlib.sha256(raw).hexdigest()
    cut, files = read(directory, pin)
    count = sum(1 for _ in pages(directory, files, cut))
    return dict(pin=pin, known_from=cut, tiles=count, export_authorized=False)


def capture(directory):
    directory.mkdir(mode=0o700)
    for key in SHA:
        refresh.fetch(directory, key, [url(key)])
    return seal(directory)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fetch", required=True, type=Path, metavar="NEW_DIRECTORY")
    args = parser.parse_args()
    sys.exit(payload.run(lambda: debris.checked(lambda: capture(args.fetch))))
