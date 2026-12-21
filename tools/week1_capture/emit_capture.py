"""Freeze two public NASA EMIT V002 CMR searches, including each final empty page."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime, timezone
from hashlib import sha256, sha512
from hmac import compare_digest
from http.client import HTTPSConnection, HTTPException
from pathlib import Path
import re
import sys
import time
from urllib.parse import urlencode, urlsplit

sys.path.insert(0, str(Path(__file__).resolve().parent))
from admission import canonical, require
import debris
from operations import now
import payload

HOST = "cmr.earthdata.nasa.gov"
COLLECTIONS = {"PLM": "C3242707413-LPCLOUD", "ENH": "C3242680113-LPCLOUD"}
BOXES = ((-180, 15, -60, 74), (140, 10, 180, 74), (-175, -20, -165, -10))
START, END = "2022-07-01T00:00:00Z", "2026-11-30T23:59:59Z"
PAGE_SIZE = 1000
LIMIT = 32 << 20
FORMAT = "fwaste-emit-cmr-v1"
MEDIA = "application/vnd.nasa.cmr.umm_results+json"


def query(kind):
    boxes = [",".join(map(str, box)) for box in BOXES]
    return "/search/granules.umm_json?" + urlencode(
        {"collection_concept_id": COLLECTIONS[kind], "page_size": PAGE_SIZE, "bounding_box[]": boxes,
         "options[bounding_box][or]": "true", "temporal": START+","+END}, doseq=True, safe=":,")


def utc(value):
    parsed = datetime.strptime(value, "%Y-%m-%dT%H:%M:%SZ").replace(tzinfo=timezone.utc)
    require(parsed.strftime("%Y-%m-%dT%H:%M:%SZ") == value, "expected a UTC second")
    return parsed


def page_key(kind, item, received):
    """CMR's default ordering is provider, start time, numeric concept ID."""
    meta, granule = item["meta"], item["umm"]
    match = re.fullmatch(r"G([1-9]\d*)-LPCLOUD", meta["concept-id"])
    require(match and meta["provider-id"] == "LPCLOUD" and meta["concept-type"] == "granule"
            and meta["collection-concept-id"] == COLLECTIONS[kind]
            and meta["native-id"] == granule["GranuleUR"]
            and granule["CollectionReference"] == {"ShortName": "EMITL2BCH4"+kind, "Version": "002"}
            and type(meta["revision-id"]) is int and meta["revision-id"] > 0, "wrong EMIT collection or granule")
    extent = granule["TemporalExtent"]
    start = extent["SingleDateTime"] if kind == "PLM" else extent["RangeDateTime"]["BeginningDateTime"]
    require(START <= start <= END, "observation outside the fixed search period")
    end = start if kind == "PLM" else extent["RangeDateTime"]["EndingDateTime"]
    revision = meta["revision-date"]
    require(isinstance(revision, str) and re.fullmatch(r"\d{4}-\d\d-\d\dT\d\d:\d\d:\d\d(?:\.\d{1,6})?Z", revision),
            "expected UTC CMR revision time")
    # Receipts have whole-second precision. Preserve the original fractional timestamp in the catalog.
    observed = utc(start)
    revised = datetime.fromisoformat(revision).replace(microsecond=0)
    require(observed <= utc(end) <= revised <= received, "observation, CMR revision and capture out of order")
    return ["lpcloud", int(observed.timestamp())*1000, int(match[1])]


def read_page(kind, path, cursor):
    for attempt in range(4):
        connection = HTTPSConnection(HOST, timeout=55)
        try:
            connection.request("GET", path, headers={"CMR-Search-After": cursor} if cursor else {})
            response = connection.getresponse()
            if response.status != 200:
                raise OSError("CMR returned "+str(response.status))
            length = response.getheader("Content-Length")
            require(length is None or 0 < int(length) <= LIMIT, "oversized CMR page")
            raw = response.read(LIMIT+1)
            if not raw or (length is not None and len(raw) != int(length)):
                raise OSError("incomplete CMR page")
            require(len(raw) <= LIMIT, "oversized CMR page")
            return raw, dict(kind=kind, url="https://"+HOST+path, after=cursor,
                             next=response.getheader("CMR-Search-After"), hits=int(response.getheader("CMR-Hits")),
                             received=now(), server_date=response.getheader("Date"),
                             media=response.getheader("Content-Type"), size=len(raw), sha256=sha256(raw).hexdigest())
        except (HTTPException, OSError) as exc:
            if attempt == 3:
                raise OSError(f"CMR {kind} page unavailable") from exc
            time.sleep(2**(attempt+1))
        finally:
            connection.close()


def pages(kind, source):
    """Bind bytes, queries, page boundaries and counts. Check an empty tail even after a short page."""
    cursor, previous, total = None, None, None
    ids, names = set(), set()
    path = query(kind)
    for index in range(102):
        raw, receipt = source(kind, path, index, cursor)
        require(receipt["kind"] == kind and receipt["url"] == "https://"+HOST+path
                and receipt["after"] == cursor and receipt["media"].split(";")[0] == MEDIA
                and receipt["size"] == len(raw) <= LIMIT and compare_digest(sha256(raw).hexdigest(), receipt["sha256"]),
                "wrong CMR request, response type or body")
        result = debris.decode_json(raw, "EMIT metadata")
        items = result["items"]
        if total is None:
            total = result["hits"]
        require(type(total) is int and 0 < total <= 100000 and type(receipt["hits"]) is int
                and receipt["hits"] == result["hits"] == total and isinstance(items, list)
                and len(items) == min(PAGE_SIZE, total-len(ids)), "CMR result count changed or page missing")
        if not items:
            require(receipt["next"] is None and len(ids) == total, "CMR pagination did not terminate")
            return
        received = utc(receipt["received"])
        for row in items:
            key = page_key(kind, row, received)
            name = row["umm"]["GranuleUR"]
            require((previous is None or key > previous) and key[2] not in ids and name not in names,
                    "repeated or reordered CMR granule")
            previous = key
            names.add(name)
            ids.add(key[2])
        cursor = receipt["next"]
        require(isinstance(cursor, str) and len(cursor) < 100 and "\r" not in cursor and "\n" not in cursor
                and canonical(debris.decode_json(cursor, "CMR cursor")) == canonical(previous),
                "CMR cursor differs from the last granule")
        yield index, items
    raise ValueError("too many CMR pages")


def write_new(path, raw):
    with path.open("xb") as stream:
        stream.write(raw)


def capture(directory):
    directory.mkdir(mode=0o700)
    receipts = []

    def fetch(kind, path, index, cursor):
        raw, receipt = read_page(kind, path, cursor)
        write_new(directory / f"{kind}-{index:03}.json", raw)
        receipts.append(receipt)
        return raw, receipt

    totals = {k: sum(len(page) for _, page in pages(k, fetch)) for k in COLLECTIONS}
    raw = canonical(dict(format=FORMAT, pages=receipts))
    write_new(directory / "manifest.json", raw)
    return dict(pin=sha256(raw).hexdigest(), known_from=receipts[-1]["received"], counts=totals,
                pages=len(receipts), export_authorized=False)


def read_file(directory, name, pin, limit):
    path = directory / name
    require(path.is_file() and not path.is_symlink(), "missing or linked EMIT archive file")
    return payload.verified(path, pin, limit)


def manifest(directory, pin, cut):
    raw = read_file(directory, "manifest.json", pin, 1 << 20)
    data = debris.decode_json(raw, "EMIT receipt")
    receipts = data["pages"]
    require(canonical(dict(format=FORMAT, pages=receipts)) == raw and 4 <= len(receipts) <= 204,
            "invalid EMIT manifest")
    times = [utc(r["received"]) for r in receipts]
    require(times == sorted(times) and times[-1] <= datetime.now(timezone.utc), "invalid EMIT capture order")
    if times[-1] > utc(cut):
        raise payload.Refusal(253, 5, "EMIT archive unavailable at cutoff",
                              "Retry at "+receipts[-1]["received"]+" or later.")
    return data


def replay(directory, data):
    receipts = iter(data["pages"])

    def saved(kind, path, index, cursor):
        receipt = next(receipts, None)
        require(receipt is not None, "incomplete EMIT manifest")
        return read_file(directory, f"{kind}-{index:03}.json", receipt["sha256"], LIMIT), receipt

    for kind in COLLECTIONS:
        for i, items in pages(kind, saved):
            for pos, row in enumerate(items, 1):
                yield kind, i*PAGE_SIZE+pos, row
    require(next(receipts, None) is None, "unexpected trailing CMR response")


PUBLIC = "https://data.lpdaac.earthdatacloud.nasa.gov/lp-prod-public/"
CDN = "d1nklfio7vscoe.cloudfront.net"
BROWSE_LIMIT = 2 << 20


def preview(item):
    """Only CMR-advertised public previews. Science files need separate rights and checks."""
    name = item["GranuleUR"]
    require(re.fullmatch(r"EMIT_L2B_CH4PLM_002_\d{8}T\d{6}_\d{6}", name), "unexpected plume identifier")
    url = PUBLIC+"EMITL2BCH4PLM.002/"+name+"/"+name+".png"
    links = [l for l in item["RelatedUrls"] if l["Type"] == "GET RELATED VISUALIZATION" and l["URL"] == url]
    entries = [a for a in item["DataGranule"]["ArchiveAndDistributionInformation"] if a["Name"] == name+".png"]
    require(len(entries) == len(links) == 1, "missing or repeated EMIT preview")
    entry = entries[0]
    checksum = entry["Checksum"]
    size = entry["SizeInBytes"]
    require(entry["Format"] == "PNG" and type(size) is int and 0 < size <= BROWSE_LIMIT
            and checksum["Algorithm"] == "SHA-512" and re.fullmatch(r"[0-9a-f]{128}", checksum["Value"]),
            "invalid CMR preview metadata")
    return dict(url=url, size=size, sha512=checksum["Value"])


def redirect(location, url):
    dest = urlsplit(location)
    key = url.removeprefix(PUBLIC)
    require(dest.scheme == "https" and dest.netloc == CDN and not dest.fragment
            and re.fullmatch(r"/s3-[a-f0-9]{32}/lp-prod-public\.s3\.us-west-2\.amazonaws\.com/"+re.escape(key),
                             dest.path), "unexpected public preview redirect")
    return dest.path+("?"+dest.query if dest.query else "")


def verify_png(body, spec):
    require(len(body) == spec["size"] and body.startswith(b"\x89PNG\r\n\x1a\n")
            and compare_digest(sha512(body).hexdigest(), spec["sha512"]), "preview differs from CMR checksum")


def download(spec):
    """Follow one HTTPS redirect, keeping temporary delivery parameters out of receipts and diagnostics."""
    url = spec["url"]
    for attempt in range(4):
        try:
            path = urlsplit(url).path
            for host in (urlsplit(PUBLIC).netloc, CDN):
                conn = HTTPSConnection(host, timeout=35)
                try:
                    conn.request("GET", path)
                    response = conn.getresponse()
                    if host != CDN and response.status == 303:
                        path = redirect(response.getheader("Location"), url)
                        continue
                    if response.status != 200:
                        raise OSError("public EMIT preview unavailable")
                    require(response.getheader("Content-Length") == str(spec["size"]),
                            "unexpected public preview size")
                    body = response.read(spec["size"]+1)
                    verify_png(body, spec)
                    return body
                finally:
                    conn.close()
        except (HTTPException, OSError):
            if attempt == 3:
                raise OSError("incomplete public preview transfer for "+url) from None
            time.sleep(2**(attempt+1))
    raise ValueError("incomplete preview request")


def previews(directory, cmr, pin):
    directory.mkdir(mode=0o700)
    data = manifest(cmr, pin, now())
    specs = {item["umm"]["GranuleUR"]: preview(item["umm"])
             for k, _, item in replay(cmr, data) if k == "PLM"}

    def fetch(name):
        spec = specs[name]
        body = download(spec)
        write_new(directory / (name+".png"), body)
        return name, dict(spec, sha256=sha256(body).hexdigest(), received=now())

    with ThreadPoolExecutor(max_workers=4) as pool:
        files = dict(pool.map(fetch, sorted(specs)))
    raw = canonical(dict(format="fwaste-emit-preview-v1", cmr_pin=pin, files=files))
    write_new(directory / "manifest.json", raw)
    return dict(pin=sha256(raw).hexdigest(), cmr_pin=pin, known_from=max(r["received"] for r in files.values()),
                previews=len(files), export_authorized=False)


def browse_manifest(directory, pin, cut):
    raw = read_file(directory, "manifest.json", pin, 8 << 20)
    data = debris.decode_json(raw, "EMIT preview receipt")
    files = data["files"]
    require(files and canonical(dict(format="fwaste-emit-preview-v1", cmr_pin=data["cmr_pin"], files=files)) == raw,
            "invalid EMIT preview manifest")
    last = max(utc(r["received"]) for r in files.values())
    require(last <= datetime.now(timezone.utc), "future EMIT preview date")
    if last > utc(cut):
        raise payload.Refusal(253, 5, "EMIT previews unavailable at cutoff",
                              "Retry at "+last.strftime("%Y-%m-%dT%H:%M:%SZ")+" or later.")
    return data


def image(directory, item, receipt):
    spec = preview(item)
    raw = read_file(directory, item["GranuleUR"]+".png", receipt["sha256"], BROWSE_LIMIT)
    require(receipt == dict(spec, sha256=receipt["sha256"], received=receipt["received"]),
            "preview manifest disagrees with CMR")
    verify_png(raw, spec)
    return raw


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--cmr", type=Path, help="Capture public PNGs for an existing CMR archive")
    parser.add_argument("--cmr-pin")
    args = parser.parse_args()
    require(bool(args.cmr) == bool(args.cmr_pin), "provide both the CMR archive and its pin")
    return previews(args.out, args.cmr, args.cmr_pin) if args.cmr else capture(args.out)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: debris.checked(main)))
