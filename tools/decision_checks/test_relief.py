"""Source range and relief admission controls. All records here are synthetic."""
import base64
import copy
import io
from pathlib import Path
import struct
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import atlas_release
import relief
from relief import canonical, payload, rt

CUT = "2026-12-01T00:00:00Z"
TILE = "n34w118"
PIN = "7"*64
ETAG = '"'+"e"*32+'-18"'


def example():
    record = dict(id="a", name="Synthetic", source="hh", point=[-117.3, 33.8],
                  kinds=["test_landfill"], city="", state="CA")
    inv = dict(scope="rcra", isolated=False, known_from=CUT,
               records=[record, dict(record, id="b"), dict(record, id="c", point=None),
                        dict(record, id="d", kinds=["transfer"]), dict(record, id="e", state="BC")])
    rows, _ = relief.records(inv)
    sources = {TILE: dict(captured_at=CUT, sha256=PIN, ranges=3, bytes=100000)}
    receipt = rt.digest(canonical(dict(format=rt.FORMAT, known_from=CUT, national_pin=PIN,
                                       export_authorized=False, tiles=sources)))
    values = [0]*4225
    values[0] = relief.VOID
    values[2112] = 378
    patch = dict(tiles=[TILE], heights=base64.b64encode(struct.pack("<4225h", *values)).decode(),
                 valid=4224, low_dm=-20, high_dm=358, center_dm=358)
    return inv, dict(format=relief.FORMAT, grid=65, step_m=25, known_from=CUT, receipt=receipt,
                     sources=sources, records=rows, patches=[patch], national_pin=PIN,
                     export_authorized=False, decision_grade=False)


class Ranges(unittest.TestCase):
    def test_hemispheres_overlap_and_padding(self):
        for tile in (TILE, "n21w157", "s14w171", "n14e144", "n00e000"):
            self.assertEqual(rt.name(*rt.origin(tile)), tile)
        self.assertEqual(set(rt.windows([(-96.996093, 33.006709)])),
                         {"n33w097", "n34w097", "n33w098", "n34w098"})
        self.assertEqual(len(rt.windows([(-117.0075, 33.5)])), 2)
        self.assertEqual(relief.intersected((-117.0075, 33.5)), ["n34w117", "n34w118"])
        self.assertEqual(len(rt.windows([(-117.5, 33.0075)])), 2)
        self.assertEqual(relief.intersected((-117.5, 33.0075)), [TILE])
        self.assertEqual(len(rt.windows([(-117.5, 33.5)]*3)[TILE]), 1)
        for point in [(0, 90), (float("nan"), 12), (190, 0)]:
            with self.assertRaises(payload.Refusal):
                rt.windows([point])
        with self.assertRaises(payload.Refusal):
            rt.url("../n21w157")

    def test_exact_range_and_version(self):
        h = {"Content-Length": "3", "ETag": ETAG, "Content-Range": "bytes 25-27/100"}
        meta = dict(url=rt.url(TILE), headers=h, first=25, last=27, status=206, captured_at=CUT,
                    sha256=rt.digest(b"xyz"))
        buf = io.BytesIO()
        rt.save(buf, meta, b"xyz")
        data = buf.getvalue()
        self.assertEqual(rt.read_range(io.BytesIO(data), TILE, 25, 27, ETAG)[1], b"xyz")
        for bad in (data[:-1], data[:-1]+b"q", data.replace(b"206", b"200"),
                    data.replace(b"25-27/", b"24-26/"), data.replace(b"n34w118", b"n35w118"),
                    data.replace(b"2026", b"202X")):
            with self.assertRaises(payload.Refusal):
                rt.read_range(io.BytesIO(bad), TILE, 25, 27, ETAG)
        with self.assertRaises(payload.Refusal):
            rt.read_range(io.BytesIO(data), TILE, 25, 27, ETAG.replace("e", "f"))

    def test_sparse_reader_preserves_offsets_and_rejects_sidecars(self):
        opener = relief.SparseTile(TILE, 100, [({"first": 10, "last": 12}, b"xyz")])
        with opener(TILE+".tif") as f:
            f.seek(10)
            self.assertEqual(f.read(3), b"xyz")
        for suffix in [".tif.aux.xml", ".ovr", ".tif.mask"]:
            with self.assertRaises(FileNotFoundError):
                opener(TILE+suffix)


class Admission(unittest.TestCase):
    def test_no_implicit_merge_zero_fill_or_scope_change(self):
        inv, data = example()
        info = relief.metadata(data, inv, PIN, PIN, CUT)
        self.assertEqual((info["records"], info["located"], info["grids"], info["complete"], info["centers"]),
                         (3, 2, 1, 0, 2))
        self.assertEqual(set(data["records"]), {"a", "b", "c"})
        self.assertIsNone(data["records"]["c"]["grid"])
        stats = relief.describe([relief.VOID]*4225, 0)
        self.assertIsNone(stats["center_dm"])
        self.assertIsNone(stats["high_dm"])
        with self.assertRaises(payload.Refusal):
            relief.records(dict(inv, records=inv["records"]*2))
        with self.assertRaises(payload.Refusal):
            relief.records(dict(inv, isolated=True))
        with self.assertRaises(payload.Refusal):
            atlas_release.package({"relief": ("ignored", PIN)}, CUT)

    def test_substitution_and_future_cut_refused(self):
        inv, data = example()
        with self.assertRaises(payload.Refusal) as e:
            relief.metadata(data, inv, PIN, PIN, "2026-11-30T23:59:59Z")
        self.assertEqual(e.exception.code, 253)
        for key, value in (("step_m", 50), ("receipt", "1"*64), ("decision_grade", True),
                           ("national_pin", "a"*64), ("sources", {}), ("patches", [])):
            with self.subTest(key=key), self.assertRaises(payload.Refusal):
                relief.metadata(dict(data, **{key: value}), inv, PIN, PIN, CUT)
        for key, value in (("valid", 4225), ("center_dm", 0), ("low_dm", 0), ("high_dm", 0),
                           ("heights", "AAAA"), ("tiles", []), ("tiles", ["n35w118"])):
            changed = copy.deepcopy(data)
            changed["patches"][0][key] = value
            with self.subTest(key=key), self.assertRaises(payload.Refusal):
                relief.metadata(changed, inv, PIN, PIN, CUT)


if __name__ == "__main__":
    unittest.main()
