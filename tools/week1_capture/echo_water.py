"""Read two complete federal exports from the frozen BD-000 EPA ECHO WARC."""
from contextlib import contextmanager
import csv
import gzip
import hashlib
from hmac import compare_digest
import io
from pathlib import Path
import sys
from zipfile import BadZipFile, ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parent))
from admission import require
import frs
import payload
import warcread

# Offsets are gzip record boundaries in this one WARC. Never seek into a replacement.
EXPORT = "echo_exporter"
WATER = "npdes_downloads"
PACKAGES = {
    EXPORT: (25027, "2026-12-01T05:47:03Z", 448423429,
             "2f5caed74c958214afc860b6f384472c4174a55e4390557dd2dc0cbc0430f2d3"),
    WATER: (646844719, "2026-12-01T05:47:55Z", 360517695,
            "6d74d96ae82588aaf77ade357bc0423fcb00fc79e69d133cc527a1eb45335bed"),
}
# Unique member, uncompressed bytes, data records, columns, digest of the raw header line.
FACILITY = "ECHO_EXPORTER.csv"
INTEREST = "ICIS_FACILITIES.csv"
PERMIT = "ICIS_PERMITS.csv"
FEATURE = "NPDES_PERM_FEATURE_COORDS.csv"
COMPONENT = "NPDES_PERM_COMPONENTS.csv"
INSPECTION = "NPDES_INSPECTIONS.csv"
TABLES = {
    FACILITY: (2163244040, 3242844, 133, "ff63fd8db865c78188f9b6bb262fd4c78ce5dcd6bad105bcbe2b02de6189bed3"),
    INTEREST: (198850702, 1264384, 14, "51cede8b34f4dc1435b8667703ba031edf856ef8301c335bce1c5230ffeacb85"),
    PERMIT: (391866883, 1795585, 28, "42cce6fbe36a808dea1eac503fd466e548d763a354942f4f140d34fb32128842"),
    FEATURE: (33190596, 647489, 5, "82516bd81d380254cc5156f62d67c80acef0561c0e250d83033c87ad645d950b"),
    COMPONENT: (34426316, 786973, 3, "d92cb16fe2c70eea82d454db6bd10737c57e11787962f057a12bce710fb7ee02"),
    INSPECTION: (188658737, 1943181, 11, "870b07a9956323cba72ffa76d44d11232cf16f5a990e1f2613431d07ae4f1517"),
}


@contextmanager
def archive(path):
    """Hash once and keep the same file handle for both independently pinned bodies."""
    require(not path.is_symlink(), "linked ECHO archive")
    with path.open("rb") as stream:
        if (stream.seek(0, 2) != frs.SIZE or stream.seek(0) != 0
                or not compare_digest(hashlib.file_digest(stream, "sha256").hexdigest(), frs.DIGEST)):
            raise payload.Refusal(530, 8, "different ECHO archive", "Restore the pinned BD-000 ECHO WARC.")
        try:
            yield stream
        except (BadZipFile, csv.Error, gzip.BadGzipFile, EOFError) as exc:
            raise payload.Refusal(531, 8, "damaged ECHO member",
                                  "Check the original WARC and the export dialect.") from exc


@contextmanager
def package(stream, key):
    offset, stamp, size, pin = PACKAGES[key]
    url = f"https://echo.epa.gov/files/echodownloads/{key}.zip"
    stream.seek(offset)
    with gzip.GzipFile(fileobj=stream) as source:
        page = next(warcread.responses(source, keep_limit=size), None)
    require(page and (page["url"], page["date"], page["status"], page["bytes"]) == (url, stamp, 200, size)
            and compare_digest(page["sha256"], pin), "different ECHO response")
    receipt = dict(url=url, captured_at=stamp, sha256=pin, bytes=size, record=page["record_id"])
    with ZipFile(io.BytesIO(page["body"])) as bundle:
        yield bundle, receipt


def records(raw, name, spec):
    """Record numbers include the header, independently of quoted newlines."""
    _, rows, columns, digest = spec
    header = raw.readline(8192)
    require(compare_digest(hashlib.sha256(header).hexdigest(), digest), "different export header in " + name)
    # Preserve every input byte. Decode only the display fields used by the reader.
    with io.TextIOWrapper(raw, encoding="latin-1", newline="") as text:
        count = 0
        for count, row in enumerate(csv.reader(text, strict=True), 1):
            if len(row) != columns:
                require(False, f"changed width in {name} at record {count+1}")
            yield count + 1, row
        require(count == rows, "incomplete or extended " + name)


def table(bundle, name):
    spec = TABLES[name]
    require(bundle.namelist().count(name) == 1 and bundle.getinfo(name).file_size == spec[0],
            "missing, repeated or changed ECHO table " + name)
    with bundle.open(name) as raw:
        yield from records(raw, name, spec)
