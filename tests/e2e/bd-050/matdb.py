"""Exercise the W0 source export twice with a caller-selected matdb-pack executable.

Local development evidence only. The executable digest identifies bytes, not the upstream
revision, its construction or an approved runner. No upstream service is contacted.
"""
import argparse
import csv
import hashlib
import json
import os
import re
import shlex
import sys
import time
import uuid
from collections import Counter, defaultdict
from hmac import compare_digest
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent)]
from check import BUILD, ROOT, canonical, digest, distinct, expected, framed, require
from catalog import exercise as exercise_catalog
from installed import CONTEXT, CUT, command, response
from step_log import capture_steps
import compiled
import content_ids
import harness


def sha(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def write(path, data):
    with path.open("xb") as f:
        f.write(data)


def regular(path):
    require(path.is_file() and not path.is_symlink(), f"missing or substituted {path.name}")
    return path.read_bytes()


def checked_tree(root, names):
    require(root.is_dir() and not root.is_symlink() and {p.name for p in root.iterdir()} == set(names),
            f"incomplete or unexpected contents of {root.name}")


def release():
    """Derive the eligible rows and attachments independently of the exporting binary."""
    binding = expected()[BUILD]
    side = json.loads((ROOT / "wastedb/sidecar/wastedb-ext.json").read_bytes(), object_pairs_hook=distinct)
    groups = defaultdict(dict)
    claims, links, held = {}, {}, {}
    for name in binding["pack_files"]:
        with (ROOT / "wastedb/packs/waste-v1" / name).open(encoding="utf-8", newline="") as f:
            for row in csv.DictReader(f, delimiter="\t"):
                key, material, ref = (row[k] for k in ("claim_id", "material_id", "source_ref"))
                ident = framed(s.strip().encode() for s in row.values())
                entries = [e for e in side["entries"] if e["claim_id"] == key]
                if row["licence_tier"] == "T-SPEC":
                    held[key] = "specification"
                elif ref.startswith("EPA-"):
                    require(row["licence_tier"] == "T-OPEN" and re.fullmatch("[a-z0-9_]+", material), key)
                    groups[material][key] = row
                    claims[ident] = dict(claim=dict(row, pack_file=name, claim_digest=ident), entries=entries)
                elif ref.startswith("BLS-PPI-"):
                    entry, = entries
                    require(row["property"] == entry["kind"] == "market_index_link", key)
                    links[ident] = dict(claim_id=key, material_id=material, source_ref=ref, link=entry["payload"])
                else:
                    held[key] = "source_review"
    require(len(groups) == 11 and len(claims) == 37 and len(links) == 7
            and Counter(held.values()) == {"specification": 34, "source_review": 19}, "unexpected W0 inventory")
    roots = {k: binding[k] for k in ("bundle_digest", "pack_root_digest", "sidecar_root_digest")}
    companion = dict(roots, format="fwaste-matdb-source-v1", schema_version=side["schema_version"],
                     evaluator_version=side["evaluator_version"], closure_groups=side["closure_groups"],
                     claims=claims, market_links=links)
    return companion, groups, held


def quantities(rows):
    """Check all point and endpoint strings, including support for the SI conversion."""
    estimates, conditions = {}, []
    for key, row in rows.items():
        unit = {"kg/kg": "kg/kg", "kg/m3": "kg/m3", "m3_CH4/Mg": "L/kg"}[row["unit"]]
        axes = {"basis_" + row["basis"]: ("1", "1")}
        for token in row["axis"].split(";"):
            if token == "year=2018":
                axes["year"] = ("2018", "1")
            elif token == "mass_basis_known=true":
                axes["mass_basis_known"] = ("1", "1")
            elif token == "stp=273.15K,101.325kPa":
                axes.update(stp_temperature=("273.15", "K"), stp_pressure=("101325", "Pa"))
            else:
                require(token in ("role=prior", "region=US") or token.startswith("volume_state="), token)
                axes[token.lower().replace("=", "_")] = ("1", "1")
        if unit == "L/kg":
            require("stp_pressure" in axes and row["basis"] == "dry_mass", key)
        for field, suffix in (("value", ""), ("uncertainty_low", "_lower"), ("uncertainty_high", "_upper")):
            point = key + suffix
            estimates[point] = (key, row["property"] + suffix, row[field], unit, "tabulated")
            conditions.extend((point, axis, v, v, u) for axis, (v, u) in axes.items())
    return estimates, conditions


def check_source(directory, material, rows, bundle):
    checked_tree(directory, ("manifest.tsv", "properties.tsv"))
    manifest, props = (regular(directory / f"{part}.tsv") for part in ("manifest", "properties"))
    return check_tables(manifest, props, material, rows, bundle)


def check_tables(manifest, props, material, rows, bundle):
    schema, *declarations = manifest.decode().splitlines()
    require(schema == "frankensim.matdb-manifest.v3", f"wrong manifest schema for {material}")
    fields = [tuple(line.split("\t")) for line in declarations]
    header, *records = props.decode().splitlines()
    require(header == "frankensim.matdb-source.v1", f"wrong source schema for {material}")
    parts = defaultdict(list)
    for line in records:
        tag, *values = line.split("\t")
        parts[tag].append(tuple(values))
    scalars, axes = quantities(rows)
    ids = {v[1] for v in scalars.values()}
    conditions = {a for _, a, *_ in axes}
    declarations = [("pack_id", "waste-v1." + material), ("license", "T-OPEN"),
                    ("source", material, "properties.tsv", "material-tsv-v1")]
    declarations.extend(("property", p, p.replace("_", "-"), "dimensional") for p in ids)
    declarations.extend(("axis", a, a.replace("_", "-"),
                         "absolute-temperature" if a == "stp_temperature" else "dimensional") for a in conditions)
    require(Counter(fields) == Counter([*declarations, ("citation", compiled.citation(rows, bundle)),
                                        ("redistribution", "permitted", compiled.TERMS)]),
            f"wrong property or axis mapping for {material}")
    require(set(parts) == {"observation", "scalar", "uncertainty", "validity"}
            and Counter(parts["scalar"]) == Counter((k, *v) for k, v in scalars.items())
            and Counter(parts["uncertainty"]) == Counter((k, "unstated", "-", "-", "-", "-") for k in scalars)
            and Counter(parts["validity"]) == Counter(axes)
            and Counter(r[0] for r in parts["observation"]) == Counter(rows.keys()),
            f"wrong values, intervals or conditions for {material}")
    for key, observed, cite, note in parts["observation"]:
        require(observed == material and cite == "Citation only. " + rows[key]["source_ref"]
                and note == compiled.note(rows[key]), key)
    return dict(manifest_digest=digest(manifest), properties_digest=digest(props), claim_ids=sorted(rows))


def check_compilation(directory, material, rows, bundle, binary, packet, stdout, stderr, *, literals):
    content = regular(binary)
    inputs = regular(packet)
    return check_receipt(directory, material, rows, bundle, content, inputs, stdout, stderr, literals=literals)


def check_receipt(directory, material, rows, bundle, content, inputs, stdout, stderr, *, literals=None, derive=None):
    packet = json.loads(inputs, object_pairs_hook=distinct)
    require(content and packet == {
        "format": "frankensim-material-source-inputs-v1",
        "manifest": regular(directory / "manifest.tsv").decode(),
        "sources": [{"path": "properties.tsv", "text": regular(directory / "properties.tsv").decode()}],
    }, f"compiler returned different sources for {material}")
    log = [json.loads(line, object_pairs_hook=distinct) for line in stdout.splitlines()]
    fields = {"check", "compiler", "case_id", "subject", "verdict", "reason_code", "source_hash", "pack_hash", "detail"}
    require(log and all(isinstance(d, dict) and d.keys() == fields and all(isinstance(v, str) for v in d.values())
                        and d["check"] == "matdb-pack" and d["verdict"] == "admit" and d["detail"].strip()
                        and d["compiler"] == compiled.COMPILER for d in log), f"invalid compiler decision for {material}")
    pack, = {d["pack_hash"] for d in log}
    hex_digest = re.compile("[a-f0-9]{64}")
    require(hex_digest.fullmatch(pack)
            and stderr.decode().strip() == f"matdb pack OK: {len(content)} bytes, hash {pack}, {len(log)} decisions",
            f"inconsistent compiler summary for {material}")
    require(len({d["case_id"] for d in log}) == len(log)
            and all(hex_digest.fullmatch(d["case_id"]) and
                    (d["source_hash"] == "" if d["subject"] == "output" else hex_digest.fullmatch(d["source_hash"]))
                    for d in log), f"missing or repeated decision identity for {material}")
    scalars, axes = quantities(rows)
    decisions = {
        "licensed_citation_admitted": ["manifest:provenance"],
        "redistribution_permitted": ["manifest:redistribution"],
        "source_schema_admitted": [f"source:{material}"],
        "axis_name_normalized": {f"mapping:axis:{axis}" for _, axis, *_ in axes},
        "property_schema_normalized": {f"mapping:property:{s[1]}" for s in scalars.values()},
        "observation_normalized": [f"observation:{k}" for k in rows],
        "claim_normalized": [f"claim:{k}" for k in scalars],
        "uncertainty_policy_admitted": [f"claim:{k}:uncertainty" for k in scalars],
        "quantity_normalized": [f"normalization:{k}:scalar" for k in scalars],
        "validity_normalized": [f"normalization:{k}:validity:{axis.replace('_', '-')}" for k, axis, *_ in axes],
        "runtime_pack_self_verified": ["pack"],
        "published_new_verified_artifact": ["output"],
    }
    wanted = Counter((code, item) for code, items in decisions.items() for item in items)
    require(Counter((d["reason_code"], d["subject"]) for d in log) == wanted,
            f"compiler did not confirm the complete material {material}")
    identities = compiled.check(content, material, rows, scalars, axes, bundle, log, literals=literals)
    if derive is not None:
        content_ids.check(derive, packet, content, log, identities)
    summary = dict(bytes=len(content), binary_digest=digest(content), pack_hash=pack, inputs_digest=digest(inputs),
                   decision_count=len(log), decisions_digest=digest(stdout))
    return summary, identities


def check_packs(packs, built):
    # The compiler can retain its private publishing link. It must be the
    # same inode as the named pack, not another file with a similar name.
    names = {f"{m}.matdb" for m in built}
    hashes = {info["pack_hash"]: packs / f"{m}.matdb" for m, info in built.items()}
    seen = set()
    for path in packs.iterdir():
        link = re.fullmatch(r"\.frankensim-matdb-([0-9a-f]{64})-[0-9]+-[0-9]+\.verified", path.name)
        if link:
            key = link.group(1)
            require(key in hashes and key not in seen and not path.is_symlink() and path.samefile(hashes[key]),
                    "unexpected compiler publishing link")
            seen.add(key)
            names.add(path.name)
    checked_tree(packs, names)


def source_report(src, companion, groups, held):
    checked_tree(src, [*groups, "wastedb-ext.json"])
    files = {m: check_source(src / m, m, rows, companion["bundle_digest"]) for m, rows in groups.items()}
    bound = canonical(dict(companion, materials=files))
    require(regular(src / "wastedb-ext.json") == bound, "changed companion or unbound inputs")
    return dict(kind="report", scope="local_matdb_sources", upstream_compared=False,
                bundle_digest=companion["bundle_digest"], extension_digest=digest(bound), materials=files,
                numeric_claims=37, market_links=7, total_claims=97, withheld=held, evidence_ceiling="Estimated")


def comparison(common, source):
    return dict(common, checked_root=str(source), matched_source_inputs=len(common["materials"]),
                compiler_execution_verified=False, clean=True)


def crossed_refusal(env, directory):
    """A crossed packet calls for checking the active export. The release pins still match."""
    action = dict(kind="cmd", argv=["fwaste", "--world", "sim", "wastedb", "bundle", "check", "--as-of", CUT],
                  why="Check the active bundle digest against the export. Supply the complete --against directory "
                      "and any --source-inputs packets from that same export.")
    code = "FWASTE-REF-205"
    refusal, = env["refusals"]
    expected = dict(code=code, exit=8, next=action, evidence=[], retry="after_input_change", cause=refusal["cause"])
    require(env["result"] is None and env["next_actions"] == [action] and canonical(refusal) == canonical(expected),
            "wrong crossed-material refusal. Check the active bundle at the original observation time")

    # Rust prints the directory with Debug escapes. Keep literal backslashes
    # paired while translating escaped Unicode scalars in the quoted path.
    def scalar(match):
        return match[0] if match[1] is None else json.dumps(chr(int(match[1], 16)))[1:-1]

    cause = re.fullmatch(r'cannot match source inputs at (".*"): source inputs differ for msw_paper\. '
                         r'Supply the complete set from the same W0 export', refusal["cause"])
    require(cause and json.loads(re.sub(r'\\\\|\\u\{([0-9a-f]{1,6})\}', scalar, cause[1])) == str(directory),
            "wrong crossed-material source directory or claim")
    return [code], [action]


def catalog_seed(workspace):
    checked_tree(workspace, ("data",))
    checked_tree(workspace / "data", ("matdb",))
    checked_tree(workspace / "data/matdb", ("seed-v1",))
    return workspace / "data/matdb/seed-v1"


def main(binary, compiler, compiler_sha256, out, *, catalog=False):
    run = os.environ.get("FWASTE_E2E_RUN_ID", "w0-matdb-" + uuid.uuid4().hex)
    capture = os.environ.get("FWASTE_E2E_CAPTURE")
    for name in list(os.environ):
        if name.startswith("FWASTE_"):
            del os.environ[name]
    os.chdir(ROOT)
    os.umask(0o077)
    require(run.strip() and compare_digest(sha(compiler), compiler_sha256),
            "check the run ID and expected executable digest")
    cli = sha(binary)
    companion, groups, held = release()
    pins = {"FWASTE_WASTEDB_EXPECTED_BUNDLE": companion["bundle_digest"],
            "FWASTE_WASTEDB_EXPECTED_SIDECAR": companion["sidecar_root_digest"]}
    out.mkdir()
    logs = out / "logs"
    logs.mkdir()
    lines, outputs = [], {}

    def step(name, argv, *, verb=None, status=0):
        start = time.monotonic_ns()
        rc, stdout, stderr, late = harness.run(argv, 90, input_bytes=b"")
        ms = (time.monotonic_ns() - start) // 1_000_000
        write(logs / (name + ".stdout"), stdout)
        write(logs / (name + ".stderr"), stderr)
        codes, actions = [], []
        try:
            require(not late and rc == status, f"{name} exit {rc}. Inspect the last output in {logs}.")
            if verb:
                require(not stderr, f"unexpected stderr from {name}")
                env, codes, actions = response(name, [*CONTEXT, "wastedb", verb], status, rc, stdout)
                if status:
                    crossed_refusal(env, out / "crossed")
        except (ValueError, KeyError, TypeError, AttributeError):
            print((stdout if verb else stderr).decode(errors="replace"), file=sys.stderr)
            raise
        outputs[name] = stdout
        lines.append(canonical(dict(log="ADR-VER-04", gate="GATE-MAT-01", bead="BD-050", run_id=run,
                                    step=name, command=shlex.join(argv), exit_code=rc, duration_ms=ms,
                                    envelope_digest=digest(stdout), refusal_codes=codes, next_actions=actions)).decode())
        return env["result"] if verb else (stdout, stderr)

    def fw(name, verb, *args, status=0):
        return step(name, command(binary, [*CONTEXT, "wastedb", verb, *map(str, args)], pins),
                    verb=verb, status=status)

    passes = []
    for label in ("first", "second"):
        base = out / label
        base.mkdir()
        src, packs, returned = (base / p for p in ("source", "packs", "returned"))
        packs.mkdir()
        returned.mkdir()
        preview = fw(label + "-preview", "pack", "--out", src, "--plan")
        require(not src.exists() and preview["written_root"] is None and preview["plan"]["effects"] == [],
                "preview wrote files or announced an effect")
        report = fw(label + "-export", "pack", "--out", src)
        common = source_report(src, companion, groups, held)
        require(canonical(report) == canonical(dict(common, written_root=str(src)))
                and all(canonical(preview[k]) == canonical(v) for k, v in common.items()), "wrong export report")
        built, identities, literals = {}, {}, {}
        for m, rows in sorted(groups.items()):
            pack, packet = packs / f"{m}.matdb", returned / f"{m}.json"
            require(compare_digest(sha(compiler), compiler_sha256), "compiler changed before invocation")
            args = [str(compiler), "matdb-pack", "--manifest", str(src / m / "manifest.tsv"),
                    "--out", str(pack), "--source-inputs", str(packet)]
            stdout, stderr = step(f"{label}-compile-{m}", args)
            built[m], identities[m] = check_compilation(src / m, m, rows, companion["bundle_digest"],
                                                        pack, packet, stdout, stderr, literals=literals)
        check_packs(packs, built)
        checked_tree(returned, (f"{m}.json" for m in groups))
        result = fw(label + "-compare", "upstream-diff", "--against", src, "--source-inputs", returned)
        require(canonical(result) == canonical(comparison(common, src)), "wrong comparison")
        passes.append(dict(extension_digest=common["extension_digest"], packs=built))

    require(passes[0] == passes[1], "changed inputs or binary packs between builds")
    for m in groups:
        a, b = (regular(out / label / "packs" / f"{m}.matdb") for label in ("first", "second"))
        require(a == b and compare_digest(digest(a), passes[0]["packs"][m]["binary_digest"]),
                f"different binary packs for {m}")
    crossed = out / "crossed"
    crossed.mkdir()
    for packet in returned.iterdir():
        actual = returned / "msw_food.json" if packet.name == "msw_paper.json" else packet
        write(crossed / packet.name, regular(actual))
    fw("crossed-material", "upstream-diff", "--against", src, "--source-inputs", crossed, status=8)
    optional = {}
    if catalog:
        # Give matdb-catalog its own seed tree. It must see only our export.
        workspace = out / "catalog"
        seed = workspace / "data/matdb/seed-v1"
        seed.parent.mkdir(parents=True)
        report = fw("catalog-export", "pack", "--out", seed)
        require(canonical(report) == canonical(dict(common, written_root=str(seed))), "wrong catalog export")

        def invoke(name, args, status):
            require(compare_digest(sha(compiler), compiler_sha256), "catalog executable changed before invocation")
            argv = ["env", f"CARGO_WORKSPACE_DIR={workspace}", str(compiler), "matdb-catalog", *args]
            return step(name, argv, status=status)

        optional["catalog"] = exercise_catalog(groups, quantities, companion["bundle_digest"], built,
                                               identities, invoke)
        actual = source_report(catalog_seed(workspace), companion, groups, held)
        require(canonical(actual) == canonical(common), "catalog changed its source tree")
        result = fw("catalog-compare", "upstream-diff", "--against", seed, "--source-inputs", returned)
        require(canonical(result) == canonical(comparison(common, seed)), "wrong catalog comparison")
    require(compare_digest(sha(compiler), compiler_sha256) and compare_digest(sha(binary), cli),
            "changed executable during the check")
    if capture is not None:
        os.environ["FWASTE_E2E_CAPTURE"] = capture
    capture_steps(lines, outputs)
    write(out / "summary.json", canonical(dict(passes[0], run_id=run, bundle_digest=companion["bundle_digest"],
          fwaste_sha256=cli, compiler_sha256=compiler_sha256, scope="local_development_only", **optional)) + b"\n")
    print(*lines, sep="\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path, help="installed fwaste executable")
    parser.add_argument("--compiler", required=True, type=Path, help="trusted external xtask executable")
    parser.add_argument("--compiler-sha256", required=True, help="expected lowercase SHA-256 of the executable")
    parser.add_argument("--out", required=True, type=Path, help="new private directory for both runs")
    parser.add_argument("--catalog", action="store_true", help="also evaluate W0 support with matdb-catalog")
    args = parser.parse_args()
    try:
        main(args.binary.resolve(), args.compiler.resolve(), args.compiler_sha256, args.out.absolute(),
             catalog=args.catalog)
    except (ValueError, KeyError, TypeError, OSError, ArithmeticError, AttributeError, RecursionError) as exc:
        print(f"W0 compiler check failed. {exc}. Review the inputs and logs. Retry in a new directory.", file=sys.stderr)
        sys.exit(8)
