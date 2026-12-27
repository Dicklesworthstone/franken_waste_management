"""Validate the real W0 tests. A partial run or a result from another pack must not pass."""
import argparse
import json
import os
import re
import sys
import tomllib
from fractions import Fraction
from hashlib import sha256
from hmac import compare_digest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from step_log import distinct, parse_evidence_step, step_candidate

ROOT = Path(__file__).resolve().parents[3]
COMMAND = "cargo test -j 1 --locked -p fwaste-core --test wastedb_w0 -- --nocapture --test-threads 1"
BUILD = "compile_w0_twice_and_sidecar_share"
MRF = "gate_mat_03_closure_and_mrf_conservation"
PACKS = {BUILD: None, "basis_swap": 103, "authority_as_measurement": 200, "price_in_pack": 203,
         "missing_axis": 100, "json_manifest": 205, "solid_as_bulk": 212, "estimated_ceiling": 201}
CLOSURE = {MRF: None, "binding_mismatch": 513, "missing_sidecar_field": 513, "unclosed_composition": 105}
GROUPS = {"BD-050": ("GATE-MAT-01", PACKS), "BD-055": ("GATE-MAT-03", CLOSURE)}


def require(ok, why):
    if not ok:
        raise ValueError(why)


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False, allow_nan=False).encode()


def digest(data):
    return "sha256:" + sha256(data).hexdigest()


def framed(parts):
    """Length prefixes count UTF-8 bytes. Claim ids determine pack order."""
    return digest(b"".join(len(part).to_bytes(8, "big") + part for part in parts))


def check_field_share(claims, sidecar):
    """Prove the §47.7 bound per field occurrence, independently of the entry count."""
    # Count even repeated values, notes, versions and false flags against the sidecar.
    # Each selector is necessary for lookup. Leave all other pack fields out of the
    # denominator so a new metadata column cannot make the fraction look smaller.
    fields = 0
    pending = [sidecar]
    while pending:
        value = pending.pop()
        if isinstance(value, dict):
            pending.extend(value.values())
        elif isinstance(value, list):
            pending.extend(value)
        else:
            fields += 1

    selectors = ("material_id", "property", "basis", "axis")
    for claim_id, row in claims.items():
        for key in selectors:
            require(row.get(key, "").strip(), f"missing W0 selector {key} for {claim_id}")
    required = len(selectors) * len(claims)
    require(required and 5 * fields <= 2 * required,
            f"cannot establish the 40% sidecar field limit from {fields} values and {required} selectors")
    return fields, required


def read_release():
    """Read the actual W0 source rows before binding them to the trace."""
    files = sorted((ROOT / "wastedb/packs/waste-v1").glob("*.tsv"))
    claims = {}
    for path in files:
        header, *records = path.read_text(encoding="utf-8").splitlines()
        for line in records:
            if not line.strip():
                continue
            cells = [s.strip() for s in line.split("\t")]
            row = dict(zip(header.split("\t"), cells, strict=True))
            cid = row["claim_id"]
            require(cid not in claims, f"duplicate claim {cid}")
            claims[cid] = dict(row, pack_file=path.name, claim_digest=framed(s.encode() for s in cells))
    raw = (ROOT / "wastedb/sidecar/wastedb-ext.json").read_bytes()
    try:
        ext = json.loads(raw, object_pairs_hook=distinct)
    except (json.JSONDecodeError, UnicodeDecodeError) as exc:
        raise ValueError("invalid W0 sidecar JSON") from exc
    return files, claims, ext


def expected():
    """Rebuild the two roots and the release binding from the five TSVs and sidecar."""
    files, claims, ext = read_release()
    check_field_share(claims, ext)
    pack = framed(canonical(claims[key]) for key in sorted(claims))
    sidecar = digest(canonical(ext))
    binding = framed(s.encode() for s in ("fwaste-wastedb-bundle-v1", ext["schema_version"],
                                         ext["evaluator_version"], pack, sidecar))
    items = len(ext["entries"]) + len(ext["closure_groups"])
    require(len(files) == 5 and 5 * items <= 2 * len(claims), "wrong pack count or sidecar exceeds 40%")
    payloads = {(entry["claim_id"], entry["kind"]): entry["payload"] for entry in ext["entries"]}
    build = {
        "pack_files": [p.name for p in files], "pack_root_digest": pack, "sidecar_root_digest": sidecar,
        "bundle_digest": binding, "total_claims": len(claims), "total_sidecar_items": items,
        "sidecar_share_bps": 10_000 * items // len(claims), "loose_density": claims["bd.msw.loose"]["value"],
        "us_literal": payloads["bd.msw.loose", "us_source_literal"]["literal"],
        "market_link": payloads["mkt.al.ppi", "market_index_link"]["opaque_id"],
    }
    return {BUILD: build, MRF: removal(binding, claims, ext)}


def dry_balance(dry, gas):
    def ratio(value):
        return {"num": str(value.numerator), "den": str(value.denominator)}

    return {"dry_mass_kg": ratio(dry), "methane_potential_l": ratio(gas), "bmp_m3_per_mg": ratio(gas / dry)}


def display_bmp(value):
    """Fraction rounds ties to even without an intermediate float."""
    require(value >= 0, "negative methane potential")
    whole, fraction = divmod(round(value * 10_000), 10_000)
    return f"{whole}.{fraction:04d}"


def removal(binding, claims, ext):
    """Compute both yields from exact component weights and tabulated dry yields."""
    group, = (g for g in ext["closure_groups"] if g["group_id"] == "msw_composition_2018_as_generated")
    rows = []
    wet, dry, gas = [Fraction(0)] * 2, [Fraction(0)] * 2, [Fraction(0)] * 2
    for cid in group["member_claim_ids"]:
        claim = claims[cid]
        mat = claim["material_id"]
        water, = (r for r in claims.values() if r["material_id"] == mat
                  and r["property"] == "moisture_content_wet_basis" and r["basis"] == "wet_mass")
        bmp, = (r for r in claims.values() if r["material_id"] == mat
                and r["property"] == "bmp_per_dry_mass" and r["basis"] == "dry_mass")
        before = 10_000 * Fraction(claim["value"])
        after = before * Fraction(2, 5) if mat == "msw_paper" else before
        for i, mass in enumerate((before, after)):
            solids = mass * (1 - Fraction(water["value"]))
            wet[i] += mass
            dry[i] += solids
            gas[i] += solids * Fraction(bmp["value"])
        rows.append({
            "material_id": mat, "fraction_claim_id": cid, "moisture_claim_id": water["claim_id"],
            "bmp_claim_id": bmp["claim_id"], "input_kg": str(before), "residual_kg": str(after),
        })
    require(len({r["material_id"] for r in rows}) == len(rows) == 9 and wet == [10_000, 8614],
            "incomplete composition or incorrect mass balance")
    return {
        "bundle_digest": binding, "components": sorted(rows, key=lambda r: r["material_id"]),
        "input_mass_kg": str(wet[0]), "recovered_paper_kg": str(wet[0] - wet[1]), "residual_total_kg": str(wet[1]),
        "upstream_dry_balance": dry_balance(dry[0], gas[0]),
        "residual_dry_balance": dry_balance(dry[1], gas[1]),
        "bmp_rounding": "half_even",
        "upstream_dry_bmp_m3_per_mg": display_bmp(gas[0] / dry[0]),
        "residual_dry_bmp_m3_per_mg": display_bmp(gas[1] / dry[1]),
    }


def binding_mismatch(build, expected_bundle, expected_sidecar):
    return (f'WasteMaterialBundle binding mismatch: bundle={build["bundle_digest"]} (want {expected_bundle}), '
            f'sidecar={build["sidecar_root_digest"]} (want {expected_sidecar})')


def refusal_causes(build):
    """The negative controls fix both sides of each comparison, including the unaltered sidecar pin."""
    sidecar = build["sidecar_root_digest"]
    wrong = "sha256:" + "0" * 64
    return {
        "basis_swap": ('moisture/BMP basis swap: requested "moisture_content_dry_basis" on "msw_paper", '
                       'but pack holds "moisture_content_wet_basis" (basis "wet_mass"); convert explicitly (KA-WST-03)'),
        "authority_as_measurement": ('claim "auth.landgem.k" is an authority-parameter-set convention, '
                                     'refused as a physical measurement (ADR-MAT-07)'),
        "price_in_pack": ('claim "bad.price" in bad_price.tsv embeds a price (spot_price, unit "USD/Mg"); '
                          'use a market-index-link (INV-MAT-1)'),
        "missing_axis": "query for msw_mixed:bulk_density_loose omitted required axes (ADR-MAT-06)",
        "solid_as_bulk": ('false friend: material "aluminum_solid" carries solid intrinsic density (2700.0 kg/m3), '
                          'refused for bulk or in-place query (G-FALSE-FRIEND-W)'),
        "estimated_ceiling": ("query for msw_mixed:bulk_density_loose demanded Validated evidence; "
                              "wastedb is capped at Estimated (INV-MAT-2)"),
        "binding_mismatch": binding_mismatch(build, wrong, sidecar),
        "missing_sidecar_field": ('indispensable sidecar field "us_source_literal" missing for claim "bd.msw.cart"; '
                                  'never defaults (ADR-MAT-02)'),
        "unclosed_composition": ('closure group "bad_971" sums to 971/1000 instead of exact 1 '
                                 '(no renormalization permitted; P09)'),
    }


def correct_cause(step, cause, causes):
    if step != "json_manifest":
        return cause == causes[step]
    # Current readers emit the basename. Earlier runs included Cargo's
    # temporary path, process ID and counter. Both must name the same file.
    return re.fullmatch(
        r"JSON manifest (?:(?:.+[/\\])?fwaste-wastedb-neg-json-[0-9]+-[0-9]+[/\\]packs[/\\])?manifest\.json "
        r"found inside packs directory; wastedb packs must be genuine matdb TSV \(ADR-MAT-02\)", cause
    ) is not None


def check(lines, run_id, bead, *, cargo):
    require(run_id.strip(), "missing W0 run id")
    with (ROOT / "registries/refusals.toml").open("rb") as stream:
        registry = {r["code"]: r for r in tomllib.load(stream)["refusal"]}
    positive = expected()
    causes = refusal_causes(positive[BUILD])
    seen, selected = set(), []
    for line in lines:
        if cargo and not step_candidate(line):
            continue
        row = parse_evidence_step(line, "W0")
        step = row["step"]
        gate, steps = GROUPS[row["bead"]]
        require(step in steps and step not in seen, f"repeated or misplaced W0 step {step}")
        require(row["log"] == "ADR-VER-04" and row["gate"] == gate and row["run_id"] == run_id
                and row["command"] == COMMAND, f"wrong W0 run, command or gate at {step}")
        seen.add(step)
        value = row["evidence"]
        require(compare_digest(digest(canonical(value)), row["envelope_digest"]), f"damaged evidence at {step}")
        number = steps[step]
        if number is None:
            require(row["exit_code"] == 0 and row["refusal_codes"] == row["next_actions"] == []
                    and compare_digest(canonical(value), canonical(positive[step])), f"wrong W0 result at {step}")
        else:
            rule = registry[number]
            nxt = rule["next"]
            code = f"FWASTE-REF-{number:03d}"
            action = {"kind": nxt["kind"], "argv": nxt.get("argv", []), "why": nxt["text"]}
            require(row["exit_code"] == rule["exit"] and row["refusal_codes"] == [code]
                    and row["next_actions"] == [action] and isinstance(value["cause"], str)
                    and correct_cause(step, value["cause"], causes)
                    and type(value["exit"]) is int and value["exit"] == row["exit_code"]
                    and value["next"] == action and value["code"] == code
                    and value["evidence"] == [] and value["retry"] == "after_input_change",
                    f"incorrect refusal or remedy at {step}")
        if row["bead"] == bead:
            selected.append(line)
    wanted = set(PACKS) | set(CLOSURE) if cargo else set(GROUPS[bead][1])
    require(seen == wanted, f"missing or unexpected W0 steps {sorted(wanted ^ seen)}")
    return selected


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bead", choices=GROUPS)
    parser.add_argument("--cargo", action="store_true", help="require both sets of records from the test target")
    args = parser.parse_args()
    transcript = sys.stdin.read().splitlines()
    try:
        print(*check(transcript, os.environ["FWASTE_E2E_RUN_ID"], args.bead, cargo=args.cargo), sep="\n")
    except (ValueError, TypeError, KeyError, AttributeError, ArithmeticError, OSError, RecursionError) as exc:
        print(*transcript[-14:], sep="\n", file=sys.stderr)
        print(f"W0 check failed. {exc}. Inspect the last evidence and next action above.", file=sys.stderr)
        raise SystemExit(8)
