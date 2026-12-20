"""Acquire one EIA, RCRAInfo or isolated MassDEP release. All subsequent use is offline."""
import argparse
from datetime import datetime, timezone
import hashlib
import io
import os
from pathlib import Path
import sys
import xml.etree.ElementTree as ET
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from admission import canonical, require
import debris
import payload
import refresh
import stage
from lmop import NS

# Only process these audited workbook, CSV and shapefile layouts. Retain changed
# downloads for review, without interpreting a new release as the pinned one.
SHA = {
    "br-2025": "e9480ac07c37d86a450b433c86abd4d932059923bb5214e867926e3b3eec7b66",
    "br-2023": "c6111f348c621a04c6cc97bacae0505926762cc3dd85b784e6034d2c16a58866",
    "eia860-2025": "2b27929d26cc1da9ad6a530da1cac6718cd8496098ee560c4d47cfffd96d08ba",
    "eia923-2025": "1bff7092a86f6678c069c986829da5a23104048fc1aafb65b0776e3c904284de",
    "eia860-2024": "0aaae04812cd4ab87a3e346bdf93848a3cc15053fd4dc2a4cf82d2aeac95f12b",
    "eia923-2024": "272055f2d748f6486fc3076abd5a40ec736dbff45458bdb4c895761278c50f2b",
    "eia860-2023": "1447e23e608bea1523961542a90eb93ea86715067a37f211282541461049b46f",
    "eia923-2023": "f96326c003bcdc0534144718c96fa8c31f803190e92b936b97d210db27acc557",
    "ma-master": "281d62263a17760a7e9cba9df56244ac2786255c1f662e861e72ca4ea0c20eaf",
    "ma-shapes": "97a8ec6fe0a806545d055db01b6960600d46cd390bf21a277767096e92946233",
    "ma-mrf": "cb4882223411d23e8a33ff5d43f94e83d5bbe1ab40398768119d52739c89570e",
}


def sheet(content, number):
    """Read cached cells from an admitted release without interpreting formulas."""
    with zipfile.ZipFile(io.BytesIO(content)) as book:
        strings = []
        if "xl/sharedStrings.xml" in book.namelist():
            strings = ["".join(t.text or "" for t in s.iter(NS+"t"))
                       for s in ET.fromstring(book.read("xl/sharedStrings.xml"))]
        with book.open(f"xl/worksheets/sheet{number}.xml") as stream:
            last = 0
            for _, row in ET.iterparse(stream):
                if row.tag != NS+"row":
                    continue
                n = int(row.attrib["r"])
                require(n > last, "repeated or reordered worksheet row")
                last = n
                fields = {}
                for c in row.findall(NS+"c"):
                    col = c.attrib["r"].rstrip("0123456789")
                    require(col.isascii() and col.isalpha() and col.isupper() and col + str(n) == c.attrib["r"]
                            and col not in fields, "duplicate or misplaced cell")
                    value = c.findtext(NS+"is/"+NS+"t" if c.get("t") == "inlineStr" else NS+"v")
                    if value is not None:
                        if c.get("t") == "s":
                            require(value.isdigit() and int(value) < len(strings), "invalid shared string")
                            value = strings[int(value)]
                        fields[col] = value
                row.clear()
                if fields:
                    yield n, fields

YEARS = (2025, 2024, 2023)
BR_YEARS = (2025, 2023)
BR_ROOT = "https://s3.amazonaws.com/rcrainfo-ftp/Production/CSV-2026-12-13T03-00-04-0500/BR/"
FEEDS = {
    "rcra": {f"br-{y}": BR_ROOT + f"BR_REPORTING_{y}/BR_REPORTING_{y}.zip" for y in BR_YEARS},
    "eia": {f"eia{form}-{year}": f"https://www.eia.gov/electricity/data/eia{form}/"
            + ("archive/" if year < 2025 else "") + "xls/"
            + ("eia860" if form == 860 else "f923_") + f"{year}.zip"
            for year in YEARS for form in (860, 923)},
    "massdep": {
        "ma-master": "https://www.mass.gov/doc/master-list-of-solid-waste-facilities-in-massachusetts-august-2026/download",
        "ma-shapes": "https://s3.us-east-1.amazonaws.com/download.massgis.digital.mass.gov/shapefiles/state/solidwaste.zip",
        "ma-mrf": "https://www.mass.gov/doc/material-recovery-facility-data-2025/download",
    },
}


def now():
    return datetime.now(timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")


def inventory(scope):
    return [key + ext for key in FEEDS[scope] for ext in (".warc.gz", ".cdx")]


def receipt(scope, files, cut):
    return canonical(dict(format="fwaste-operations-v1", scope=scope, isolated=scope == "massdep",
                          export_authorized=False, received_at=cut, files=files))


def read(scope, directory, pin):
    manifest = directory / "observation.json"
    require(not directory.is_symlink() and manifest.is_file() and not manifest.is_symlink(), "missing manifest")
    raw = payload.verified(manifest, pin, 8192)
    data = debris.decode_json(raw, "observation")
    if data.get("scope") != scope:
        raise payload.Refusal(252, 7, "wrong source lane", "Use the receipt and store for this source only.")
    files, cut = data["files"], data["received_at"]
    require(raw == receipt(scope, files, cut) and set(files) == set(inventory(scope))
            and datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z" == cut <= now(),
            "invalid operations manifest")
    prior = ""
    pages = {}
    for key, url in FEEDS[scope].items():
        warc, cdx = key + ".warc.gz", key + ".cdx"
        require(all((directory / f).is_file() and not (directory / f).is_symlink() for f in (warc, cdx)),
                "missing or linked capture")
        page, = stage.responses(key, (directory / warc, files[warc], directory / cdx, files[cdx]))
        require(page["url"] == url and page["status"] == 200 and prior <= page["date"] <= cut
                and page["body"].startswith(b"PK\x03\x04"), "unexpected response for " + key)
        if page["sha256"] != SHA[key]:
            refresh.drift("different release for " + key)
        prior = page["date"]
        pages[key] = page
    return cut, pages


def capture(scope, directory):
    directory.mkdir(mode=0o700)
    for key, url in FEEDS[scope].items():
        refresh.fetch(directory, key, [url])
    return seal(scope, directory)


def seal(scope, directory):
    """Bind the complete WARC/CDX pairs and check the release before returning a receipt."""
    files = {name: refresh.sha(directory / name) for name in inventory(scope)}
    raw = receipt(scope, files, now())
    with (directory / "observation.json").open("xb") as out:
        out.write(raw)
        out.flush()
        os.fsync(out.fileno())
    pin = hashlib.sha256(raw).hexdigest()
    cut, pages = read(scope, directory, pin)
    return dict(scope=scope, pin=pin, known_from=cut, pages=len(pages), isolated=scope == "massdep",
                export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("scope", choices=FEEDS)
    parser.add_argument("--fetch", required=True, type=Path, metavar="NEW_DIRECTORY")
    args = parser.parse_args()
    sys.exit(payload.run(lambda: debris.checked(lambda: capture(args.scope, args.fetch))))
