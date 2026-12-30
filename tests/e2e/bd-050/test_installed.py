"""Check an installed.py capture against its transcript, then challenge the accepted responses."""
import argparse
import json
import shlex
import sys
from copy import deepcopy
from hashlib import sha256
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from installed import binary_digest, canonical, command, digest, distinct, exercise, registration, require, response
from step_log import parse_step


def approved_binary(proposal, binary):
    """Only read the executable supplied by the reviewer. The plan can name a different host path."""
    plan = json.loads(proposal.read_bytes(), object_pairs_hook=distinct)
    argv = plan["argv"]
    require(isinstance(argv, list) and len(argv) == 8 and argv[-4] == "--binary", "missing binary in proposal")
    path = Path(argv[-3])
    require(canonical(plan) == canonical(registration(path, binary_digest(binary))),
            "registration differs from the supplied executable, release or expected steps")
    return str(path)


def readback(directory, run_id, lines, binary=None):
    require(run_id.strip() and directory.is_dir() and not directory.is_symlink(), "invalid run id or capture folder")
    original = {}

    def read(name, args, pins, status):
        nonlocal binary
        require(len(original) < len(lines), f"missing {name}")
        line = lines[len(original)]
        row = parse_step(line, name)
        file = directory / sha256(name.encode()).hexdigest()
        require(file.is_file() and not file.is_symlink(), f"missing capture for {name}")
        header, separator, raw = file.read_bytes().partition(b"\n")
        require(separator and header == line.encode(), f"crossed trace at {name}")
        if binary is None:
            # Read the spelling from the first invocation. Never execute a captured command.
            binary = shlex.split(row["command"])[4]
            require(Path(binary).is_absolute(), "expected the absolute installed binary path")
        env, codes, actions = response(name, args, status, row["exit_code"], raw)
        expected = dict(log="ADR-VER-04", gate="GATE-MAT-01", bead="BD-050", run_id=run_id,
                        step=name, command=shlex.join(command(binary, args, pins)), exit_code=status,
                        envelope_digest=digest(raw), refusal_codes=codes, next_actions=actions)
        require(canonical(row) == canonical(expected), f"incorrect command, response digest or remedy at {name}")
        original[name] = env
        return env

    exercise(read)
    require(len(original) == len(lines), "extra step in W0 transcript")
    require({p.name for p in directory.iterdir()} == {sha256(k.encode()).hexdigest() for k in original},
            "unexpected W0 capture files")
    return original


def challenge(original):
    # Check the actual result contract independently of damage to the outer log or its digest.
    flags = original["pack"]["no_claim"].copy()
    flags["unrelated"] = flags.pop("execution_authorized")
    bundle = original["wrong-bundle"]["refusals"][0]
    sidecar = original["wrong-sidecar"]["refusals"][0]
    grade = original["read-paper.occ11.bale_density"]["result"]
    prior = original["read-bd.occ.baled"]["result"]
    require(grade["representation"] == prior["representation"] and grade["evidence"] != prior["evidence"],
            "the two OCC-11 estimates must exercise equal points with different provenance")
    loose = "read-bd.msw.loose"
    validity = original["ambiguous-bale-recovery"]["result"]["claims"]
    solid, = (item for item in validity if item["property"] == "solid_density_intrinsic")
    for name, path, replacement in [
        ("pack", ["result", "total_claims"], 0),
        ("parity", ["result", "deterministic"], 1),
        ("bundle-check", ["result", "binding_verified"], False),
        ("sidecar-share", ["result", "sidecar_share_bps"], 0),
        ("links", ["result", "links", 0, "payload", "opaque_id"], "other:series"),
        ("query", ["result", "claims", 0, "basis"], "wet_mass"),
        ("query-closure", ["result", "mrf_paper_removal_oracle", "residual_dry_bmp_m3_per_mg"], "105.2305"),
        ("query-closure", ["result", "mrf_paper_removal_oracle", "upstream_dry_balance", "dry_mass_kg", "num"], "75020"),
        ("query-closure", ["result", "mrf_paper_removal_oracle", "residual_dry_balance", "methane_potential_l", "num"], "564919"),
        ("query-closure", ["result", "mrf_paper_removal_oracle", "residual_dry_balance", "bmp_m3_per_mg", "den"], "20850"),
        ("query-closure", ["result", "mrf_paper_removal_oracle", "bmp_rounding"], "floor"),
        ("upstream-diff", ["result", "upstream_compared"], True),
        ("upstream-diff", ["result", "schema_conformance"], "matdb-tsv-13col-si-only"),
        ("wrong-bundle", ["result"], original["links"]["result"]),
        ("wrong-sidecar", ["next_actions", 0, "argv"], ["fwaste", "wastedb", "query"]),
        ("wrong-bundle-reference", ["result", "matches_configured_pins"], True),
        ("wrong-sidecar-reference", ["result", "active_root_checked"], True),
        ("wrong-bundle", ["refusals", 0, "cause"], sidecar["cause"]),
        ("wrong-sidecar", ["refusals", 0, "cause"], bundle["cause"]),
        ("wrong-bundle", ["refusals", 0, "evidence"], ["unrelated"]),
        ("wrong-sidecar", ["refusals", 0, "exit"], 8.0),
        ("wrong-sidecar", ["refusals", 0, "retry"], "immediately"),
        ("wrong-bundle-reference", ["result", "root_variable"], "OTHER_ROOT"),
        ("wrong-sidecar-reference", ["result", "sidecar_file"], "other.json"),
        ("wrong-sidecar-reference", ["result", "recovery"], "Use the new pins."),
        ("pack", ["determinism"], "any"),
        ("parity", ["plan_digest"], "sha256:" + "1" * 64),
        ("query", ["no_claim"], flags),
        ("links", ["next_actions"], [bundle["next"]]),
        ("bundle-check", ["unexpected"], True),
        ("read-bd.occ.baled", ["result", "claim"], grade["claim"]),
        ("read-paper.occ11.bale_density", ["result", "evidence"], prior["evidence"]),
        ("read-paper.srpn56.prohibitives", ["result", "claim", "material_id"], "srpn56"),
        (loose, ["result", "representation", "value", "amount"], 133.5),
        (loose, ["result", "representation", "value", "quantum"], "0.01"),
        (loose, ["result", "uncertainty", "lo", "amount"], "89"),
        (loose, ["result", "uncertainty", "hi", "unit"], "lb/cy"),
        (loose, ["result", "uncertainty", "interval"], grade["uncertainty"]["interval"]),
        (loose, ["result", "basis", "property_basis"], "dry_mass"),
        (loose, ["result", "sidecar_entries", 0, "payload", "literal"], "600 lb/cy"),
        (loose, ["result", "knowledge", "estimation"], "validated"),
        (loose, ["result", "bundle_digest"], prior["claim"]["claim_digest"]),
        ("read-mkt.al.ppi", ["result", "representation"], grade["representation"]),
        ("ambiguous-bale", ["result"], prior),
        ("ambiguous-bale", ["refusals", 0, "next", "argv"], ["fwaste", "wastedb", "query"]),
        ("ambiguous-bale-recovery", ["result", "claims", 0, "claim_digest"], "sha256:" + "0" * 64),
        ("ambiguous-bale-recovery", ["next_actions", 0, "argv", 6], "sha256:" + "0" * 64),
        ("ambiguous-bale-recovery", ["next_actions"], original["ambiguous-bale-recovery"]["next_actions"][1:]),
        ("solid-as-bulk", ["next_actions"], original["ambiguous-bale"]["next_actions"]),
        ("solid-as-bulk-recovery", ["result", "claims", 0], solid),
        ("solid-as-bulk-recovery", ["next_actions", 0, "argv", 5], "--validity"),
        ("estimated-only", ["refusals", 0, "cause"], "The release is missing."),
        ("estimated-only", ["next_actions"], original["solid-as-bulk"]["next_actions"]),
    ]:
        changed = deepcopy(original[name])
        node = changed
        for key in path[:-1]:
            node = node[key]
        node[path[-1]] = replacement
        label = ".".join(map(str, [name, *path]))
        require(canonical(changed) != canonical(original[name]), f"ineffective change at {label}")

        def reread(step, args, _pins, status):
            record = changed if step == name else original[step]
            return response(step, args, status, status, canonical(record) + b"\n")[0]

        try:
            exercise(reread)
        except ValueError:
            print(f"rejected altered {label}")
        else:
            raise ValueError(f"accepted altered {label}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("capture", type=Path)
    parser.add_argument("run_id")
    parser.add_argument("--registration", type=Path, help="compare with the command proposed before the run")
    parser.add_argument("--binary", type=Path, help="reviewed copy of fwaste to hash locally, never executed")
    opts = parser.parse_args()
    if bool(opts.registration) != bool(opts.binary):
        parser.error("supply --registration and --binary together")
    try:
        binary = approved_binary(opts.registration, opts.binary) if opts.registration else None
        records = readback(opts.capture, opts.run_id, sys.stdin.read().splitlines(), binary)
        print(f"accepted {len(records)} original W0 responses")
        if binary:
            print("matched the proposed commands and reviewed executable digest")
        else:
            print("no registration supplied, executable identity unchecked")
        challenge(records)
    except (ValueError, KeyError, IndexError, TypeError, OSError, ArithmeticError, AttributeError, RecursionError) as exc:
        print(f"W0 replay failed. {exc}. Check the run id and keep the original log and captures together.",
              file=sys.stderr)
        sys.exit(8)
