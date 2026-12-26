"""GATE-MAT-01 development checks for crossed receipts and lost fields in real compiler output."""
import argparse
import json
import sys
from hmac import compare_digest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from matdb import (canonical, check_packs, check_receipt, check_source, check_tables, checked_tree, digest,
                   distinct, regular, release, require)


def outputs(root, label, material):
    prefix = root / "logs" / f"{label}-compile-{material}"
    run = root / label
    return (run / "source" / material, regular(run / "packs" / f"{material}.matdb"),
            regular(run / "returned" / f"{material}.json"),
            regular(Path(str(prefix) + ".stdout")), regular(Path(str(prefix) + ".stderr")))


def replay(root):
    # Only read the files written by matdb.py. Never run a recorded command.
    companion, groups, _ = release()
    summary = json.loads(regular(root / "summary.json"), object_pairs_hook=distinct)
    bundle = companion["bundle_digest"]
    require(summary["scope"] == "local_development_only" and compare_digest(summary["bundle_digest"], bundle),
            "wrong release")
    for label in ("first", "second"):
        run = root / label
        checked_tree(run / "source", [*groups, "wastedb-ext.json"])
        checked_tree(run / "returned", (f"{m}.json" for m in groups))
        files, packs = {}, {}
        for m, rows in groups.items():
            directory, binary, inputs, stdout, stderr = outputs(root, label, m)
            files[m] = check_source(directory, m, rows, bundle)
            packs[m] = check_receipt(directory, m, rows, binary, inputs, stdout, stderr)
        check_packs(run / "packs", packs)
        bound = canonical(dict(companion, materials=files))
        require(regular(run / "source/wastedb-ext.json") == bound
                and compare_digest(digest(bound), summary["extension_digest"]),
                f"wrong source binding on the {label} run")
        require(canonical(packs) == canonical(summary["packs"]), f"different compiler outputs on the {label} run")
    return bundle, groups, sum(p["decision_count"] for p in packs.values())


def replace(data, before, after):
    require(before in data and before != after, f"ineffective change to {before!r}")
    return data.replace(before, after, 1)


def challenge(root, bundle, groups):
    rejected = 0

    def reject(name, check, *args):
        nonlocal rejected
        try:
            check(*args)
        except ValueError:
            rejected += 1
            return
        raise ValueError(f"accepted {name!r}")

    material = "msw_paper"
    rows = groups[material]
    folder, binary, packet, stdout, stderr = outputs(root, "first", material)
    manifest, props = (regular(folder / f"{f}.tsv") for f in ("manifest", "properties"))
    for before, after in [
        (b"bmp-per-dry-mass", b"bmp-per-volatile-solids"), (b"absolute-temperature", b"dimensional"),
        (b"EPA-WARM-v16-LFG", b"EPA-WARM-v16"), (b"waste-v1.msw_paper", b"waste-v1.msw_food"),
        (b"license\tT-OPEN", b"license\tT-SPEC"), (b"Retain the source", b"Discard the source"),
    ]:
        reject(before, check_tables, replace(manifest, before, after), props, material, rows, bundle)
    for before, after in [
        (b"basis_dry_mass", b"basis_wet_mass"), (b"180.0", b"181.0"), (b"230.0", b"240.0"),
        (b"130.0", b"131.0"), (b"273.15", b"298.15"), (b"L/kg", b"L/g"), (b"unstated", b"relative"),
        (b"sha256:", b"changed:"), (b"No field observation", b"Confirmed field observation"),
    ]:
        reject(before, check_tables, manifest, replace(props, before, after), material, rows, bundle)
    args = (folder, material, rows, binary)
    for changed in [
        replace(packet, b"{", b'{"format":"frankensim-material-source-inputs-v1",'),
        replace(packet, b"properties.tsv", b"another.tsv"), replace(packet, b"L/kg", b"L/g"),
        regular(root / "first/returned/msw_food.json"),
    ]:
        reject("altered source packet", check_receipt, *args, changed, stdout, stderr)
    decisions = [json.loads(line, object_pairs_hook=distinct) for line in stdout.splitlines()]
    # Change one subject per kind. Keep the number of decisions, pack ID and verdict intact.
    for code in sorted({d["reason_code"] for d in decisions}):
        i = next(i for i, d in enumerate(decisions) if d["reason_code"] == code)
        crossed = [dict(d, subject="unrelated") if j == i else d for j, d in enumerate(decisions)]
        reject(code, check_receipt, *args, packet, b"\n".join(map(canonical, crossed)), stderr)
    for field, value in [
        ("case_id", decisions[1]["case_id"]), ("source_hash", ""), ("pack_hash", "0" * 64),
        ("compiler", "changed"), ("verdict", "refuse"),
    ]:
        altered = [dict(decisions[0], **{field: value}), *decisions[1:]]
        reject(field, check_receipt, *args, packet, b"\n".join(map(canonical, altered)), stderr)
    reject("truncated binary", check_receipt, folder, material, rows, binary[:-1], packet, stdout, stderr)
    return rejected


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="output directory of a successful matdb.py run")
    directory = parser.parse_args().directory
    try:
        identity, materials, total = replay(directory)
        count = challenge(directory, identity, materials)
        print(f"Both runs matched {len(materials)} materials and {total} decisions each. Rejected {count} changes.")
    except (ValueError, KeyError, TypeError, OSError, ArithmeticError, AttributeError, RecursionError) as error:
        sys.exit(f"W0 compiler output check failed. {error}")
