"""Generated rasters and VRTs exercise the real decoder without a network request."""
import hashlib
from importlib.util import find_spec
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import lidar_capture as opr
from lidar_capture import payload

NAME = "Example_1"
PROJECT = "Test/"+NAME
UNIT = dict(sourcedem_link=opr.ROOT+"index.html?prefix="+opr.OPR+PROJECT, horiz_crs="6348",
            vert_crs="5703", geoid="GEOID18", dem_gsd_meters=1.)
URL = opr.ROOT+opr.OPR+PROJECT+"/TIFF/Test.tif"
ORIGIN = (500000, 4800000)


class Addresses(unittest.TestCase):
    def test_exact_project_not_a_basename_or_another_host(self):
        self.assertEqual(opr.folder(NAME, UNIT)+"TIFF/Test.tif", URL)
        for path in (PROJECT, UNIT["sourcedem_link"]+"_2", UNIT["sourcedem_link"].replace("Test", "..")):
            with self.assertRaises(payload.Refusal):
                opr.folder(NAME, dict(UNIT, sourcedem_link=path))
        for path in (URL+"?secret=1", URL.replace("TIFF/", "TIFF//"), URL.replace(".com", ".invalid"),
                     URL.replace("TIFF", ".."), URL.replace("TIFF", "%2e%2e"), "file:///test.tif"):
            with self.assertRaises(payload.Refusal):
                opr.address(path)
        self.assertEqual(opr.address(URL), hashlib.sha256(URL.encode()).hexdigest())

    def test_digest_size_and_file_type(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            path = root/opr.address(URL)
            path.write_bytes(b"tiff")
            pin = hashlib.sha256(b"tiff").hexdigest()
            for size, sha in ((5, pin), (4, "0"*64)):
                with self.assertRaises(payload.Refusal):
                    opr.read(root, URL, {URL: dict(sha256=sha, size=size)})
            second = URL.replace("Test.tif", "Second.tif")
            (root/opr.address(second)).symlink_to(path)
            with self.assertRaises(payload.Refusal):
                opr.read(root, second, {second: dict(sha256=pin, size=4)})


@unittest.skipUnless(find_spec("pyproj") and find_spec("rasterio"), "needs the geospatial environment")
class Tiles(unittest.TestCase):
    def setUp(self):
        import pyproj
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.receipts = {}
        self.extents = {}
        self.srs = pyproj.CRS.from_user_input("EPSG:6348+5703").to_wkt()
        self.vrt = f"""<VRTDataset rasterXSize="20" rasterYSize="20">
          <SRS>{self.srs}</SRS><GeoTransform>500000,1,0,4800000,0,-1</GeoTransform>
          <VRTRasterBand band="1" dataType="Float32">
           <ComplexSource><SourceFilename relativeToVRT="0">/vsicurl/{URL}</SourceFilename>
           <SourceBand>1</SourceBand><SrcRect xOff="0" yOff="0" xSize="20" ySize="20"/>
           <DstRect xOff="0" yOff="0" xSize="20" ySize="20"/></ComplexSource>
          </VRTRasterBand></VRTDataset>"""

    def parse(self, text):
        return opr.sources(text.encode(), NAME, UNIT, [ORIGIN], self.extents)

    def raster(self, url=URL, dx=1., offset=0., epsg=6348, band="metre"):
        import numpy as np
        import rasterio
        side = int(20/dx)
        values = np.full((side, side), -1.25, dtype="float32")
        values[0, 0] = -9999
        values[side//2:, :side//2] = 0
        values[side//2:, side//2:] = 10
        values[side//2, side//2] += (side//2)**2
        with rasterio.io.MemoryFile() as mem:
            transform = rasterio.transform.from_origin(ORIGIN[0]+offset, ORIGIN[1], dx, dx)
            with mem.open(driver="GTiff", width=side, height=side, count=1, dtype="float32", nodata=-9999,
                          transform=transform, crs=f"EPSG:{epsg}") as out:
                out.write(values, 1)
                out.set_band_unit(1, band)
                self.extents[url] = tuple(out.bounds)
            data = mem.read()
        with (self.root/opr.address(url)).open("xb") as dest:
            dest.write(data)
        self.receipts[url] = dict(size=len(data), sha256=hashlib.sha256(data).hexdigest())
        return url

    def sample(self, tiles, dx=1.):
        return opr.sample(self.root, self.receipts, tiles, ORIGIN, dict(UNIT, dem_gsd_meters=dx), self.extents)

    def test_native_means_one_missing_pixel_empty_extent_and_zero_distinct(self):
        self.assertEqual(self.parse(self.vrt), {ORIGIN: [URL]})
        self.assertEqual(self.extents[URL], (500000, 4799980, 500020, 4800000))
        for dx, url in ((1., URL), (.5, URL.replace("Test.tif", "Half.tif"))):
            with self.subTest(dx=dx):
                result = self.sample([self.raster(url, dx)], dx)
                self.assertIsNone(result[0])
                self.assertEqual(result[1], -1250)
                self.assertEqual(result[100:102], [0, 11000])
                self.assertEqual(result.count(None), 9997)

    def test_reference_mismatch_is_a_recorded_exclusion(self):
        import pyproj
        two_d = pyproj.CRS.from_epsg(6348).to_wkt()
        self.assertIn("horizontal and vertical", self.parse(self.vrt.replace(self.srs, two_d)))
        self.assertIn("spacing", self.parse(self.vrt.replace("500000,1", "500000,2")))
        self.assertIn("geoid", self.parse(self.vrt.replace('COMPOUNDCRS["', 'COMPOUNDCRS["GEOID12B ')))
        with self.assertRaises(payload.Refusal):
            opr.bounds([-69, 44], "4326")

    def test_ambiguous_or_unsafe_vrt_fails(self):
        for i, altered in enumerate(("<!DOCTYPE VRTDataset>"+self.vrt, self.vrt.replace("Test/", "Other/"),
                        self.vrt.replace("SrcRect xOff=\"0\"", "SrcRect xOff=\"1\""),
                        self.vrt.replace("DstRect xOff=\"0\"", "DstRect xOff=\"1001\""),
                        self.vrt.replace("Float32", "Byte"), self.vrt.replace("ComplexSource", "OtherSource"),
                        self.vrt.replace(self.srs, "bad CRS"), self.vrt.replace(">500000,", ">nan,"),
                        self.vrt.replace('relativeToVRT="0"', 'relativeToVRT="1"'))):
            with self.subTest(case=i), self.assertRaises(payload.Refusal):
                self.parse(altered)

    def test_no_overlap_crs_unit_or_grid_substitution(self):
        first = self.raster()
        second = self.raster(URL.replace("Test.tif", "Duplicate.tif"))
        with self.assertRaisesRegex(payload.Refusal, "overlapping"):
            self.sample([first, second])
        self.extents[first] = (500001, 4799980, 500021, 4800000)
        with self.assertRaisesRegex(payload.Refusal, "footprint"):
            self.sample([first])
        for i, params in enumerate((dict(offset=.25), dict(epsg=6347), dict(band="feet"), dict(dx=.5))):
            url = self.raster(URL.replace("Test.tif", f"Bad{i}.tif"), **params)
            with self.subTest(params=params), self.assertRaises(payload.Refusal):
                self.sample([url])


if __name__ == "__main__":
    unittest.main()
