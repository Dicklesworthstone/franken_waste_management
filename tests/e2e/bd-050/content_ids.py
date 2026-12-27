"""Optional content checks for the v3 W0 records already validated by compiled.py.

Use the caller's b3sum. Only the bytes go to stdin. No path, command or hash
domain supplied by the archive is used to choose the program or its arguments.
The compiler's IDs bind data, but confer no authority or source permissions.
"""
from collections import defaultdict
from functools import lru_cache
import re
from struct import pack
import subprocess

from check import require
from compiled import dimensions, quantity, scale

COMPILER = "org.frankensim.xtask.matdb-pack."
MATERIAL = "org.frankensim.fs-matdb."


def hasher(program):
    require(program.is_absolute(), "supply the absolute path of a trusted b3sum executable")
    try:
        exe = program.resolve(strict=True)
    except (OSError, RuntimeError) as error:
        raise ValueError("cannot resolve the supplied b3sum path") from error
    require(exe.is_file(), "supply the trusted b3sum executable")

    # Identical records in the two builds can share a calculation. A change
    # to even one byte, or to the domain, requires a new calculation.
    @lru_cache(maxsize=4096)
    def derive(domain, data):
        try:
            result = subprocess.run([exe, "--no-names", "--num-threads", "1", "--derive-key", domain],
                                    input=data, capture_output=True, timeout=15, env={"LC_ALL": "C"})
        except subprocess.TimeoutExpired as error:
            raise ValueError("b3sum timed out") from error
        except OSError as error:
            raise ValueError("cannot run the supplied b3sum executable") from error
        require(result.returncode == 0 and not result.stderr and re.fullmatch(rb"[0-9a-f]{64}\n", result.stdout),
                "b3sum must support --derive-key, --num-threads and --no-names and return one digest")
        return bytes.fromhex(result.stdout.decode("ascii"))

    return derive


def size(n):
    return pack("<Q", n)


def frame(*parts):
    # Content IDs use little-endian u64 lengths, unlike the W0 bundle digest.
    data = bytearray()
    for part in parts:
        raw = part.encode() if isinstance(part, str) else part
        data.extend(size(len(raw)))
        data.extend(raw)
    return bytes(data)


def source_metadata(derive, manifest, source):
    fields = defaultdict(list)
    for line in manifest.splitlines()[1:]:
        key, *parts = line.split("\t")
        fields[key].append(parts)
    material, _, profile = fields["source"][0]
    citation, license_id = fields["citation"][0][0], fields["license"][0][0]
    body = frame(size(1), size(len(fields["property"])), size(len(fields["axis"])),
                 fields["pack_id"][0][0], fields["redistribution"][0][1], citation,
                 license_id, material, profile, source)
    for key in ("property", "axis"):
        for original, name, kind in sorted(fields[key]):
            body += frame(original, name, quantity("K") if kind == "absolute-temperature" else kind)
    artifact = derive(COMPILER + "source-file.v1", source)
    provenance = (citation + f" [source:{material}]", license_id, artifact)
    return material, derive(COMPILER + "source-envelope.v3", body), provenance


def literal_id(derive, number, unit):
    return derive(COMPILER + "source-literal.v1", frame(number, unit))


def decision_id(derive, row, source, pack_id):
    fields = frame(row["compiler"], row["subject"], row["verdict"], row["reason_code"], row["detail"])
    fields += frame("source_hash", b"\x01", source) if source else frame("source_hash", b"\x00")
    return derive(COMPILER + "decision.v1", fields + frame("pack_hash", b"\x01", pack_id))


def claim_id(derive, name, number, unit, support, observation, provenance):
    dims = dimensions(unit)
    value = pack("<d", float(number) * scale(unit))
    body = frame(name, dims, "scalar", value, dims)
    for axis, low, high, _ in support:
        body += frame(axis, pack("<d", float(low)), pack("<d", float(high)))
    body += frame("unstated", "tabulated-only", observation, *provenance, quantity(unit), size(len(support)))
    for axis, _, _, kind in support:
        body += frame(axis, quantity(kind))
    return derive(MATERIAL + "property-claim.v3", body)


def check(derive, packet, binary, decisions, identities):
    """Follow each accepted TSV row through the normalization and compiler decisions."""
    source = packet["sources"][0]["text"].encode()
    material, envelope, provenance = source_metadata(derive, packet["manifest"], source)
    artifact = provenance[2]
    pack_id = derive(MATERIAL + "normalized-pack.v3", binary)
    require(all(row["pack_hash"] == pack_id.hex() for row in decisions), f"wrong pack hash for {material}")
    claims, observations = identities
    records = {"output": b"", "pack": envelope, f"source:{material}": artifact}
    observed, scalars, axes = {}, {}, defaultdict(list)
    for line in source.splitlines()[1:]:
        tag, key, *args = line.decode().split("\t")
        record = derive(COMPILER + "source-record.v1", line)
        if tag == "observation":
            specimen, method, note = args
            # The v1 dataset appends the artifact hash without a length.
            body = frame(specimen, method, record, note, *provenance[:2]) + artifact
            observed[key] = derive(MATERIAL + "observation-dataset.v1", body)
            require(observations[note] == observed[key].hex(), f"wrong observation ID for {key}")
            records[f"observation:{key}"] = record
        elif tag == "scalar":
            parent, prop, value, unit, _ = args
            scalars[key] = parent, prop.replace("_", "-"), value, unit
            records[f"claim:{key}"] = record
            records[f"normalization:{key}:scalar"] = literal_id(derive, value, unit)
        elif tag == "uncertainty":
            records[f"claim:{key}:uncertainty"] = record
        else:
            require(tag == "validity", "expected a W0 validity row")
            axis, low, high, kind = args
            axis = axis.replace("_", "-")
            axes[key].append((axis, low, high, kind))
            records[f"normalization:{key}:validity:{axis}"] = record
    for key, (parent, prop, value, unit) in scalars.items():
        expected = claim_id(derive, prop, value, unit, sorted(axes[key]), observed[parent], provenance)
        require(claims[prop] == expected.hex(), f"wrong claim ID for {key}")
    for row in decisions:
        subject = row["subject"]
        binding = envelope if subject.startswith(("mapping:", "manifest:")) else records[subject]
        require(row["source_hash"] == binding.hex(), f"wrong source hash for {subject}")
        require(row["case_id"] == decision_id(derive, row, binding, pack_id).hex(),
                f"wrong compiler decision ID for {subject}")


def check_literals(derive, literals):
    for (value, unit), ident in literals.items():
        require(ident == literal_id(derive, value, unit), f"wrong normalization ID for {value} {unit}")
