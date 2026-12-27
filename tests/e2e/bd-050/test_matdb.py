"""GATE-MAT-01 development checks for crossed receipts and lost fields in real compiler output."""
import argparse
import json
import re
import shlex
import struct
import sys
from hmac import compare_digest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from matdb import (CONTEXT, canonical, catalog_seed, check_packs, check_receipt, check_tables, checked_tree,
                   command, comparison, crossed_refusal, digest, distinct, quantities, regular, release, require,
                   response, sha, source_report)
from step_log import parse_step
import catalog
import content_ids


def outputs(root, label, material):
    prefix = root / "logs" / f"{label}-compile-{material}"
    run = root / label
    return (run / "source" / material, regular(run / "packs" / f"{material}.matdb"),
            regular(run / "returned" / f"{material}.json"),
            regular(Path(str(prefix) + ".stdout")), regular(Path(str(prefix) + ".stderr")))


def recorded(root, name):
    return tuple(regular(root / "logs" / f"{name}.{stream}") for stream in ("stdout", "stderr"))


def check_reports(root, label, common):
    def result(step, verb):
        name = f"{label}-{step}"
        stdout, stderr = recorded(root, name)
        require(not stderr, f"unexpected stderr from {name}")
        env, _, _ = response(name, [*CONTEXT, "wastedb", verb], 0, 0, stdout)
        return env["result"]

    report = result("export", "pack")
    # Compare the recorded paths to each other. Never follow a path in an envelope.
    path = report["written_root"]
    suffix = "/catalog/data/matdb/seed-v1" if label == "catalog" else f"/{label}/source"
    require(Path(path).is_absolute() and path.endswith(suffix)
            and canonical(report) == canonical(dict(common, written_root=path)), f"wrong {label} export")
    if label != "catalog":
        preview = result("preview", "pack")
        plan = dict(admissions=[], commit_supported=False, effects=[], source_output=path, verbs=["wastedb.pack"])
        require(canonical(preview) == canonical(dict(common, plan=plan, written_root=None)), f"wrong {label} preview")
    require(canonical(result("compare", "upstream-diff")) == canonical(comparison(common, path)),
            f"wrong {label} comparison")
    return Path(path)


def check_crossed(root, groups, base):
    checked_tree(root / "crossed", (f"{m}.json" for m in groups))
    for m in groups:
        actual = "msw_food" if m == "msw_paper" else m
        require(regular(root / "crossed" / f"{m}.json") == regular(root / "second/returned" / f"{actual}.json"),
                f"wrong crossed input for {m}")
    stdout, stderr = recorded(root, "crossed-material")
    require(not stderr, "unexpected stderr from crossed-material")
    env, _, _ = response("crossed-material", [*CONTEXT, "wastedb", "upstream-diff"], 8, 8, stdout)
    return crossed_refusal(env, base / "crossed")


def reviewed_programs(binary, compiler, pin):
    """Hash only files the reviewer supplied. Never open an executable named by the log."""
    binary, compiler = binary.resolve(strict=True), compiler.resolve(strict=True)
    require(binary.is_file() and compiler.is_file(), "supply regular files for fwaste and the compiler")
    require(re.fullmatch("[a-f0-9]{64}", pin) and compare_digest(sha(compiler), pin),
            "the supplied compiler differs from its expected SHA-256")
    return {"fwaste": (str(binary), sha(binary)), "compiler": (str(compiler), pin)}


def program_paths(rows, summary, reviewed):
    require(len(rows) >= 3, "incomplete compiler log")
    require(all(isinstance(row.get("command"), str) for row in rows), "missing command string")
    first = shlex.split(rows[0]["command"])
    third = shlex.split(rows[2]["command"])
    require(len(first) > 4 and third and all(Path(p).is_absolute() and "\0" not in p for p in (first[4], third[0])),
            "missing absolute executable path")
    if reviewed is not None:
        for name, recorded_path in (("fwaste", first[4]), ("compiler", third[0])):
            path, expected = reviewed[name]
            require(recorded_path == path, f"wrong {name} path in the step log")
            require(compare_digest(summary[f"{name}_sha256"], expected), f"wrong {name} SHA-256 in the summary")
    return first[4], third[0]


def check_steps(root, rows, summary, companion, groups, base, refusal, catalog_calls, reviewed):
    binary, compiler = program_paths(rows, summary, reviewed)
    pins = {"FWASTE_WASTEDB_EXPECTED_BUNDLE": companion["bundle_digest"],
            "FWASTE_WASTEDB_EXPECTED_SIDECAR": companion["sidecar_root_digest"]}
    expected_steps = []

    def expect(name, argv, status=0):
        codes, actions = refusal if name == "crossed-material" else ([], [])
        expected = dict(log="ADR-VER-04", gate="GATE-MAT-01", bead="BD-050", run_id=summary["run_id"],
                        step=name, command=shlex.join(list(map(str, argv))), exit_code=status,
                        envelope_digest=digest(recorded(root, name)[0]), refusal_codes=codes, next_actions=actions)
        expected_steps.append(expected)

    def fw(name, *args, status=0):
        expect(name, command(binary, [*CONTEXT, "wastedb", *args], pins), status)

    for label in ("first", "second"):
        src, packs, returned = (base / label / part for part in ("source", "packs", "returned"))
        fw(label + "-preview", "pack", "--out", src, "--plan")
        fw(label + "-export", "pack", "--out", src)
        for m in sorted(groups):
            expect(label + "-compile-" + m, [compiler, "matdb-pack", "--manifest", src / m / "manifest.tsv",
                   "--out", packs / f"{m}.matdb", "--source-inputs", returned / f"{m}.json"])
        fw(label + "-compare", "upstream-diff", "--against", src, "--source-inputs", returned)
    fw("crossed-material", "upstream-diff", "--against", src, "--source-inputs", base / "crossed", status=8)
    if catalog_calls:
        workspace = base / "catalog"
        seed = workspace / "data/matdb/seed-v1"
        fw("catalog-export", "pack", "--out", seed)
        for name, args, status in catalog_calls:
            expect(name, ["env", f"CARGO_WORKSPACE_DIR={workspace}", compiler, "matdb-catalog", *args], status)
        fw("catalog-compare", "upstream-diff", "--against", seed, "--source-inputs", returned)
    match_steps(rows, expected_steps)


def match_steps(rows, expected):
    require(len(rows) == len(expected), "wrong step count")
    for row, want in zip(rows, expected, strict=True):
        require(canonical(row) == canonical(want), f"wrong command, status, output or remedy at {want['step']}")


def replay(root, *, require_catalog=False, steps=None, reviewed=None, derive=None):
    require(steps is not None or reviewed is None, "program review requires the original step log")
    companion, groups, held = release()
    summary = json.loads(regular(root / "summary.json"), object_pairs_hook=distinct)
    bundle = companion["bundle_digest"]
    require(not require_catalog or "catalog" in summary, "catalog evidence required. Run matdb.py with --catalog")
    use_catalog = require_catalog or "catalog" in summary or (root / "catalog").exists()
    fields = {"scope", "run_id", "bundle_digest", "extension_digest", "fwaste_sha256", "compiler_sha256", "packs"}
    children = {"first", "second", "crossed", "summary.json", "logs"}
    if use_catalog:
        fields.add("catalog")
        children.add("catalog")
    checked_tree(root, children)
    require(summary.keys() == fields and summary["scope"] == "local_development_only"
            and summary["run_id"].strip() and compare_digest(summary["bundle_digest"], bundle)
            and all(re.fullmatch("[a-f0-9]{64}", summary[k]) for k in ("compiler_sha256", "fwaste_sha256")),
            "wrong release")
    names = {"crossed-material"}
    catalog_calls = []
    for label in ("first", "second"):
        run = root / label
        checked_tree(run, ("source", "returned", "packs"))
        common = source_report(run / "source", companion, groups, held)
        path = check_reports(root, label, common)
        if label == "first":
            base = path.parent.parent
        require(path == base / label / "source", "crossed export paths")
        names.update(f"{label}-{part}" for part in ("preview", "export", "compare"))
        checked_tree(run / "returned", (f"{m}.json" for m in groups))
        packs, identities, literals = {}, {}, {}
        for m, rows in groups.items():
            directory, binary, inputs, stdout, stderr = outputs(root, label, m)
            names.add(f"{label}-compile-{m}")
            packs[m], identities[m] = check_receipt(directory, m, rows, bundle, binary, inputs, stdout, stderr,
                                                    literals=literals, derive=derive)
        if derive is not None:
            content_ids.check_literals(derive, literals)
        check_packs(run / "packs", packs)
        require(compare_digest(common["extension_digest"], summary["extension_digest"]), f"wrong {label} binding")
        require(canonical(packs) == canonical(summary["packs"]), f"different compiler outputs on the {label} run")
    refusal = check_crossed(root, groups, base)
    if use_catalog:
        seed = catalog_seed(root / "catalog")
        require(canonical(source_report(seed, companion, groups, held)) == canonical(common), "changed catalog inputs")
        require(check_reports(root, "catalog", common) == base / "catalog/data/matdb/seed-v1",
                "wrong catalog seed path")
        names.update(("catalog-export", "catalog-compare"))

        def read(name, args, status):
            names.add(name)
            catalog_calls.append((name, args, status))
            return recorded(root, name)

        result = catalog.exercise(groups, quantities, bundle, packs, identities, read)
        require(canonical(result) == canonical(summary["catalog"]), "wrong catalog summary")
    checked_tree(root / "logs", (f"{n}.{suffix}" for n in names for suffix in ("stdout", "stderr")))
    if steps is not None:
        check_steps(root, steps, summary, companion, groups, base, refusal, catalog_calls, reviewed)
    return bundle, groups, identities, sum(p["decision_count"] for p in packs.values())


def replace(data, before, after):
    require(before in data and before != after, f"ineffective change to {before!r}")
    return data.replace(before, after, 1)


def challenge_recovery(root, reject):
    source = json.loads(recorded(root, "second-export")[0], object_pairs_hook=distinct)["result"]["written_root"]
    directory = Path(source).parent.parent / "crossed"
    env = json.loads(recorded(root, "crossed-material")[0], object_pairs_hook=distinct)
    crossed_refusal(env, directory)
    refusal, = env["refusals"]
    action = refusal["next"]

    # Change both copies of the command together, as in a real regression.
    reference = ["fwaste", *CONTEXT, "wastedb", "bundle", "check", "--reference"]
    for wrong in [dict(action, argv=reference), dict(action, argv=[*action["argv"][:-1], "2026-01-02T00:00:00Z"]),
                  dict(action, why="Check the packaged reference")]:
        changed = dict(env, refusals=[dict(refusal, next=wrong)], next_actions=[wrong])
        reject("changed recovery", crossed_refusal, changed, directory, reason="wrong crossed-material refusal")
    reject("extra remedy", crossed_refusal, dict(env, next_actions=[action, action]), directory)
    for field, value in [("exit", 3), ("retry", "never"), ("evidence", ["sha256:" + "0" * 64])]:
        changed = dict(env, refusals=[dict(refusal, **{field: value})])
        reject(field, crossed_refusal, changed, directory, reason="wrong crossed-material refusal")
    reject("crossed packet directory", crossed_refusal, env, Path(source), reason="source directory")
    cause = refusal["cause"].replace("differ for msw_paper.", "differ for msw_paper_other.")
    changed = dict(env, refusals=[dict(refusal, cause=cause)])
    reject("crossed material name", crossed_refusal, changed, directory, reason="source directory")


def challenge_ids(derive, binary, packet, decisions, identities, literals, reject):
    """Change IDs without changing the source values or the number of decisions."""
    reject("relative b3sum", content_ids.hasher, Path("b3sum"), reason="absolute path")
    reject("b3sum directory", content_ids.hasher, Path(__file__).resolve().parent, reason="executable")

    def read(rows, bound=identities):
        content_ids.check(derive, packet, binary, rows, bound)

    def other(value):
        return ("1" if value[0] == "0" else "0") + value[1:]

    by_subject = {row["subject"]: row for row in decisions}
    point = "claim:msw2018.paper.bmp"
    source = by_subject[point]
    support = "normalization:msw2018.paper.bmp:validity:stp-"
    for subject, replacement in [
        (point, point + "_upper"),
        (point + ":uncertainty", point + "_lower:uncertainty"),
        (support + "temperature", support + "pressure"),
    ]:
        # Even an internally valid decision can point to the wrong TSV line.
        original = by_subject[subject]
        wrong = by_subject[replacement]["source_hash"]
        require(wrong != original["source_hash"], "ineffective source substitution")
        updated = dict(original, source_hash=wrong)
        updated["case_id"] = content_ids.decision_id(
            derive, updated, bytes.fromhex(wrong), bytes.fromhex(updated["pack_hash"])).hex()
        reject(subject, read, [updated if row is original else row for row in decisions], reason="wrong source hash")
    for changed in (dict(source, detail="Replaced the scalar."), dict(source, case_id=other(source["case_id"]))):
        reject("case ID", read, [changed if row is source else row for row in decisions],
               reason="wrong compiler decision ID")
    reject("pack hash", read, [dict(row, pack_hash=other(row["pack_hash"])) for row in decisions],
           reason="wrong pack hash")
    claims, observations = identities
    for i, entries in enumerate((claims, observations)):
        key = next(iter(entries))
        swapped = dict(entries, **{key: other(entries[key])})
        reject("content ID", read, decisions, (claims, swapped) if i else (swapped, observations),
               reason="wrong observation ID" if i else "wrong claim ID")
    changed = dict(literals)
    changed["273.15", "K"] = literals["101325", "Pa"]
    reject("temperature ID", content_ids.check_literals, derive, changed, reason="wrong normalization ID")


def challenge(root, bundle, groups, identities, steps=None, reviewed=None, derive=None):
    rejected = 0

    def reject(name, check, *args, reason=None, **kwargs):
        nonlocal rejected
        try:
            check(*args, **kwargs)
        except ValueError as error:
            if reason is not None:
                require(reason in str(error), f"unexpected rejection for {name}: {error}")
            rejected += 1
            return
        raise ValueError(f"accepted {name!r}")

    challenge_recovery(root, reject)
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
    args = (folder, material, rows, bundle, binary)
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
        ("compiler", "changed"), ("verdict", "refuse"), ("detail", " "), ("extra", "unbound"),
    ]:
        altered = [dict(decisions[0], **{field: value}), *decisions[1:]]
        reject(field, check_receipt, *args, packet, b"\n".join(map(canonical, altered)), stderr)
    reject("truncated binary", check_receipt, folder, material, rows, bundle, binary[:-1], packet, stdout, stderr)

    # Preserve every endpoint, unit and byte count. Change all uses of a
    # literal together so that comparing only lower and upper IDs would pass.
    literals = {}
    check_receipt(*args, packet, stdout, stderr, literals=literals)
    if derive is not None:
        challenge_ids(derive, binary, json.loads(packet, object_pairs_hook=distinct), decisions,
                      identities[material], literals, reject)
    temperature = literals["273.15", "K"]
    basis = literals["1", "1"]
    year = literals["2018", "1"]
    for before, after, reason in [
        (temperature, literals["101325", "Pa"], "distinct source literals"),
        (year, basis, "distinct source literals"),
        (basis, bytes(32), "missing or inconsistent"),
    ]:
        require(binary.count(before) > 1 and before != after, "ineffective literal change")
        reject("crossed validity sources", check_receipt, folder, material, rows, bundle,
               binary.replace(before, after), packet, stdout, stderr, reason=reason)
    # Even the scalar decision and its receipt can agree on the wrong source.
    low, point = literals["130.0", "L/kg"], literals["180.0", "L/kg"]
    altered = replace(stdout, low.hex().encode(), point.hex().encode())
    reject("reused scalar source", check_receipt, folder, material, rows, bundle,
           replace(binary, low, point), packet, altered, stderr, reason="distinct source literals")

    earlier = {}
    other, data, source, out, err = outputs(root, "first", "msw_food")
    check_receipt(other, "msw_food", groups["msw_food"], bundle, data, source, out, err, literals=earlier)
    require(earlier["273.15", "K"] == temperature, "inconsistent STP across original packs")
    changed = bytes(b ^ 255 for b in temperature)
    require(changed not in literals.values() and changed != bytes(32), "expected a new reference")
    reject("different STP reference across packs", check_receipt, folder, material, rows, bundle,
           binary.replace(temperature, changed), packet, stdout, stderr, literals=earlier,
           reason="missing or inconsistent")

    # Hold the size, source packet, compiler output and check count fixed. A comparison
    # between two copies of the same altered pack would miss these substitutions.
    def number(value):
        return struct.pack("<d", value)

    claims, observations = identities[material]
    first, second, *_ = map(bytes.fromhex, observations.values())
    reference = b"\x00\x02" + struct.pack("<I", 1)
    for before, after in [
        (b"FSMATPK\0\x03", b"FSMATPK\0\x04"), (b"waste-v1.msw_paper", b"waste-v1.msw_glass"),
        (b"Retain", b"Remove"), (b"T-OPEN", b"T-SPEC"), (b"prior", b"trial"),
        (b"bmp-per-dry-mass", b"bmp-per-wet-mass"), (number(0.18), number(0.181)),
        (number(0.13), number(0.14)), (number(0.23), number(0.24)),
        (number(273.15), number(298.15)), (number(101325), number(101324)),
        (b"basis-dry-mass", b"basis-wet-mass"),
        (reference + first, reference + second),
        (reference + first, b"\x00\x01" + reference[2:] + first),
        (number(0.001), number(1.0)), (b"L/kg", b"L/mg"), (b"SI-six-base", b"US-six-base"),
    ]:
        require(len(before) == len(after), "binary challenge must preserve byte count")
        altered = replace(binary, before, after)
        reject("changed binary", check_receipt, folder, material, rows, bundle, altered, packet, stdout, stderr)
    for altered in (binary[:-1], binary + b"\0"):
        size = replace(stderr, f"{len(binary)} bytes".encode(), f"{len(altered)} bytes".encode())
        reject("changed pack length", check_receipt, folder, material, rows, bundle, altered, packet, stdout, size)
    if (root / "catalog").exists():
        key = "msw2018.paper.bmp"
        scalars, conditions = quantities(rows)
        pack = decisions[0]["pack_hash"]
        card = (material, rows, scalars, catalog.coordinates(conditions), key, bundle, pack, identities[material])
        raw, err = recorded(root, "catalog-" + key)
        # Rename an ID consistently everywhere in the response, preserving its internal links.
        for identifier in (claims["bmp-per-dry-mass"], first.hex()):
            altered = raw.replace(identifier.encode(), b"0" * 64)
            require(altered != raw, "missing catalog identity")
            reject("renamed catalog ID", catalog.card, *card, altered, err)
        for before, after in [
            (b"bmp-per-dry-mass=0.18 ", b"bmp-per-dry-mass=180 "),
            (b"-lower=0.13 ", b"-lower=0.12 "), (b"-upper=0.23 ", b"-upper=0.24 "),
            (b"; Estimate; claim=", b"; Measured; claim="), (b"uncertainty=Unstated", b"uncertainty=Known"),
            (b"kg^-1", b"kg^1"), (b"AbsoluteTemperature", b"TemperatureDifference"),
            (b"101325.0", b"101324.0"), (pack.encode(), b"0" * 64),
            (b"reuse-basis\tnot-listed", b"reuse-basis\topen"), (b"claim-observation", b"missing-link"),
        ]:
            reject(before, catalog.card, *card, replace(raw, before, after), err)
        reject("substituted catalog material", catalog.card, *card, *recorded(root, "catalog-bd.food.loose"))
        # Try real outputs from the wrong request as well as a missing next action.
        name = "catalog-bd.food.loose-missing-basis-as-received-wet"
        empty, refusal = recorded(root, name)
        packs = json.loads(regular(root / "summary.json"), object_pairs_hook=distinct)["packs"]
        for changed in [(raw, refusal), (empty, refusal.split(b"; inspect")[0]),
                        recorded(root, "catalog-bd.food.loose-outside-basis-as-received-wet")]:
            def alter(step, args, status):
                return changed if step == name else recorded(root, step)

            reject("altered catalog refusal", catalog.exercise, groups, quantities, bundle, packs, identities, alter)
    if steps is not None:
        def change(name, field, value):
            row, = [s for s in steps if s["step"] == name]
            require(row[field] != value, f"ineffective {field} challenge")
            return [dict(s, **{field: value}) if s is row else s for s in steps]

        def read(changed):
            match_steps(changed, steps)

        reject("missing step", read, steps[:-1])
        reject("extra step", read, [*steps, steps[-1]])
        reject("crossed commands", read, [steps[1], steps[0], *steps[2:]])
        reject("stale digest", read, change("first-preview", "envelope_digest", "sha256:" + "0" * 64))
        reject("success on crossed input", read, change("crossed-material", "exit_code", 0))
        reject("lost remedy", read, change("crossed-material", "next_actions", []))
        if reviewed is not None:
            summary = json.loads(regular(root / "summary.json"), object_pairs_hook=distinct)
            for tool, (path, pin) in reviewed.items():
                # Every invocation still agrees with the others, but the reviewer chose a different path.
                other = {**reviewed, tool: (path + ".other", pin)}
                reject(tool, program_paths, steps, summary, other, reason=f"wrong {tool} path")
                changed = {**summary, f"{tool}_sha256": ("1" if pin[0] == "0" else "0") + pin[1:]}
                reject(tool, program_paths, steps, changed, reviewed, reason=f"wrong {tool} SHA-256")
        if (root / "catalog").exists():
            reject("wrong catalog invocation", read, change("catalog-msw2018.paper.bmp", "command", "matdb-catalog"))
            reject("wrong external exit", read, change("catalog-msw2018.paper.bmp-extra", "exit_code", 0))
    return rejected


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="output directory of a successful matdb.py run")
    parser.add_argument("--catalog", action="store_true", help="require all catalog queries and refusal checks")
    parser.add_argument("--steps", type=Path, help="also check command order, status, outputs and refusal actions")
    parser.add_argument("--binary", type=Path, help="reviewed fwaste file to hash without running it")
    parser.add_argument("--compiler", type=Path, help="reviewed xtask file to hash without running it")
    parser.add_argument("--compiler-sha256", help="expected lowercase SHA-256 of the reviewed compiler")
    parser.add_argument("--b3sum", type=Path, help="absolute path of the trusted b3sum to run for v3 content IDs")
    args = parser.parse_args()
    directory = args.directory
    tools = (args.binary, args.compiler, args.compiler_sha256)
    if any(item is not None for item in tools) and (args.steps is None or not all(tools)):
        parser.error("supply --binary, --compiler and --compiler-sha256 together with --steps")
    try:
        review = reviewed_programs(*tools) if args.binary is not None else None
        derive = content_ids.hasher(args.b3sum) if args.b3sum is not None else None
        log = None
        if args.steps is not None:
            log = [parse_step(line.decode(), "compiler") for line in regular(args.steps).splitlines()]
        identity, materials, identities, total = replay(directory, require_catalog=args.catalog, steps=log,
                                                        reviewed=review, derive=derive)
        count = challenge(directory, identity, materials, identities, log, review, derive)
        message = " Checked the material catalog." if (directory / "catalog").exists() else ""
        if log is not None:
            message += f" Checked {len(log)} steps."
        message += " Matched both program paths and SHA-256 digests." if review else " Program identities unchecked."
        message += " Recomputed v3 content IDs." if derive else " Content IDs not recomputed."
        print(f"Both runs matched {len(materials)} materials and {total} decisions each.{message} Rejected {count} changes.")
    except (ValueError, KeyError, TypeError, OSError, ArithmeticError, AttributeError, RecursionError) as error:
        sys.exit(f"W0 compiler output check failed. {error}")
