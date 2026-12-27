"""Read back just the scalar, point-supported W0 subset of the normalized v3 material format.

The compiler's catalog rebuilds its own packs. Check what matdb-pack actually wrote, even
when both output files and the summary agree. Counts below come from the public W0 rows.
Opaque IDs let us compare references across files. They do not authenticate the compiler.
"""
from collections import defaultdict
from struct import pack

from check import framed, require

COMPILER = "frankensim-matdb-pack-compiler-v3"
TERMS = "Attributed W0 numerical estimates only. Retain the source and companion."
SI = "SI-six-base[m,kg,s,K,A,mol]"
# Exponents in the compiler's order, followed by the typed quantity descriptor.
DIMENSIONS = {
    "kg/kg": (0, 0, 0, 0, 0, 0),
    "kg/m3": (-3, 1, 0, 0, 0, 0),
    "L/kg": (3, -1, 0, 0, 0, 0),
    "1": (0, 0, 0, 0, 0, 0),
    "K": (0, 0, 0, 1, 0, 0),
    "Pa": (-1, 1, -2, 0, 0, 0),
}


def citation(rows, bundle):
    references = ", ".join(sorted({row["source_ref"] for row in rows.values()}))
    return f"US EPA {references}. FrankenWaste W0 {bundle}"


def note(row):
    digest = framed(s.strip().encode() for s in row.values())
    return f"Estimated W0 prior {digest}. No field observation. Use the bound companion for the exact literals."


def text(value):
    raw = value.encode()
    return pack("<I", len(raw)) + raw


def dimensions(unit):
    return pack("<6b", *DIMENSIONS[unit])


def quantity(unit):
    # A typed absolute temperature differs from a temperature difference.
    kind = b"\x01\x01\x00\x00\x01" if unit == "K" else bytes(5)
    return b"\x01" + dimensions(unit) + kind


def scale(unit):
    return 0.001 if unit == "L/kg" else 1.0


class Reader:
    def __init__(self, material, data):
        self.material, self.data, self.pos = material, data, 0

    def take(self, size):
        end = self.pos + size
        require(end <= len(self.data), f"truncated compiled {self.material} at byte {self.pos}")
        result = self.data[self.pos:end]
        self.pos = end
        return result

    def expect(self, value, field):
        start = self.pos
        require(self.take(len(value)) == value, f"wrong compiled {self.material} {field} at byte {start}")

    def name(self):
        return self.take(int.from_bytes(self.take(4), "little")).decode()

    def identifiers(self, count, field):
        self.expect(pack("<I", count), f"{field} count")
        previous = bytes(32)
        for _ in range(count):
            current = self.take(32)
            require(previous < current, f"invalid or unordered {self.material} {field} ID")
            yield current
            previous = current


def check(content, material, rows, scalars, conditions, bundle, decisions, *, literals=None):
    reader = Reader(material, content)
    expect = reader.expect
    sources = {d["subject"]: bytes.fromhex(d["source_hash"]) for d in decisions}
    root = sources["pack"]
    require(all(h == root for k, h in sources.items() if k.startswith(("manifest:", "mapping:"))),
            f"crossed manifest decisions for {material}")
    expect(b"FSMATPK\0" + pack("<I", 3), "format")
    expect(text("waste-v1." + material) + text(COMPILER) + root + text(TERMS), "header")
    provenance = (text(citation(rows, bundle) + f" [source:{material}]") + text("T-OPEN")
                  + b"\x01" + sources["source:" + material])

    observations, claims = {}, {}
    by_source = {sources["observation:" + key]: row for key, row in rows.items()}
    for identity in reader.identifiers(len(rows), "observation"):
        specimen, method = reader.name(), reader.name()
        row = by_source.pop(reader.take(32), None)
        require(row and specimen == material and method == "Citation only. " + row["source_ref"],
                f"wrong compiled observation for {material}")
        expected = note(row)
        expect(text(expected) + provenance, row["claim_id"])
        observations[expected] = identity.hex()

    support = defaultdict(dict)
    for point, axis, low, high, unit in conditions:
        support[point][axis.replace("_", "-")] = (low, high, unit)
    names = {prop.replace("_", "-"): point for point, (_, prop, _, _, _) in scalars.items()}
    receipts = []
    for identity in reader.identifiers(len(scalars), "claim"):
        name = reader.name()
        point = names.pop(name, None)
        require(point, f"unexpected or repeated compiled property for {material}")
        key, _, literal, unit, _ = scalars[point]
        claims[name] = identity.hex()
        expect(dimensions(unit) + quantity(unit) + b"\x00", f"{point} scalar type")
        expect(pack("<d", float(literal) * scale(unit)) + dimensions(unit), f"{point} value")
        receipts.append((b"\x00" + identity + b"\x00", literal, unit, sources[f"normalization:{point}:scalar"]))
        expect(pack("<I", len(support[point])), f"{point} axis count")
        for axis, (low, high, kind) in sorted(support[point].items()):
            expect(text(axis) + pack("<dd", float(low), float(high)) + b"\x01" + quantity(kind), f"{point} {axis}")
            for end, value in enumerate((low, high)):
                receipts.append((b"\x02" + identity + text(axis) + bytes([end]), value, kind, None))
        # Tabulated only, unstated statistical uncertainty, one matching observation.
        expect(b"\x00\x02" + pack("<I", 1) + bytes.fromhex(observations[note(rows[key])]) + provenance,
               f"{point} uncertainty, observation or attribution")

    expect(pack("<II", 0, len(receipts)), "joint statistics or normalization count")
    # Scalar targets precede validity targets. Each group follows claim ID order.
    # The compiler identifies a source literal by its exact spelling and unit.
    # A scalar decision gives its ID directly. A validity decision names the
    # whole row, so check both endpoint IDs against every use across this build.
    if literals is None:
        literals = {}
    for target, value, unit, expected in sorted(receipts, key=lambda r: r[0][0]):
        expect(target, "normalization target")
        ident = reader.take(32)
        require(expected is None or ident == expected, f"wrong compiled {material} scalar source")
        require(ident != bytes(32) and ident == literals.setdefault((value, unit), ident),
                f"missing or inconsistent {material} literal ID for {value} {unit}")
        expect(dimensions(unit) + pack("<dd", scale(unit), 0.0) + text(unit) + text(SI) + b"\x00\x00",
               f"{unit} conversion")
    require(reader.pos == len(content), f"unexpected trailing data in compiled {material}")
    require(len(set(literals.values())) == len(literals), f"distinct source literals share an ID in {material}")
    return claims, observations
