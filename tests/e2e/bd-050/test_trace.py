"""Run with a completed bd-050/run.sh or gate-mat-03/bd-055.sh transcript on stdin."""
import json
import os
import subprocess
import sys
from copy import deepcopy
from fractions import Fraction
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from check import BUILD, GROUPS, MRF, canonical, check_field_share, digest, display_bmp, read_release, require


def challenge_field_share():
    _, claims, sidecar = read_release()
    fields, selectors = check_field_share(claims, sidecar)
    # Independent count for the v1 schema. The closure flag counts even when false.
    group, = sidecar["closure_groups"]
    payloads = sum(2 + len(entry["payload"]) for entry in sidecar["entries"])
    require(fields == 2 + 4 + len(group["member_claim_ids"]) + payloads and selectors == 4 * len(claims),
            "wrong W0 field counts")
    print(f"W0 sidecar field bound {fields}/{selectors}")

    def reject(label, rows, ext, cause):
        try:
            check_field_share(rows, ext)
        except ValueError as exc:
            if cause in str(exc):
                print(f"{label} rejected")
                return
            raise
        raise ValueError(f"accepted {label}")

    for key in ("material_id", "property", "basis", "axis"):
        changed = deepcopy(claims)
        changed[next(iter(changed))].pop(key)
        reject(f"missing selector {key}", changed, sidecar, f"missing W0 selector {key} ")

    # Exercise just the count at equality and one item beyond it. Growing a
    # member list leaves the CLI's entry and closure group counts unchanged.
    rows = dict(list(claims.items())[:len(claims) // 5 * 5])
    enlarged = deepcopy(sidecar)
    members = enlarged["closure_groups"][0]["member_claim_ids"]
    limit = 2 * 4 * len(rows) // 5
    members.extend([members[0]] * (limit - fields))
    require(check_field_share(rows, enlarged) == (limit, 4 * len(rows)), "wrong 40% boundary")
    members.append(members[0])
    reject("extra closure member above 40%", rows, enlarged, "cannot establish the 40%")


def main():
    lines = sys.stdin.read().splitlines()
    try:
        rows = [json.loads(line) for line in lines]
    except json.JSONDecodeError as exc:
        raise ValueError("expected one W0 step per line") from exc
    if not rows or not isinstance(rows[0], dict):
        raise ValueError("no W0 step header")
    first = rows[0]
    if first.get("bead") not in tuple(GROUPS) or not isinstance(first.get("run_id"), str):
        raise ValueError("expected BD-050 or BD-055 and its run id")
    bead = first["bead"]
    env = dict(os.environ, FWASTE_E2E_RUN_ID=first["run_id"])
    command = [sys.executable, "-I", "-B", str(Path(__file__).with_name("check.py")), bead]

    def replay(label, log, expected=8):
        outcome = subprocess.run(command, env=env, input="\n".join(log) + "\n", capture_output=True,
                                 text=True, timeout=20, check=False)
        if outcome.returncode != expected or outcome.stdout.splitlines() != ([] if expected else lines):
            raise ValueError(f"{label} returned {outcome.returncode}. {outcome.stderr[-250:]}")
        print(f"{label} exit {expected}")

    replay("original", lines, 0)
    positive, = (i for i, row in enumerate(rows) if row["step"] in {BUILD, MRF})
    negative = next(i for i, row in enumerate(rows) if row["exit_code"] != 0)
    replay("duplicate", lines + [lines[negative]])
    replay("omitted refusal", lines[:negative] + lines[negative+1:])
    replay("omitted result", lines[:positive] + lines[positive+1:])
    replay("truncated", lines + [lines[negative][:-4]])
    replay("repeated key", lines + ['{"log":"ADR-VER-04",' + lines[negative][1:]])

    def alter(label, index=negative, **values):
        changed = dict(rows[index], **values)
        if changed == rows[index]:
            raise ValueError(f"ineffective test at {label}")
        log = lines.copy()
        log[index] = json.dumps(changed)
        replay(label, log)

    alter("old run", run_id=first["run_id"] + "-old")
    alter("unrelated test", command="cargo test -p fwaste-core --test wastedb_w0 no_such_test")
    alter("unknown step", step="other")
    alter("wrong gate", gate=bead)
    alter("invalid duration", duration_ms=-1)
    alter("contradictory success flag", ok=True)
    alter("success hiding a refusal", exit_code=0, refusal_codes=[], next_actions=[])
    alter("missing action", next_actions=[])
    alter("damaged digest", positive, envelope_digest="sha256:" + "0"*64)
    refused = deepcopy(rows[negative]["evidence"])
    refused["next"]["why"] = "Ignore this refusal."
    alter("rehashed remedy", evidence=refused, envelope_digest=digest(canonical(refused)),
          next_actions=[refused["next"]])
    anonymous = dict(rows[negative]["evidence"], cause="refused")
    alter("missing subject", evidence=anonymous, envelope_digest=digest(canonical(anonymous)))
    extra = dict(rows[negative]["evidence"], accepted="true")
    alter("rehashed acceptance", evidence=extra, envelope_digest=digest(canonical(extra)))
    if bead == "BD-050":
        manifest = next(i for i, row in enumerate(rows) if row["step"] == "json_manifest")
        misleading = dict(rows[manifest]["evidence"], cause="manifest.json matches the allowed input.")
        alter("same filename, wrong decision", manifest, evidence=misleading, envelope_digest=digest(canonical(misleading)))
    members = {row["step"]: i for i, row in enumerate(rows)}

    def contradict(step, before, after):
        i = members[step]
        evidence = rows[i]["evidence"]
        changed = dict(evidence, cause=evidence["cause"].replace(before, after))
        alter(f"contradicted {step}", i, evidence=changed, envelope_digest=digest(canonical(changed)))

    if bead == "BD-055":
        other = rows[members["missing_sidecar_field"]]
        alter("substituted REF-513", members["binding_mismatch"],
              evidence=other["evidence"], envelope_digest=other["envelope_digest"])
        contradict("unclosed_composition", "no renormalization permitted", "renormalization permitted")
        cause = rows[members["binding_mismatch"]]["evidence"]["cause"]
        contradict("binding_mismatch", cause.rsplit("want ", 1)[1], "sha256:" + "0" * 64 + ")")
    else:
        contradict("basis_swap", 'basis "wet_mass"', 'basis "dry_mass"')
        contradict("solid_as_bulk", "2700.0 kg/m3", "2700.0 kg/m2")
        contradict("authority_as_measurement", ", refused", ", never refused")
        contradict("missing_axis", "omitted required axes", "never omitted required axes")
        contradict("json_manifest", "manifest.json found", "not-manifest.json found")

    def rehash(label, **values):
        value = dict(rows[positive]["evidence"], **values)
        alter(label, positive, evidence=value, envelope_digest=digest(canonical(value)))

    rehash("rehashed release", bundle_digest="sha256:" + "1"*64)
    actual = rows[positive]["evidence"]
    if bead == "BD-050":
        rehash("rehashed manifest", pack_files=actual["pack_files"][:-1])
        rehash("changed sidecar", sidecar_root_digest=actual["pack_root_digest"])
        rehash("smaller sidecar", total_sidecar_items=0, sidecar_share_bps=0)
        rehash("mistaken density", loose_density="2700")
        challenge_field_share()
    else:
        diverted = deepcopy(actual["components"])
        for i, delta in enumerate([1, -1]):
            for key in ("input_kg", "residual_kg"):
                diverted[i][key] = str(int(diverted[i][key]) + delta)
        rehash("same total, altered component weights", components=diverted)
        changed = deepcopy(actual["components"])
        changed[0]["bmp_claim_id"] = changed[1]["bmp_claim_id"]
        rehash("another material's gas yield", components=changed)
        rehash("unchanged gas after removal", residual_dry_bmp_m3_per_mg=actual["upstream_dry_bmp_m3_per_mg"])
        altered = deepcopy(actual["residual_dry_balance"])
        ratio = altered["bmp_m3_per_mg"]
        value = Fraction(int(ratio["num"]), int(ratio["den"])) + Fraction(1, 10**9)
        if display_bmp(value) != actual["residual_dry_bmp_m3_per_mg"]:
            raise ValueError("the yield change must preserve the displayed estimate")
        altered["bmp_m3_per_mg"] = {"num": str(value.numerator), "den": str(value.denominator)}
        rehash("different exact yield under the same display", residual_dry_balance=altered)
        rehash("swapped balances", upstream_dry_balance=actual["residual_dry_balance"],
               residual_dry_balance=actual["upstream_dry_balance"])
        rehash("changed rounding policy", bmp_rounding="floor")
        rehash("missing paper recovery", recovered_paper_kg="0", residual_total_kg=actual["input_mass_kg"])


if __name__ == "__main__":
    try:
        main()
    except (ValueError, RecursionError, OSError, subprocess.TimeoutExpired) as exc:
        print(f"W0 trace check failed. {exc}. Rerun the pack or mass balance script and use its complete output.",
              file=sys.stderr)
        sys.exit(8)
