"""Freeze NOAA GHCN-Daily station metadata, flag definitions and two full observation years."""
import argparse
from datetime import datetime
import hashlib
from hmac import compare_digest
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

ROOT = "https://www.ncei.noaa.gov/pub/data/ghcn/daily/"
RELEASE = {
    "ghcn-readme": ("readme.txt", "0e4e6f0e6947cf1add884c328a01760f31c56ef5fb86b85ed57dd5dc4c4aeaa6"),
    "ghcn-fields": ("by_year/readme-by_year.txt", "645e3d8a7573f734e595187d24287551ad5a58b6f4719a444b1a0d1a1d0af1a5"),
    "ghcn-stations": ("ghcnd-stations.txt", "c0269123866a93632092b211a78aa8263a48ebcf8636e361b80351d1b6822056"),
    "ghcn-2024": ("by_year/2024.csv.gz", "09277ff2993b6964906dc87c2a549b9a148fc0e6651c94c1cdf9f41826b9ba89"),
    "ghcn-2025": ("by_year/2025.csv.gz", "9544589fcf489159cda77dbbae217a52c1932ce4a2d743e036335f23fec64f3d"),
}
FILES = [name+ext for name in RELEASE for ext in (".warc.gz", ".cdx")]


def manifest(files, stamp):
    return canonical(dict(format="fwaste-ghcn-daily-v1", export_authorized=False, files=files, received_at=stamp))


def read(folder, pin):
    path = folder/"observation.json"
    require(not folder.is_symlink() and path.is_file() and not path.is_symlink(), "missing NOAA receipt")
    raw = payload.verified(path, pin, 8192)
    meta = debris.decode_json(raw, "NOAA receipt")
    files, cut = meta["files"], meta["received_at"]
    require(manifest(files, cut) == raw and set(files) == set(FILES)
            and datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z" == cut <= now(),
            "incomplete NOAA observation")
    return files, cut


def pages(folder, files, cut):
    last = ""
    for key, (path, digest) in RELEASE.items():
        w, c = key+".warc.gz", key+".cdx"
        require(all((folder/f).is_file() and not (folder/f).is_symlink() for f in (w, c)),
                "missing or linked NOAA capture")
        page, = stage.responses(key, (folder/w, files[w], folder/c, files[c]))
        require(page["url"] == ROOT+path and page["status"] == 200 and last <= page["date"] <= cut,
                "wrong NOAA response for "+key)
        if not compare_digest(page["sha256"], digest):
            refresh.drift("review new NOAA release for "+key)
        last = page["date"]
        yield key, page
        del page


def seal(folder):
    raw = manifest({name: refresh.sha(folder/name) for name in FILES}, now())
    with (folder/"observation.json").open("xb") as out:
        out.write(raw)
        out.flush()
        os.fsync(out.fileno())
    pin = hashlib.sha256(raw).hexdigest()
    files, cut = read(folder, pin)
    return dict(pin=pin, known_from=cut, pages=sum(1 for _ in pages(folder, files, cut)), export_authorized=False)


def capture(folder):
    folder.mkdir(mode=0o700)
    for name, (path, _) in RELEASE.items():
        refresh.fetch(folder, name, [ROOT+path])
    return seal(folder)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fetch", type=Path, required=True, metavar="NEW_DIRECTORY")
    args = parser.parse_args()
    sys.exit(payload.run(lambda: debris.checked(lambda: capture(args.fetch))))
