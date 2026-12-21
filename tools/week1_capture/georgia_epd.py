"""One reviewed Georgia EPD register plus the 2013–2025 capacity and 2003–2025 quarterly files."""
import argparse
from datetime import datetime
import hashlib
from html.parser import HTMLParser
import os
from pathlib import Path
import re
import sys
import time

sys.path.insert(0, str(Path(__file__).resolve().parent))
from admission import canonical, require
import debris
import operations
import payload
import refresh
import stage

SCOPE = "ga.epd"
ROOT = "https://epd.georgia.gov"
LISTING = ROOT + "/about-us/land-protection-branch/solid-waste/regulated-solid-waste-facilities"
REGISTER = ROOT + "/media/148276/download"
DESTINATION = ROOT + "/document/document/apr-2026-regulated-solid-waste-facilitiesxlsx/download"
REGISTER_SHA = "2f575912147817647469dcfb66cc2ca125736409cc2c570ec621df5a5511fd05"
# Pin each source file, including the two similar but different 2019–2020 workbooks.
# The listing itself can change outside its report links. Its exact bytes are in the sealed WARC.
FILES = {
    "ga-cap-2025": ("2025-landfill-remaining-capacityxlsx",
                     "1ea9ccee7814779cdf73c32e9b0b0ca4d9d0a175fb76f140f076f15642ab2bec"),
    "ga-cap-2024": ("2024-landfill-remaining-capacityxlsx",
                     "6a164374a9afb51397ab9741167ac868f4a7310e0f58402252a3c112f30f1d20"),
    "ga-cap-2023": ("2023-landfill-remaining-capacityxlsx",
                     "d9a9398e8fab74040aefe7f326dc998957125ae7b7ee620ef599df2c6f655794"),
    "ga-cap-2022": ("2022-landfill-remaining-capacity-xlsx",
                     "eda1c6eadfdc2e7990a83e52a582583360a330546c30ee350733d8ab47d4c6f0"),
    "ga-cap-2021": ("2021-landfill-remaining-capacityxlsx",
                     "c0db39554dca4557a5f371a65b3661a4f370c43f7e7a130b1b776b2e864251a6"),
    "ga-cap-2020": ("2020-remaining-capacity-reports",
                     "68147b0f9e53e62c88a6dc5383e32b9f670c468bfff2720a6a8131c075e1b645"),
    "ga-cap-2019": ("2019-remaining-capacity-reports",
                     "ab123325a412aa8eb787209d462f895b61ad2f2f7d5da6921241f43b31a8be56"),
    "ga-cap-2018": ("2018-landfill-remaining-capacity",
                     "9e5b57b77ad77e5cf68d4e2a5a4abef71194ec17bb4e47361814c635f18ea06b"),
    "ga-cap-2017": ("2017-landfill-remaining-capacity",
                     "9c60752995b3f3f24a6522b30348600d02bea76808f2b0568d9f38d2a7a3d204"),
    "ga-cap-2016": ("2016-landfill-remaining-capacity",
                     "1d9d4e3c4e5b09063ad888671e2356085d7d267dfe1bcf9234643936cefaa18e"),
    "ga-cap-2015": ("2015-landfill-remaining-capacity",
                     "c8de22fe2a687df8ca3f236abadf70ba458e73aa5742214ef56750b7e36a374c"),
    "ga-cap-2014": ("2014-landfill-remaining-capacity",
                     "f8b34d8c06c076c349c2652585bc2822ecc9be286cfd0744006175f3860d2eb1"),
    "ga-cap-2013": ("2013-landfill-remaining-capacity",
                     "060c4f2525e7f5fb485c4ad310c052fceadf2e37637d88a8379dabecf2bfda4d"),
    "ga-tons-2025": ("2025-tonnagetotalsbyquarter-2025-final",
                      "01413cd49c4cd216cd974af970e03bbdd4f96d633c181064948b5aafbad92553"),
    "ga-tons-2024": ("2024-tonnagetotalsbyquarter-2024-final",
                      "64a59272085bf7b9e6f8adb43b2fcb558cfb1b06ce77cac48a2547148890d724"),
    "ga-tons-2023": ("2023-tonnagetotalsbyquarter-2023-finalxlsx",
                      "a9110533a7392351e5da9a37df86bd074f6ab44201494527890c7c950300c8c1"),
    "ga-tons-2022": ("2022-tonnagetotalsbyquarter-2022-finalxlsx-0",
                      "7663e276cfcd8dff1931257c84a617fb0e951f05eb4a7e4013d7fa37b7d90d48"),
    "ga-tons-2021": ("2021-tonnagetotalsbyquarterxlsx",
                      "e9cf89149b52d5400d545b1dfa24c289bd9ae6dd5404153e442503d62d5122ab"),
    "ga-tons-2020": ("2020-quarterly-tonnage-data",
                      "5318164c7413a81336f5164d9951db2bfa00be1525e37cd8bed40c3a0c091a85"),
    "ga-tons-2019": ("2019-tonnage-reports",
                      "839bbae83a76fad59a503b2a4546ef91a57be758e999590d175a9eaae2147fb7"),
    "ga-tons-2018": ("2018-tonnage-totals-quarter",
                      "6a4ef64abd893b1d4890ce7f6e468ea23f754c99a5e985be712fc75044e50095"),
    "ga-tons-2017": ("2017-tonnage-totals-quarter",
                      "e8d25b7ca214fdc33a93a679b3f52f53095b49a9077fe3ed09f4758a2109c31a"),
    "ga-tons-2016": ("2016-tonnage-totals-quarter",
                      "3c5802d026414e20c0d04bde62d14bf66923e0ba2a301cfccce312bb2084bbdf"),
    "ga-tons-2015": ("2015-tonnage-totals-quarter",
                      "d2ccd93fedafe8c1a45eb2cfeb758196b322545bb2957cd7e763fcab0e0755cd"),
    "ga-tons-2014": ("2014-tonnage-totals-quarter",
                      "9e2c2eed21357c40e6631da1bdd1e1be3a9fcb1686f973aff324d9211bb295fe"),
    "ga-tons-2013": ("2013-tonnage-totals-quarter",
                      "dbd44d391d1687f64ab9a9fde32e6aff23ecb063cc02439c13d8178ac3803a85"),
    "ga-tons-2012": ("2012-tonnage-totals-quarter",
                      "ea13bb153e95c4913975cb9225ec5a1aab69e16207b2a80078e741db86e92728"),
    "ga-tons-2011": ("2011-tonnage-totals-quarter",
                      "6df5393be6270519f0670cb0d80159ec6362029bfc17874bdc88ab8dadc45f02"),
    "ga-tons-2010": ("2010-tonnage-totals-quarter",
                      "99b0f2c8d7d4d405dc4d04f5ef408bf6ddecbc6dbfa115944fc24dafcd618885"),
    "ga-tons-2009": ("2009-tonnage-totals-quarter",
                      "797eec73efe58b06827061aedf0eb411e0f6c8f44c7a30ff7aca77975ae708f0"),
    "ga-tons-2008": ("2008-tonnage-totals-quarter",
                      "e21675aac1ca8ad122e8beee1d91c06da403dbc49efec1ec6487b08547028ae7"),
    "ga-tons-2007": ("2007-tonnage-totals-quarter",
                      "073fe8165a86ef1b9a1778de40656b2e79b5617d748d8c3ab57b6ba6481411ea"),
    "ga-tons-2006": ("2006-tonnage-totals-quarter",
                      "33eed008e8b5d78b5f6fc20f8f0df2de73d5ba3bae87721c4420a4d877a432f1"),
    "ga-tons-2005": ("2005-tonnage-totals-quarter",
                      "0ec1ea4c46e7dab6ececcbf2c6abf06134109d832df65877e607b7430c639c6c"),
    "ga-tons-2004": ("2004-tonnage-totals-quarter",
                      "36b8e88377c15a8abf2a5490e142d30448e2bb6e6e18b43b2cd2086344411af8"),
    "ga-tons-2003": ("2003-tonnage-totals-quarter",
                      "0aa6f7f44601343605ca8d5a312772202afc215c9c2e3cd27752045c2fdee9ac"),
}
LINKS = {"ga-facilities": REGISTER,
         **{k: ROOT + "/document/document/" + slug + "/download" for k, (slug, _) in FILES.items()}}
URLS = {"ga-index": LISTING, "ga-facilities": REGISTER, "ga-facilities-next1": DESTINATION, **LINKS}
NAMES = {name + ext for name in URLS for ext in (".warc.gz", ".cdx")}
MAX_MANIFEST = 16 << 10
FLAGS = dict(scope=SCOPE, isolated=True, tier="T3", rights="RightsUnresolved", export_authorized=False)


class Listing(HTMLParser):
    def __init__(self):
        super().__init__()
        self.found = {}

    def handle_starttag(self, tag, attrs):
        if tag != "a":
            return
        params = dict(attrs)
        title = params.get("data-text") or ""
        if title == "Regulated Solid Waste Facilities searchable":
            name = "ga-facilities"
        elif match := re.fullmatch(r"(20\d{2}) (Landfill Remaining Capacity|Tonnage Totals by Quarter)", title):
            name = ("ga-cap-" if match[2].startswith("Landfill") else "ga-tons-") + match[1]
        else:
            return
        if len(params) != len(attrs) or name in self.found:
            refresh.drift("ambiguous Georgia EPD link " + name)
        self.found[name] = params.get("href")


def listing(raw):
    parser = Listing()
    parser.feed(raw.decode("utf-8"))
    parser.close()
    if parser.found != LINKS:
        refresh.drift("the Georgia EPD listing changed")


def receipt(files, received):
    return canonical(dict(format="fwaste-ga-epd-v1", received_at=received, files=files, **FLAGS))


def member(directory, key, files):
    a, b = key + ".warc.gz", key + ".cdx"
    for name in (a, b):
        path = directory / name
        require(not path.is_symlink() and path.is_file() and 0 < path.stat().st_size <= 8 << 20,
                "missing, linked or oversized Georgia capture")
    records = list(stage.responses(key, (directory/a, files[a], directory/b, files[b])))
    require(len(records) == 1, "expected one Georgia response for " + key)
    page, = records
    require(page["url"] == URLS[key], "unexpected Georgia endpoint for " + key)
    if key == "ga-facilities":
        if page["status"] != 301 or page["headers"].get("location") != DESTINATION:
            refresh.drift("the Georgia register redirect changed")
    elif page["status"] != 200 or not page["body"]:
        refresh.incomplete("missing Georgia response for " + key)
    elif key == "ga-index":
        listing(page["body"])
    else:
        expected = REGISTER_SHA if key == "ga-facilities-next1" else FILES[key][1]
        if page["sha256"] != expected:
            refresh.drift("different spreadsheet release for " + key)
    return page


def read(directory, pin):
    path = directory / "observation.json"
    require(not directory.is_symlink() and path.is_file() and not path.is_symlink(),
            "missing or linked Georgia receipt")
    raw = payload.verified(path, pin, MAX_MANIFEST)
    data = debris.decode_json(raw, "Georgia manifest")
    require(isinstance(data, dict), "invalid Georgia manifest")
    if any(type(data.get(k)) is not type(v) or data[k] != v for k, v in FLAGS.items()):
        raise payload.Refusal(252, 7, "wrong source for isolated Georgia register",
                              "Use the Georgia receipt and archive in a separate directory.")
    files, cut = data["files"], data["received_at"]
    require(isinstance(files, dict) and raw == receipt(files, cut) and files.keys() == NAMES
            and all(isinstance(value, str) and re.fullmatch("[0-9a-f]{64}", value) for value in files.values())
            and datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z" == cut <= operations.now(),
            "invalid Georgia manifest")
    return cut, observations(directory, files, cut)


def observations(directory, files, cut):
    prior, pages = "", {}
    for key in URLS:
        row = member(directory, key, files)
        require(prior <= row["date"] <= cut, "conflicting Georgia acquisition clock")
        pages[key] = row
        prior = row["date"]
    return pages


def check(directory, pin):
    cut, pages = read(directory, pin)
    return dict(pin=pin, known_from=cut, workbooks=len(LINKS), responses=len(pages),
                bytes=sum(row["bytes"] for row in pages.values()), **FLAGS)


def seal(directory):
    require(not directory.is_symlink() and all((directory/f).is_file() and not (directory/f).is_symlink()
                                               and 0 < (directory/f).stat().st_size <= 8 << 20
                                               for f in NAMES), "incomplete Georgia observation")
    files = {f: refresh.sha(directory/f) for f in NAMES}
    cut = operations.now()
    observations(directory, files, cut)
    raw = receipt(files, cut)
    with open(directory / "observation.json", "xb", opener=lambda name, flags: os.open(name, flags, 0o600)) as dest:
        dest.write(raw)
        dest.flush()
        os.fsync(dest.fileno())
    return check(directory, hashlib.sha256(raw).hexdigest())


def capture(directory):
    directory.mkdir(mode=0o700)
    for key, url in URLS.items():
        try:
            refresh.fetch(directory, key, [url])
        except payload.Refusal:
            # --max-redirect=0 can set a nonzero wget status. Accept exactly the reviewed redirect.
            if key != "ga-facilities" or not (directory/(key+".cdx")).is_file():
                raise
        if key in ("ga-index", "ga-facilities"):
            member(directory, key, {key+ext: refresh.sha(directory/(key+ext)) for ext in (".warc.gz", ".cdx")})
        time.sleep(1.5)
    return seal(directory)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    for mode in ("fetch", "seal", "check"):
        command = sub.add_parser(mode)
        command.add_argument("--archive", required=True, type=Path)
        if mode == "check":
            command.add_argument("--receipt", required=True)
    args = parser.parse_args()
    if args.action == "check":
        return check(args.archive, args.receipt)
    return (capture if args.action == "fetch" else seal)(args.archive)


if __name__ == "__main__":
    os.umask(0o077)
    sys.exit(payload.run(lambda: debris.checked(main)))
