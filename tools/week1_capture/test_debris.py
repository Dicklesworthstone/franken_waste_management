"""Synthetic ArcGIS controls. These do not fetch data."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import debris
from admission import canonical
from payload import Refusal


def response(**data):
    return dict(status=200, body=canonical(data))


def inventory(ids, count):
    edits = dict(lastEditDate=31, schemaLastEditDate=30, dataLastEditDate=29)
    meta = response(objectIdField="OBJECTID", geometryType="esriGeometryPoint", editingInfo=edits,
                    fields=[dict(name=k) for k in debris.FIELDS])
    return [meta, response(count=count), response(objectIdFieldName="OBJECTID", objectIds=ids)]


def feature(i, **changes):
    attrs = dict.fromkeys(debris.FIELDS, 0)
    attrs.update(OBJECTID=i, GlobalID=f"989ba916-0364-4c65-9353-{i:012d}", Latitude=32, Longitude=-94)
    attrs.update(changes)
    return dict(attributes=attrs, geometry=dict(x=-94, y=32))


def page(*features, more=False, wkid=4326):
    return response(features=features, spatialReference=dict(wkid=wkid), exceededTransferLimit=more)


class Debris(unittest.TestCase):
    def refused(self, code, action, *args):
        with self.assertRaises(Refusal) as err:
            action(*args)
        self.assertEqual(err.exception.code, code)
        self.assertTrue(err.exception.remedy.strip())

    def test_counts_are_a_set_of_actual_ids(self):
        edits, ids = debris.control(inventory([6, 1, 4], 3))
        self.assertEqual(ids, [1, 4, 6])
        self.assertEqual(edits["dataLastEditDate"], 29)
        for bad, count in [([1], 2), ([1, 1], 2), ([True], 1), ([1], True), ([], 0), ([-1], 1)]:
            self.refused(256, debris.control, inventory(bad, count))
        control = inventory([1], 1)
        control[-1] = response(objectIdFieldName="OBJECTID2", objectIds=[1])
        self.refused(254, debris.control, control)

    def test_order_and_completeness_cross_a_page_boundary(self):
        ids = list(range(1, debris.PAGE + 2))
        pages = [page(*(feature(i) for i in ids[:-1]), more=True), page(feature(ids[-1]))]
        result = debris.validate_pages(pages, ids)
        self.assertEqual(len(result), len(ids))
        self.assertEqual(result[-1][:2], (1, 1))
        self.assertIn("resultOffset=2000", debris.pages(len(ids))[1])
        for bad in [pages[:-1], pages[::-1], pages * 2, pages + [page()], [pages[0], page(feature(1))]]:
            self.refused(256, debris.validate_pages, bad, ids)

    def test_reordered_rows_repeated_keys_schema_and_flags(self):
        one, two = feature(1), feature(2)
        for bad in [page(two, one), page(one, one), page(one, two, more=True)]:
            self.refused(256, debris.validate_pages, [bad], [1, 2])
        for bad in [page(one, two, wkid=3857), page(one, feature(2, GlobalID=one["attributes"]["GlobalID"].upper())),
                    page(one, feature(2, LF_MSW=True)), page(one, feature(2, Transfer_Station=2)),
                    page(one, feature(2, Longitude="west")), page(one, feature(2, GlobalID="-"*36)),
                    page(one, feature(2, Extra=1)), page(one, dict(two, geometry={"x": 1}))]:
            self.refused(254, debris.validate_pages, [bad], [1, 2])
        result = debris.validate_pages([page(dict(one, geometry=None), two)], [1, 2])
        self.assertIsNone(result[0][-1])

    def test_errors_inside_a_successful_http_response(self):
        for bad in [response(error="no"), dict(status=503, body=b"{}"), dict(status=200, body=b"")]:
            self.refused(256, debris.decode, bad)
        for body in [b'{"x":null,"x":1}', b'{"x":NaN}', b'{"v":Infinity}']:
            self.refused(254, debris.decode, dict(status=200, body=body))
        for body in [b'{"x":', b'\xff']:
            self.refused(531, debris.decode, dict(status=200, body=body))
        self.refused(531, debris.checked, lambda: debris.validate_pages([response(spatialReference=None)], [1]))
