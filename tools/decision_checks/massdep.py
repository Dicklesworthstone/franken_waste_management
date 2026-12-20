"""Local MassDEP account records, land disposal geometry and separate operator reports."""
from collections import Counter, defaultdict
from decimal import Decimal
import io
import math
import struct
import zipfile

from asset_sources import citation, clean, record, require
from operations import sheet

# Inverse of the pinned Mainland state-plane projection (GRS 1980, metres).
# Stored coordinates are for display. The source survey accuracy is a separate field.
A = 6378137.0
F = 1 / 298.257222101
E = math.sqrt(F * (2-F))


def t(phi):
    s = E * math.sin(phi)
    return math.tan(math.pi/4-phi/2) / ((1-s)/(1+s))**(E/2)


def m(phi):
    return math.cos(phi) / math.sqrt(1-(E*math.sin(phi))**2)


P1, P2 = map(math.radians, (41+43/60, 42+41/60))
N = math.log(m(P1)/m(P2)) / math.log(t(P1)/t(P2))
SCALE = A*m(P1) / (N*t(P1)**N)
RHO = SCALE*t(math.radians(41))**N


def geographic(x, y):
    dx, dy = x-200000, RHO-(y-750000)
    lon = -71.5 + math.degrees(math.atan2(dx, dy)/N)
    u = (math.hypot(dx, dy)/SCALE)**(1/N)
    phi = math.pi/2 - 2*math.atan(u)
    for _ in range(6):
        s = E*math.sin(phi)
        phi = math.pi/2 - 2*math.atan(u*((1-s)/(1+s))**(E/2))
    lat, lon = round(math.degrees(phi), 7), round(lon, 7)
    require(-74 < lon < -69 and 41 <= lat < 43, "point outside the Massachusetts map extent")
    return [lon, lat]


def attributes(raw):
    n, start, stride = struct.unpack_from("<IHH", raw, 4)
    columns = []
    pos = 1
    for off in range(32, start-1, 32):
        label = raw[off:off+11].split(b"\0")[0].decode("ascii")
        width = raw[off+16]
        columns.append((label, pos, pos+width))
        pos += width
    require(pos == stride and start+n*stride <= len(raw), "incomplete GIS attributes")
    for pos in range(start, start+n*stride, stride):
        require(raw[pos] == 32, "deleted GIS attribute")
        yield {k: raw[pos+a:pos+b].decode("utf-8").strip() for k, a, b in columns}


def features(archive, layer, expected):
    require(archive.read(layer+".cpg").strip() == b"UTF-8", "GIS codepage")
    dbf = attributes(archive.read(layer+".dbf"))
    shp = archive.read(layer+".shp")
    require(struct.unpack_from("<i", shp, 32)[0] == expected, "unexpected geometry")
    pos = 100
    for i, row in enumerate(dbf, 1):
        n, size = struct.unpack_from(">ii", shp, pos)
        pos += 8
        end = pos+2*size
        require(i == n and end <= len(shp) and struct.unpack_from("<i", shp, pos)[0] == expected,
                "geometry and attributes disagree")
        if expected == 1:
            require(size == 10, "invalid point")
            geom = geographic(*struct.unpack_from("<dd", shp, pos+4))
        else:
            parts, points = struct.unpack_from("<ii", shp, pos+36)
            require(0 < parts <= points and pos+44+4*parts+16*points == end, "invalid polygon size")
            offsets = [*struct.unpack_from(f"<{parts}i", shp, pos+44), points]
            require(offsets[0] == 0, "invalid ring start")
            xy = [geographic(*p) for p in struct.iter_unpack("<dd", shp[pos+44+parts*4:end])]
            geom = [xy[a:b] for a, b in zip(offsets, offsets[1:])]
            require(all(len(r) >= 4 and r[0] == r[-1] for r in geom), "unclosed disposal boundary")
        yield i, row, geom
        pos = end
    require(pos == len(shp), "extra GIS record")


def geometry(raw):
    by_key = defaultdict(list)
    prior = {}
    with zipfile.ZipFile(io.BytesIO(raw)) as z:
        # Point and polygon files are ordered differently. Account alone is not
        # unique either. The original GIS area string distinguishes the parts.
        pts = {}
        for i, item, point in features(z, "SW_LD_PT", 1):
            key = item["RO_ACCT"], item["REG_OBJ_ID"], item["ACRES"]
            require(key not in pts, "duplicate land disposal reference")
            pts[key] = i, point
        for i, item, rings in features(z, "SW_LD_POLY", 5):
            key = item["RO_ACCT"], item["REG_OBJ_ID"], item["ACRES"]
            j, point = pts.pop(key)
            by_key[key[0]].append(dict(layer="SW_LD_POLY", row=i, point_layer="SW_LD_PT", point_row=j,
                                       reg_object=key[1], point=point, rings=rings, acres=key[2],
                                       map_accuracy_field=item["L_ACC_EST"], map_date=item["L_DATE"],
                                       map_type=item["L_TYPE"], map_method=item["L_METH"],
                                       liner=item["LF_LINER"], cap=item["CAP_STATUS"], waste=item["WASTE_TYPE"],
                                       possible_default_area=Decimal(key[2]) == Decimal("29.9"),
                                       status=item["STATUS"], category=item["CATGRPGIS"]))
        require(not pts, "unmatched land disposal point")
        for i, item in enumerate(attributes(z.read("SW_LD_POLY_DAT.dbf")), 1):
            key = item["RO_ACCT"]
            require(key not in prior, "duplicate GIS operation")
            prior[key] = dict(row=i, status=item["STATUS"], classification=item["CLASSLAST"])
        for layer in ("COMBUSTION", "COMBUSTION_HISTORIC", "HF_CD_PROC", "HF_TRANSFER",
                      "HF_TRANS_SM", "HF_WWCOOTH", "OPX_RECY_CONV"):
            name = "BWP_PT_" + layer
            for i, item, point in features(z, name, 1):
                by_key[item["RO_ACCT"]].append(dict(layer=name, row=i, point=point, facility=item["FAC_ID"],
                    name=item["SITE_NAME"], city=item["TOWN"], address=item["ADDRESS"], activity=item.get("CLASS_TYPE")))
    return by_key, prior


def classify(group, code):
    if group == "Land Disposal":
        if code.endswith("CSU-DG"):
            return "dumping_ground"
        require(code.removeprefix("Clsd") in {"CLF", "CLFNMN", "CSU-LF", "LF", "SMLF", "CLSGLF"},
                "unclassified disposal operation")
        return "state_landfill"
    return {"LGTRAN": "transfer", "SMTRAN": "transfer", "CMBUST": "combustion", "CDLG": "cd_recycling",
            "LGHNDL": "handling", "SMHNDL": "handling", "CMPOST": "compost"}[code.removeprefix("Clsd")]


def anchor(parts):
    # Only a single distinct supplied point can locate an account in the county count.
    unique = {tuple(p["point"]) for p in parts}
    return list(unique.pop()) if len(unique) == 1 else None


def sites(pages):
    by_key, prior = geometry(pages["ma-shapes"]["body"])
    seen = set()
    for i, r in sheet(pages["ma-master"]["body"], 2):
        if i == 1:
            require((r["W"], r["AF"], r["AI"], r["AJ"]) == ("RO_ACCT", "SiteName", "Status", "TPD_Max"),
                    "unexpected AllSites schema")
            continue
        key = r["W"]
        require(key.isdigit() and key not in seen and r["AI"] in ("Active", "Inactive", "Closed"),
                "invalid master account or status")
        seen.add(key)
        parts = by_key.pop(key, [])
        old = prior.pop(key, None)
        kind = classify(r["C"], r["D"])
        info = {"RO_ACCT": key, "Status (Aug 2026)": r["AI"], "Class": r["E"], "Code": r["D"],
                "Master area (acres)": r.get("A"), "Active year": r.get("B"), "Closure year": r.get("F"),
                "Actual or expected inactive year": r.get("N"), "Closure status": r.get("O"),
                "Waste category": r.get("P"), "Liner": r.get("Q"), "Legacy ID": r.get("S"),
                "Reported maximum (tons/day)": r.get("AJ"), "Open days": r.get("U"), "Region": r.get("V")}
        obj = record("ma:"+key, r["AF"], "MA", [kind], "ma-master", i, address=r.get("AH"), city=r.get("R"),
                     county=r.get("M"), details=info, point=anchor(parts))
        obj.update(geometry=parts, earlier=old, status=r["AI"], links=[])
        if old and old["status"] != r["AI"]:
            obj["issues"].append("Status differs from GIS release")
        if any(p.get("possible_default_area") for p in parts):
            # MassGIS describes 29.9 acres as a fallback when buffering some points.
            # Equality alone cannot prove how this particular outline was made.
            obj["issues"].append("Possible default area (29.9 acres)")
        if r["AI"] == "Active" and r.get("U") == "0":
            obj["issues"].append("Active with zero reported open days")
        if parts and not obj["point"]:
            obj["issues"].remove("No usable point")
            obj["issues"].append("Multiple mapped locations")
        yield obj
    require(len(seen) == 1410 and not prior, "unbound MassDEP accounts")
    # Further recycling and conversion activities have no row in the master.
    # Never collapse two activities because they share an account or location.
    codes = {"GPCMPT": "compost", "IPCMPT": "compost", "GPRECY": "recycling",
             "IPRECY": "recycling", "IPCNVR": "conversion", "GPDGST": "digester"}
    for key, parts in sorted(by_key.items()):
        require(key.isdigit() and all(p["layer"] == "BWP_PT_OPX_RECY_CONV" for p in parts),
                "GIS point without a master account")
        item = parts[0]
        require(all(p["facility"] == item["facility"] for p in parts), "competing GIS facility identifiers")
        obj = record("magis:"+key, item["name"], "MA", sorted({codes[p["activity"]] for p in parts}),
                     "ma-shapes", item["row"], point=anchor(parts), city=item["city"], address=item["address"],
                     details={"RO_ACCT": key, "GIS activity codes": [p["activity"] for p in parts]})
        obj.update(geometry=parts, links=[])
        yield obj


def reports(raw):
    for tab in range(2, 11):
        data = dict(sheet(raw, tab))
        require("2025" in data[2]["A"] and data[3]["A"].startswith("Facility Name:")
                and data[4]["B"] == "Tons", "unexpected MRF worksheet")
        materials = []
        for n, r in data.items():
            if n <= 4:
                continue
            material = clean(r.get("A"))
            residue = material == "Residue Sent for Solid Waste Disposal"
            value = clean(r.get("B"))
            if value:
                require(Decimal(value).is_finite() and Decimal(value) >= 0, "invalid MRF quantity")
            materials.append(dict(row=n, material=material, tons=value or None, residue=residue,
                                  destinations=clean(r.get("C")), glass_market=clean(r.get("D"))))
            if residue:
                # Inbound material may follow the outbound table on the same sheet.
                break
        require(materials and materials[-1]["residue"] and materials[-1]["tons"], "missing MRF residue")
        obj = record(f"mrf:2025:{tab}", data[3]["A"].split(":", 1)[1], "MA", ["mrf"], "ma-mrf", 3,
                     details={"Sheet": tab, "Calendar year": 2025, "Residue (tons)": materials[-1]["tons"]})
        obj.update(materials=materials, links=[])
        yield obj


def landfill_counts(rows):
    """Account counts only. Preserve the unmapped bucket and the original waste class."""
    groups = defaultdict(list)
    for r in rows:
        if "state_landfill" in r["kinds"]:
            groups[r["map_county"] or "unassigned"].append(r)
    return {area: dict(accounts=len(group), status=dict(Counter(r["status"] for r in group)),
                       active_waste=dict(Counter(r["details"].get("Waste category", "unknown")
                                                 for r in group if r["status"] == "Active")))
            for area, group in groups.items()}


def collect(pages, docs):
    docs.update({k: citation(page) for k, page in pages.items()})
    docs["ma-master"]["sheet"] = "AllSites"
    operations = list(sites(pages))
    waste = list(reports(pages["ma-mrf"]["body"]))
    master = [o for o in operations if o["source"] == "ma"]
    active = [o for o in master if o["status"] == "Active"]
    footprint = [o for o in operations if any("rings" in p for p in o["geometry"])]
    stats = dict(accounts=len(master), gis_only=len(operations)-len(master), mapped_accounts=len(footprint),
                 polygons=sum("rings" in p for o in footprint for p in o["geometry"]),
                 possible_default_areas=sum(p.get("possible_default_area", False)
                                            for o in footprint for p in o["geometry"]),
                 status=dict(Counter(o["status"] for o in master)),
                 active=dict(Counter(o["kinds"][0] for o in active)),
                 changed=sum(bool(o["earlier"]) and o["earlier"]["status"] != o["status"] for o in master),
                 mrf_reports=len(waste), residue_tons=format(sum(Decimal(o["materials"][-1]["tons"]) for o in waste), ".2f"))
    return operations+waste, stats
