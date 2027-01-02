"""Replay the public disposal compiler against the frozen Texas cohort, one filing at a time."""
import argparse
from fractions import Fraction
import hashlib
import os
from pathlib import Path
import sys
import uuid

ROOT = Path(__file__).resolve().parents[3]
sys.path[:0] = [str(ROOT / "tools/decision_checks"), str(ROOT / "tools/week1_capture"),
                str(ROOT / "tests/e2e")]
import ghgrp
import texas_source as tx
from admission import canonical, require
from mirror_steps import run_step


def cohort(sites):
    programs, permits = tx.read_csv(tx.FRS), tx.read_csv(tx.STATE)
    links, unmatched = tx.join(sites, programs, permits)
    result, balances = tx.reconstruct(sites, links)
    saved = tx.read_csv(tx.texas.SOURCE)
    tx.compare_saved(result, balances, saved)
    require((len(links), len(unmatched), len(balances)) == (76, 22, 54), "wrong Texas cohort")
    require(result["history_only_diagnostic"]["median"] == "1.259057" and
            [result["union"][q] for q in ("p25", "median", "p75")] == ["0.711024", "1.014530", "1.288415"]
            and (result["near_full"]["count"], result["near_full"]["within_factor_two"]) == (10, 4)
            and sorted(k for k, (_, rem) in balances.items() if rem < 0) == ["1007276", "1007894"],
            "Texas tails or signed distribution changed")
    reversed_sites = {k: dict(v, historic=v["historic"][::-1], annual=v["annual"][::-1])
                      for k, v in reversed(sites.items())}
    again, rest = tx.join(reversed_sites, programs[::-1], permits[::-1])
    require(rest == unmatched and tx.reconstruct(reversed_sites, again) == (result, balances),
            "input order changed the Texas result")

    # Two high ratios. Moving both permits and their state remainders leaves
    # the median untouched, so compare the actual joins with the retained rows.
    a, b = "1000090", "1000215"
    swapped = links.copy()
    for key, other in ((a, b), (b, a)):
        swapped[key] = dict(links[key], **{f: links[other][f] for f in
                            ("permits", "counted", "primary", "name", "state_st", "tx_type")})
    wrong, changed = tx.reconstruct(sites, swapped)
    require(wrong["union"]["median"] == result["union"]["median"]
            and {k for k in balances if changed[k] != balances[k]} == {a, b},
            "permit exchange did not isolate the two changed sites")
    try:
        tx.compare_saved(wrong, changed, saved)
    except ValueError as exc:
        require("differs at permits" in str(exc), "exchange missed the permit comparison")
    else:
        raise ValueError("accepted exchanged Texas permits")
    return result, balances


def check_total(key, site, record, result):
    observed = tx.union(key, site)["observed"][0]
    w = result["w_tons"]
    lo, hi = Fraction(w["lo"]), Fraction(w["hi"])
    require((w["unit"], w["basis"]) == ("t", "as_disposed") and lo <= observed <= hi
            and hi - lo <= Fraction(1, 1_000_000), f"{key} wrong observed mass or rounding")
    require(result["site_id"] == f"site:ghgrp-{key}" and result["coverage"] == dict(
        facility_id=key, reporting_vintage=2023, t3_isolated=False, first_reported_year=2024-record["years"],
        last_annual_year=2023, missing_years=[]) and result["unique_facility_years"] == record["years"]
        and result["hist_rows_in"] == len(site["historic"]) and result["annual_rows_in"] == len(site["annual"])
        and result["exact_duplicates_collapsed"] == record["duplicate_rows"]
        and result["quarantined_duplicates"] == result["contradictions"] == [],
        f"{key} wrong reporter, years, row count or duplicate handling")
    recent, = {Fraction(r["tons"]) for r in site["annual"] if r["year"] == 2023}
    # Only the fiscal-year comparison adds the eight months. Propagate both
    # outward-rounded endpoints to the state unit before checking the residual.
    for used in (lo, hi):
        remaining = (Fraction(site["capacity_t"]) - used - recent * Fraction(8, 12)) / tx.TONNES_PER_ST
        require(round(remaining) == record["remaining_st"] and
                tx.display(remaining / Fraction(record["state_st"])) == record["ratio"]
                and (remaining < 0) == (record["contradictions"] == ["negative_remaining"]),
                f"{key} wrong signed Texas residual")


def replay(work, binary, *, store=None, pages=None, as_of=None):
    run = os.environ.get("FWASTE_E2E_RUN_ID", "local-" + uuid.uuid4().hex)
    mirror = None
    if store is None:
        sites, cut = ghgrp.read_release()
    else:
        from federal_mirror import FilingStore, check_destination, filing_sites
        check_destination(store, pages, work, reuse=True)
        sites, mirror = filing_sites(FilingStore(store, pages, binary, as_of))
        cut = mirror["known_from"]
    result, balances = cohort(sites)
    work.mkdir(mode=0o700)
    pins = {ghgrp.WARC.name: ghgrp.DIGEST, **{p.name: d for p, d in tx.DIGESTS.items()}}
    evidence = dict(sources=pins, captured_through=cut, as_of="2024-08-31", included=len(balances),
                    excluded=len(result["sites"])-len(balances), near_full=result["near_full"],
                    other=result["other"], union=result["union"], historical=result["history_only_diagnostic"],
                    signed_rows_sha256=hashlib.sha256(canonical(result["sites"])).hexdigest(),
                    permit_swap_detected=True)
    if mirror is not None:
        evidence.update(mirror=mirror, export_authorized=False)

    def call(step, args, **options):
        return run_step(run, step, [binary, *args], bead="BD-041", timeout=45, **options)

    for key in sorted(balances):
        out = work / key
        record = result["sites"][key]
        argv = ghgrp.extract(sites, key, out)["mirror_argv"]
        require(argv[:2] == ["fwaste-mirror", "twin-cumulative"], "unexpected extraction command")
        base = ["twin-cumulative", "--site", f"site:ghgrp-{key}", "--hist", out / "historic.json"]
        call("history-" + key, base, expected=3, refusal=260)
        value = call("filing-" + key, argv[1:], evidence=evidence if key == min(balances) else None)
        check_total(key, sites[key], record, value)
        if key != "1005392":
            continue
        other = work / "1000090" / "annual.json"
        call("swapped-annual", [*base, "--annual", other], expected=4, refusal=257, cause="one reporter")
        original = sites[key]["annual"]
        extra = original[0] | {"tons": str(int(Fraction(original[0]["tons"])) + 1)}
        conflict = work / "conflict.json"
        with conflict.open("xb") as target:
            target.write(canonical([*original, extra]))
        args = list(argv[1:])
        args[args.index("--annual") + 1] = conflict
        call("changed-pair", args, expected=4, refusal=257, cause="extracted pair")
        disputed = call("quarantine", [*base, "--annual", conflict])
        item, = disputed["quarantined_duplicates"]
        require(item["year"] == extra["year"] and item["facility_id"] == key
                and Fraction(disputed["w_tons"]["lo"]) < Fraction(disputed["w_tons"]["hi"])
                and disputed["contradictions"][0]["kind"] == "duplicate_year_disagreement",
                "conflicting duplicate became a point")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("work", type=Path, help="new private directory for the two input arrays per filing")
    parser.add_argument("--binary", default="fwaste-mirror")
    parser.add_argument("--hh-store", type=Path, help="read the public HH filings from an admitted BD-001 store")
    parser.add_argument("--pages", type=Path, help="new private directory or complete recovered release")
    parser.add_argument("--as-of", help="UTC observation cut for all native reads")
    options = parser.parse_args()
    source = (options.hh_store, options.pages, options.as_of)
    if any(v is not None for v in source) and not all(source):
        parser.error("use --hh-store STORE --pages DIR --as-of UTC together")
    try:
        replay(options.work, options.binary, store=options.hh_store, pages=options.pages,
               as_of=options.as_of)
    except ghgrp.Refusal as error:
        remedy = error.remedy.replace("--mirror-binary", "--binary")
        print(f"BD-041 filing replay FWASTE-REF-{error.code} at {error}. {remedy}", file=sys.stderr)
        sys.exit(8)
    except (OSError, ValueError, KeyError, TypeError, IndexError) as error:
        print(f"BD-041 filing replay failed at {error}. Check the original release and binary.", file=sys.stderr)
        sys.exit(8)
