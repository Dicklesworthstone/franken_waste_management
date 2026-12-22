"""Freeze a pinned NOAA GHCN-Daily or Cooperative Observer Hourly Precipitation release."""
import argparse
from dataclasses import dataclass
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


@dataclass(frozen=True)
class Product:
    format: str
    root: str
    release: dict

    @property
    def files(self):
        return [name+ext for name in self.release for ext in (".warc.gz", ".cdx")]


DAILY = Product("fwaste-ghcn-daily-v1", ROOT, RELEASE)
HOURLY = Product("fwaste-coop-hpd-v2r02", "https://www.ncei.noaa.gov/data/coop-hourly-precipitation/v2/", {
    "hpd-guide": ("doc/readme.csv.txt", "03d014d8b71f99e4b429ea6036de55fee02e58e7d0fd10e98187ea748297aeaa"),
    "hpd-stations": ("archive/HPD_v02r02_stationinv_c20261208.csv.gz",
                     "de44e76c2cec62bcff853f8313c87fe95b7d6024e98461db6adb9f22ac004558"),
    "hpd-hourly": ("archive/HPD_v02r02_POR_s19400101_e20261112_c20261208.tar.gz",
                   "702a6f8830daca75790c44e7f0da65bcb6d72f61ce40947fc63b204257bad930"),
})


def manifest(files, stamp, product=DAILY):
    return canonical(dict(format=product.format, export_authorized=False, files=files, received_at=stamp))


def read(folder, pin, product=DAILY):
    path = folder/"observation.json"
    require(not folder.is_symlink() and path.is_file() and not path.is_symlink(), "missing NOAA receipt")
    raw = payload.verified(path, pin, 8192)
    meta = debris.decode_json(raw, "NOAA receipt")
    files, cut = meta["files"], meta["received_at"]
    require(isinstance(files, dict) and manifest(files, cut, product) == raw and set(files) == set(product.files)
            and datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z" == cut <= now(),
            "incomplete NOAA observation")
    return files, cut


def pages(folder, files, cut, product=DAILY):
    last = ""
    for key, (path, digest) in product.release.items():
        w, c = key+".warc.gz", key+".cdx"
        require(all((folder/f).is_file() and not (folder/f).is_symlink() for f in (w, c)),
                "missing or linked NOAA capture")
        page, = stage.responses(key, (folder/w, files[w], folder/c, files[c]))
        require(page["url"] == product.root+path and page["status"] == 200 and last <= page["date"] <= cut,
                "wrong NOAA response for "+key)
        if not compare_digest(page["sha256"], digest):
            refresh.drift("review new NOAA release for "+key)
        last = page["date"]
        yield key, page
        del page


def seal(folder, product=DAILY):
    require(folder.is_dir() and not folder.is_symlink()
            and all((folder/name).is_file() and not (folder/name).is_symlink() for name in product.files),
            "missing or linked NOAA capture")
    files = {name: refresh.sha(folder/name) for name in product.files}
    cut = now()
    count = sum(1 for _ in pages(folder, files, cut, product))
    raw = manifest(files, cut, product)
    with (folder/"observation.json").open("xb") as out:
        out.write(raw)
        out.flush()
        os.fsync(out.fileno())
    pin = hashlib.sha256(raw).hexdigest()
    read(folder, pin, product)
    return dict(pin=pin, known_from=cut, pages=count, export_authorized=False)


def capture(folder, product=DAILY):
    folder.mkdir(mode=0o700)
    for name, (path, _) in product.release.items():
        refresh.fetch(folder, name, [product.root+path])
    return seal(folder, product)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--network", choices=("daily", "hourly"), default="daily")
    parser.add_argument("--fetch", type=Path, required=True, metavar="NEW_DIRECTORY")
    args = parser.parse_args()
    sys.exit(payload.run(lambda: debris.checked(
        lambda: capture(args.fetch, HOURLY if args.network == "hourly" else DAILY))))
