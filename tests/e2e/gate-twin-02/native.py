"""BD-040 source reproduction and planted controls. source.sh applies the strict target afterwards."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shlex
import sys
import time

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "tools/week1_capture"), str(ROOT / "tests/e2e")]
import admission
from admission import canonical, require
import harness
from step_log import distinct


CUT = "2026-12-01T05:46:24Z"


def step(name, args, expected=0, **details):
    argv = list(map(str, args))
    run = os.environ["FWASTE_E2E_RUN_ID"]
    require(run.strip(), "empty run id")
    start = time.monotonic()
    code, out, _, expired = harness.run(argv, 120)
    elapsed = int((time.monotonic() - start) * 1000)
    env, _ = harness.envelope_of(out)
    require(env and not expired and len(out.splitlines()) == 1, f"{name} missing response")
    codes, actions = harness.evidence(env)
    print(json.dumps(dict(log="ADR-VER-04", gate="GATE-TWIN-02", bead="BD-040", run_id=run, step=name,
                          command=shlex.join(argv), exit_code=code, duration_ms=elapsed,
                          envelope_digest="sha256:" + hashlib.sha256(out).hexdigest(),
                          refusal_codes=codes, next_actions=actions, **details)), flush=True)
    require(code == expected and not codes, f"{name} failed with exit {code} and refusals {codes}")
    return env


def save(path, rows):
    with path.open("xb") as out:
        out.write(canonical(rows))
    return path


def records(path, key, expected):
    try:
        with path.open("rb") as stream:
            rows = json.load(stream, object_pairs_hook=distinct)
    except (ValueError, RecursionError) as error:
        raise ValueError(f"invalid {path.name} adapter output") from error
    require(isinstance(rows, list) and len(rows) == len({r[key] for r in rows}) == expected,
            f"wrong count or duplicate key in {path.name}")
    return rows


def run(work, store, binary, pages=None):
    if pages is not None:
        # A test directory must not change the mirror or the saved release.
        sys.path.insert(0, str(ROOT / "tools/decision_checks"))
        from federal_mirror import check_destination, check_pages_location
        check_pages_location(store, pages)
        check_destination(store, pages, work, reuse=True)
    work.mkdir(mode=0o700)
    python = [sys.executable, "-I", "-B"]
    native = ["--from-mirror", store, "--pages", pages, "--mirror-binary", binary, "--as-known-at", CUT]
    index = [*native, "--reuse-pages"] if pages is not None else [
        "--check-mirror", store, "--mirror-binary", binary, "--as-known-at", CUT]
    checked = step("verify-inputs", [*python, "tools/decision_checks/site_index.py", *index,
                   "--out", work / "index.json"])
    require(checked["mirror"]["known_from"] == CUT and checked["mirror"]["pages"] == 98
            and checked["export_authorized"] is False, "unexpected federal release")
    arrays = work / "arrays"
    source = step("program-ids", [*python, "tools/week1_capture/lmop.py", "--out", arrays,
                                  *(native if pages is not None else [])])
    if pages is not None:
        require(source["mirror"] == checked["mirror"] and source["export_authorized"] is False
                and source["mirror_argv"] == [str(binary), "twin-crosswalk", "--ghgrp", str(arrays / "ghgrp.json"),
                                              "--lmop", str(arrays / "lmop.json"),
                                              "--valid-from", CUT[:10], "--known-from", CUT],
                "native crosswalk inputs lost their release, clock or command")
    gh, lp = arrays / "ghgrp.json", arrays / "lmop.json"
    hh = records(gh, "ghgrp_id", checked["hh"])
    listings = records(lp, "lmop_id", checked["lmop"])
    exact = source["unique_pairs"]
    ids = {r["ghgrp_id"] for r in hh}
    ambiguous = {k: sorted(x["lmop_id"] for x in v) for k, v in source["ambiguous"].items()}
    require((len(ids), len(hh), len(listings)) == (1125, checked["hh"], checked["lmop"])
            and len(listings) == 2641 and len(exact) == source["unique_program_ids"]
            and ids - exact.keys() - ambiguous.keys() == set(source["no_program_match"]),
            "incomplete HH or LMOP inventory")

    def compile_edges(name, left=gh, right=lp, duplicate=False, **details):
        argv = [binary, "twin-crosswalk", "--ghgrp", left, "--lmop", right,
                "--valid-from", CUT[:10], "--known-from", CUT]
        env = step(name, argv, expected=2 if duplicate else 0,
                   ghgrp_sha256=hashlib.sha256(left.read_bytes()).hexdigest(),
                   lmop_sha256=hashlib.sha256(right.read_bytes()).hexdigest(), **details)
        admission.check_context(env)
        require(env["verb"] == "mirror twin-crosswalk" and env["ok"] is (not duplicate)
                and type(env["exit"]) is int and env["refusals"] == []
                and env["exit"] == (2 if duplicate else 0), f"{name} wrong operation")
        result = env["result"]
        if duplicate:
            require("duplicate GHGRP facility ID" in result["error"] and "edges" not in result
                    and env["next_actions"], "duplicate reporter accepted")
            return None
        require(env["as_of"] == CUT and env["next_actions"] == [], f"{name} wrong cut or action")
        # The compiler walks the source rows in order. Preserve multiplicity while comparing edge sets.
        result["edges"].sort(key=lambda e: e["id"])
        return result

    require(source["reporting_year"] == 2023 and source["lmop_release"] == "2024-09"
            and source["parser"] == "lmop-2024-09-v1", "wrong cohort or parser")
    original = compile_edges("native", numerator=len(exact), denominator=len(ids), excluded=0, known_from=CUT,
                             cohort="RY2023 HH / September 2024 LMOP", ambiguous=ambiguous,
                             no_program_match=source["no_program_match"], parser=source["parser"],
                             ghgrp_archive=source["ghgrp_warc_sha256"], lmop_archive=source["lmop_warc_sha256"],
                             mirror_sha256=checked["mirror"]["inventory_sha256"])
    edges = original["edges"]
    require(len({e["id"] for e in edges}) == len(edges)
            and all(e["known_from"] == CUT and e["valid"] == {"start": CUT[:10]}
                    and e["support"] == "site_level" and e["from"]["program"] == "ghgrp"
                    and e["to"]["program"] == "lmop" and e["source_snapshot"] == "sha256:" + source["ghgrp_warc_sha256"]
                    and e["relation"] == ("candidate_match" if e["grade"] == "C" else "same_physical_complex")
                    for e in edges), "duplicate identity or incorrect support")
    pairs = {g: [(e["from"]["ident"], e["to"]["ident"]) for e in edges if e["grade"] == g] for g in "ABC"}
    require(len(pairs["A"]) == original["grade_a_count"] == len(exact) and dict(pairs["A"]) == exact
            and original["exact_name_matches_in_grade_a"] == source["exact_names"]
            and original["ghgrp_total"] == len(ids) and original["lmop_total"] == len(listings)
            and sorted(pairs["C"]) == sorted((k, v) for k, vs in ambiguous.items() for v in vs)
            and original["grade_c_candidate_count"] == len(ambiguous)
            and len(pairs["B"]) == original["grade_b_count"] == 2
            and dict(pairs["B"]) == {"1014843": "11961", "1014911": "21259"}
            and len(edges) == sum(map(len, pairs.values()))
            and original["unmatched_ghgrp_count"] == len(ids - {e["from"]["ident"] for e in edges}) == 3,
            "native crosswalk disagrees with the pinned releases")
    compile_edges("duplicate-reporter", save(work / "duplicate.json", hh + [hh[0]]), duplicate=True)
    reversed_rows = compile_edges("reverse", save(work / "reverse-hh.json", hh[::-1]),
                                  save(work / "reverse-lmop.json", listings[::-1]))
    require(canonical(original) == canonical(reversed_rows), "row order changed identity")
    point, = [r["location"] for r in hh if r["ghgrp_id"] == "1007615"]
    # GROWS (1249) is already coincident. Move Fairless onto that same point.
    moved = [dict(r, location=point) if r["lmop_id"] == "21203" else r for r in listings]
    require(moved != listings, "geometry control did not change a candidate")
    changed = compile_edges("coincident-candidate", right=save(work / "moved.json", moved))
    require(canonical(changed) == canonical(original), "geometry resolved an ambiguous program ID")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path)
    parser.add_argument("--store", type=Path, required=True)
    parser.add_argument("--pages", type=Path, help="restore from the mirror without access to the archives")
    parser.add_argument("--binary", default="fwaste-mirror")
    args = parser.parse_args()
    try:
        run(args.work, args.store, args.binary, args.pages)
    except (admission.payload.Refusal, OSError, KeyError, TypeError, IndexError, ValueError, AttributeError) as error:
        print(f"Crosswalk failed: {error}. Inspect the last step and the two pinned releases.", file=sys.stderr)
        sys.exit(8)
