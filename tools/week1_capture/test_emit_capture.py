"""CMR protocol boundaries with synthetic metadata, never a service availability test."""
from hashlib import sha256, sha512
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import emit_capture as emit
from emit_capture import canonical, payload

STAMP = "2023-03-15T12:00:00Z"
NAME = "EMIT_L2B_CH4PLM_002_20230315T120000_000002"


def row(index):
    name = NAME[:-6]+f"{index:06d}"
    return {"meta": {"provider-id": "LPCLOUD", "concept-id": f"G{index}-LPCLOUD", "revision-id": 3,
                     "revision-date": "2023-03-15T12:00:00.234Z",
                     "native-id": name, "concept-type": "granule", "collection-concept-id": emit.COLLECTIONS["PLM"]},
            "umm": dict(GranuleUR=name, CollectionReference=dict(ShortName="EMITL2BCH4PLM", Version="002"),
                        TemporalExtent=dict(SingleDateTime=STAMP))}


def pages(count=3):
    data = []
    after = None
    for start in range(0, count+emit.PAGE_SIZE, emit.PAGE_SIZE):
        last = min(start+emit.PAGE_SIZE, count)
        items = [row(i) for i in range(start+1, last+1)]
        raw = canonical(dict(hits=count, items=items))
        nxt = f'["lpcloud",1678881600000,{last}]' if items else None
        rec = dict(kind="PLM", url="https://"+emit.HOST+emit.query("PLM"), media=emit.MEDIA,
                   size=len(raw), sha256=sha256(raw).hexdigest(), hits=count, received=STAMP, after=after, next=nxt)
        data.append((raw, rec))
        after = nxt
    return data


def replay(records):
    return sum(len(items) for _, items in emit.pages("PLM", lambda k, path, i, c: records[i]))


class Paging(unittest.TestCase):
    def test_short_full_and_multiple_pages_include_a_tail(self):
        for n in (1, 1000, 1002):
            data = pages(n)
            self.assertEqual(replay(data), n)
            data[-1][1]["next"] = data[0][1]["next"]
            with self.assertRaises(payload.Refusal):
                replay(data)

    def test_cursors_totals_and_body_are_bound(self):
        for page, field, value in ((0, "hits", 5), (0, "url", "https://example.org"), (0, "kind", "ENH"),
                                   (0, "after", "[]"), (1, "after", None), (0, "next", '["lpcloud",1678881600000,4]'),
                                   (0, "size", 1), (0, "media", "text/html"), (1, "sha256", "0"*64)):
            with self.subTest(field=field):
                data = pages()
                data[page][1][field] = value
                with self.assertRaises(payload.Refusal):
                    replay(data)

    def test_repinning_reordered_duplicated_or_short_items_fails(self):
        for indices in ((2, 1, 3), (1, 1, 3), (1, 3)):
            data = pages()
            raw = canonical(dict(hits=3, items=[row(i) for i in indices]))
            data[0] = raw, dict(data[0][1], sha256=sha256(raw).hexdigest(), size=len(raw))
            with self.assertRaises(payload.Refusal):
                replay(data)

    def test_collection_version_identity_and_dates(self):
        for key, value in (("CollectionReference", dict(ShortName="EMITL2BCH4PLM", Version="001")),
                           ("GranuleUR", "substitute"), ("TemporalExtent", dict(SingleDateTime="2019-01-01T00:00:00Z"))):
            item = row(2)
            item["umm"][key] = value
            with self.assertRaises(payload.Refusal):
                emit.page_key("PLM", item, emit.utc(STAMP))

    def test_revision_brackets_the_observation_and_individual_page_capture(self):
        for revised in ("2023-03-15T11:59:59.999Z", "2023-03-15T12:00:01Z", "2023-03-15T12:00:00", None):
            with self.subTest(revised=revised):
                data = pages(1)
                item = row(1)
                item["meta"]["revision-date"] = revised
                raw = canonical(dict(hits=1, items=[item]))
                data[0] = raw, dict(data[0][1], sha256=sha256(raw).hexdigest(), size=len(raw))
                data[-1][1]["received"] = "2023-03-15T12:01:00Z"
                with self.assertRaises(payload.Refusal):
                    replay(data)

    def test_enhancement_must_end_by_the_revision(self):
        item = row(1)
        item["meta"]["collection-concept-id"] = emit.COLLECTIONS["ENH"]
        item["umm"].update(CollectionReference=dict(ShortName="EMITL2BCH4ENH", Version="002"),
                           TemporalExtent=dict(RangeDateTime=dict(BeginningDateTime=STAMP,
                                                                  EndingDateTime="2023-03-15T12:00:12Z")))
        captured = emit.utc("2023-03-15T12:00:30Z")
        with self.assertRaises(payload.Refusal):
            emit.page_key("ENH", item, captured)
        item["meta"]["revision-date"] = "2023-03-15T12:00:15.570Z"
        self.assertEqual(emit.page_key("ENH", item, captured), ["lpcloud", 1678881600000, 1])

    def test_archive_cutoff_and_incomplete_inventory(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            data = pages()
            for i, (raw, _) in enumerate(data):
                emit.write_new(root / f"PLM-{i:03}.json", raw)
            body = canonical(dict(format=emit.FORMAT, pages=[r for _, r in data]*2))
            emit.write_new(root/"manifest.json", body)
            pin = sha256(body).hexdigest()
            with self.assertRaises(payload.Refusal) as err:
                emit.manifest(root, pin, "2023-03-15T11:59:59Z")
            self.assertEqual((err.exception.code, err.exception.status), (253, 5))
            with self.assertRaises(payload.Refusal):
                list(emit.replay(root, emit.manifest(root, pin, STAMP)))
            with self.assertRaises(payload.Refusal):
                emit.manifest(root, "1"*64, STAMP)
            with self.assertRaises(FileExistsError):
                emit.write_new(root/"manifest.json", b"other")
            self.assertEqual((root/"manifest.json").read_bytes(), body)


class Previews(unittest.TestCase):
    def test_public_paths_only(self):
        path = "EMITL2BCH4PLM.002/"+NAME+"/"+NAME+".png"
        source = emit.PUBLIC+path
        target = "https://"+emit.CDN+"/s3-"+"f"*32+"/lp-prod-public.s3.us-west-2.amazonaws.com/"+path
        self.assertTrue(emit.redirect(target, source).endswith(path))
        for bad in (target.replace("https:", "http:"), target.replace("public", "protected"),
                    target.replace(emit.CDN, "other.example.org"), target+"x", target+"#x"):
            with self.assertRaises(payload.Refusal):
                emit.redirect(bad, source)

    def test_metadata_checksum_even_with_fresh_local_digest(self):
        raw = b"\x89PNG\r\n\x1a\n"+b"fixture"
        name = NAME+".png"
        entry = dict(Format="PNG", Name=name, SizeInBytes=len(raw),
                     Checksum=dict(Algorithm="SHA-512", Value=sha512(raw).hexdigest()))
        url = emit.PUBLIC+"EMITL2BCH4PLM.002/"+NAME+"/"+name
        item = dict(GranuleUR=NAME, RelatedUrls=[dict(Type="GET RELATED VISUALIZATION", URL=url)],
                    DataGranule=dict(ArchiveAndDistributionInformation=[entry]))
        description = emit.preview(item)
        emit.verify_png(raw, description)
        with self.assertRaises(payload.Refusal):
            emit.verify_png(raw[:-1]+b"X", description)
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            altered = raw[:-1]+b"X"
            emit.write_new(root/name, altered)
            with self.assertRaises(payload.Refusal):
                emit.image(root, item, dict(description, sha256=sha256(altered).hexdigest(), received=STAMP))
        for bad in (dict(item, RelatedUrls=[]), dict(item, GranuleUR=NAME.replace("002_", "001_"))):
            with self.assertRaises(payload.Refusal):
                emit.preview(bad)


if __name__ == "__main__":
    unittest.main()
