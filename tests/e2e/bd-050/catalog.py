"""Evaluate the public W0 estimates and both endpoints through a local matdb-catalog.

The catalog compiles the isolated seed directory itself. Match its content hashes to
matdb-pack and its evaluated properties to the original W0 literals and conditions.
"""
import re
from collections import Counter, defaultdict
from decimal import Decimal

from check import canonical, framed, require

DIMENSION = {
    "1": "Dimensional(Dims(1))",
    "kg/kg": "Dimensional(Dims(1))",
    "kg/m3": "Dimensional(Dims(kg·m^-3))",
    "L/kg": "Dimensional(Dims(kg^-1·m^3))",
    "K": "Semantic(SemanticType { kind: AbsoluteTemperature, form: Static })",
    "Pa": "Dimensional(Dims(kg·m^-1·s^-2))",
}
SUFFIXES = ("", "_lower", "_upper")
INSPECT = "; inspect --pack without --at or --range for source conditions\n"


def coordinates(conditions):
    axes = defaultdict(dict)
    for point, axis, low, high, unit in conditions:
        require(low == high, f"unexpected range for {point}")
        axes[point][axis.replace("_", "-")] = (low, DIMENSION[unit])
    return axes


def query_point(axes):
    values = ", ".join(f'"{k}": {float(v)!r}' for k, (v, _) in sorted(axes.items()))
    kinds = ", ".join(f'"{k}": {t}' for k, (_, t) in sorted(axes.items()))
    return "QueryPoint { axes: {" + values + "}, axis_quantities: {" + kinds + "} }"


def card(material, rows, scalars, axes, key, bundle, pack_hash, stdout, stderr):
    """Check the selected identity, its observation, every support and the SI answer together."""
    require(not stderr, f"unexpected catalog warning for {key}")
    records = [tuple(line.split("\t")) for line in stdout.decode().splitlines()]
    claims = {r[2]: r[1] for r in records if r[0] == "claim" and len(r) == 6}
    observations = {r[4]: r[1] for r in records if r[0] == "observation" and len(r) == 5}
    ids = [*claims.values(), *observations.values()]
    require(len(claims) == len(scalars) and len(observations) == len(rows)
            and len(set(ids)) == len(ids) and all(re.fullmatch("[a-f0-9]{64}", i) for i in ids),
            f"missing or repeated catalog identity for {material}")
    references = ", ".join(sorted({row["source_ref"] for row in rows.values()}))
    wanted = [
        ("source", material), ("pack", "waste-v1." + material), ("family", "material"),
        ("manifest", f"data/matdb/seed-v1/{material}/manifest.tsv"), ("content-hash", pack_hash),
        ("citation", f"US EPA {references}. FrankenWaste W0 {bundle}"), ("license", "T-OPEN"),
        ("reuse-basis", "not-listed"), ("inspection-scope", "compiled material claims and observations"),
        ("value-basis", "coherent SI; quantity descriptors retain semantic kinds"),
        ("query-point", query_point(axes[key])),
    ]
    samples = {}
    for claim, row in rows.items():
        digest = framed(s.strip().encode() for s in row.values())
        note = (f"Estimated W0 prior {digest}. No field observation. "
                "Use the bound companion for the exact literals.")
        identifier = observations.get(note)
        require(identifier, f"missing W0 observation for {claim}")
        samples[claim] = identifier
        wanted.append(("observation", identifier, material, "Citation only. " + row["source_ref"], note))

    readings = {}
    for point, (claim, prop, literal, unit, _) in scalars.items():
        name = prop.replace("_", "-")
        ident = claims.get(name)
        require(ident, f"missing catalog property {name}")
        number = Decimal(literal)
        if unit == "L/kg":
            number = number.scaleb(-3)
        si = format(number.normalize(), "f")
        kind = DIMENSION[unit]
        wanted.extend([("claim", ident, name, kind, "TabulatedOnly", "Unstated"),
                       ("value", ident, si), ("claim-observation", ident, samples[claim])])
        for axis, (value, quantity) in axes[point].items():
            wanted.append(("axis", ident, axis, value, value, f"Some({quantity})"))
        readings[point] = (f"{name}={si} [{kind}; Estimate; claim={ident}; "
                           "ExactScalar; uncertainty=Unstated]")
    wanted.append(("evaluated-si", "; ".join(readings[key + suffix] for suffix in SUFFIXES)))
    require(Counter(records) == Counter(wanted), f"catalog response disagrees with {key} or its support")


def exercise(groups, quantities, bundle, packs, invoke):
    """Use the same expected calls to check live output and replay raw files without running a command."""
    evidence, counts = [], Counter()

    def query(step, args, status):
        stdout, stderr = invoke(step, args, status)
        evidence.extend([canonical([step, args, status]), stdout, stderr])
        return stdout, stderr

    for material, rows in sorted(groups.items()):
        scalars, conditions = quantities(rows)
        axes = coordinates(conditions)
        for key in sorted(rows):
            require(re.fullmatch("[a-zA-Z0-9._-]+", key), "invalid W0 claim id")
            base = ["--pack", material]
            for suffix in SUFFIXES:
                base.extend(["--property", scalars[key + suffix][1].replace("_", "-")])
            prop = scalars[key][1].replace("_", "-")
            point = {k: value for k, (value, _) in axes[key].items()}

            def args(state):
                return [*base, *(arg for k, v in sorted(state.items()) for arg in ("--at", f"{k}={v}"))]

            def refuse(label, state, why):
                name = f"catalog-{key}-{label}"
                stdout, stderr = query(name, args(state), 1)
                require(not stdout and stderr == f"error: {material}: {why}{INSPECT}".encode(),
                        f"unexpected refusal for {name}")

            result = query("catalog-" + key, args(point), 0)
            card(material, rows, scalars, axes, key, bundle, packs[material]["pack_hash"], *result)
            counts["estimates"] += 1
            counts["si_values"] += len(SUFFIXES)
            for axis, (value, kind) in sorted(axes[key].items()):
                missing = dict(point)
                del missing[axis]
                refuse("missing-" + axis, missing, f"{prop}: property '{prop}' axis '{axis}': coordinate "
                       f"quantity None disagrees with required Some({kind}); convert explicitly before querying")
                counts["missing_axis"] += 1
                outside = dict(point)
                outside[axis] = str(Decimal(value) + 1)
                refuse("outside-" + axis, outside, f"{prop}: extrapolation refused: the query point is outside "
                       f"the validity of every one of the 1 claim(s) for '{prop}'")
                counts["outside_axis"] += 1
            refuse("extra", dict(point, unlisted="1"), 'requested properties do not declare state axis "unlisted"')
            counts["undeclared_axis"] += 1
    return dict(counts, materials=len(groups), checks_digest=framed(evidence), reuse_basis="not-listed")
