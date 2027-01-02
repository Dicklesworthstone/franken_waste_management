"""Check the installed owner reader against the original C024 cohort and each supplied SWIS capture.

Run in a private directory using neutral input filenames. Only reporter IDs, pins and aggregate counts
belong in the log. The original category agreement and actual name evidence are separate comparisons.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "bd-043"))
import state
from state import ca, require
import california_owners as owners


def same(got, expected, field):
    # Compare wire types too. A boolean cannot stand in for a row number or parent index.
    require(json.dumps(got, sort_keys=True) == json.dumps(expected, sort_keys=True), "different " + field)


def comparison(parent, name):
    signal = owners.witness(parent, name)
    a, b = owners.organization(parent), owners.organization(name)
    brand = next((prefix for prefix in ("REPUBLIC SERVICES", "RECOLOGY", "WASTE MANAGEMENT", "WASTE CONNECTIONS")
                  if all((text + " ").startswith(prefix + " ") for text in (a, b))), None)
    return dict(signal=signal or "unresolved", name=a if signal == "normalized_name" else None, brand=brand)


def state_rows(parent, card, sources, cut):
    expected = []
    for row in card["roles"]:
        source = sources[row["source"]]
        start = row["started_on"]
        timing = "start_unknown" if start is None else "started" if start <= cut[:10] else "starts_later"
        expected.append(dict(role=row["role"], name=row["name"], source=source["source"], row=row["row"],
                             release=row["source"], grade=card["grade"], started_on=start, timing=timing,
                             known_from=card["known_from"], attribution=source["attribution"],
                             sha256=source["sha256"], captured_at=source["captured_at"],
                             parent_comparison=comparison(parent, row["name"])))
    return expected


def changed(before, after):
    def rows(card, role):
        return Counter((r["name"], r["started_on"]) for r in card["roles"] if r["role"] == role)
    return [role for role in owners.ROLES if rows(before, role) != rows(after, role)]


def check_site(answer, index, cards, key, cut):
    reporter = index["hh"][key]
    # Exactly one named reporting parent per site on the original 57. A different share or an
    # extra parent changes that comparison, even when the first name happens to agree.
    match = re.fullmatch(r"(.+) \(([\d.]*)%\)", reporter["reported_parent"])
    require(match and ";" not in match[1], "different C024 parent population")
    name, share = match.groups()
    prefix = comparison(name, name)["brand"]
    position = dict(names={owners.organization(name): [0]}, brands={prefix: [0]} if prefix else {})
    place = {field: reporter["place"][field] for field in ("name", "county", "state")}
    same(answer["site"], dict(id="hh:" + key, **place), "reporter")
    same(answer["parent_statements"], position, "parent lookup")
    expected = [dict(name=name, role="parent", source="epa.ghgrp_hh_tt", share=share or None, reporting_year="2023",
                     known_from=reporter["dimension"]["captured_at"], citation=reporter["dimension"])]
    for listing, row in index["lmop"].items():
        if row["ghgrp_id"] == key:
            for role in owners.ROLES:
                if other := row["reported_" + role]:
                    expected.append(dict(name=other, source="epa.lmop", role=role, release="2024-09",
                                         known_from=index["lmop_at"], record="lmop:" + listing,
                                         workbook_row=row["workbook_row"], parent_comparison=comparison(name, other)))
    visible = [v for v in cards["sites"][key] if v["known_from"] <= cut]
    if visible:
        expected.extend(state_rows(name, visible[-1], cards["sources"], cut))
    same(answer["statements"], expected, "role statement or source")
    history = [dict(known_from=a["known_from"], next_known_from=b["known_from"], changed_roles=changed(a, b),
                    statements=state_rows(name, a, cards["sources"], a["known_from"]))
               for a, b in zip(visible, visible[1:])]
    same(answer["earlier"], history, "role history")
    distinct = {}
    for row in expected:
        distinct.setdefault(owners.organization(row["name"]), set()).add(row["source"])
    same(answer["distinct_names"], {k: sorted(v) for k, v in distinct.items()}, "distinct names")
    return [s for s in answer["statements"] if s["source"] == "ca.swis"]


def baseline(sites, index, cards):
    # Reconstruct membership from the disposal activities, before the mixed-date screen
    # excludes one reporter from the capacity calculation. Read role rows from the WARC too.
    raw = ca.verified(ca.SWIS, ca.SWIS_SHA, 2 << 20)
    report, reference, _, _ = ca.replay(sites, raw, owners=True, as_of=state.FIRST)
    require(reference["cohort"] == len(reference["sites"]) == 57, "different C024 denominator")
    require(report["screen_unavailable"] == {"1004010": "mixed_activity_dates"}, "different measurement screen")
    for key in reference["sites"]:
        require(index["hh"][key]["reported_parent"] == sites[key]["parent_company"], "different parent filing")
        first = cards["sites"][key][0]
        require(first["known_from"] == state.FIRST and first["grade"] in ("A", "B"), "different first admission")
    return reference


def reconcile(rows, reference):
    broad, historical, direct, added, unresolved = [], 0, 0, {}, []
    same(sorted(rows), sorted(reference["sites"]), "C024 reporters")
    for key, records in sorted(rows.items()):
        facts = reference["sites"][key]
        old, matches = [], []
        for role in owners.ROLES:
            candidates = []
            for r in records:
                if r["role"] != role:
                    continue
                signal = r["parent_comparison"]["signal"]
                candidates.append(dict(row=r["row"], started_on=r["started_on"],
                                       signals=[] if signal == "unresolved" else [signal]))
            same(sorted(candidates, key=lambda r: r["row"]), facts[role]["candidates"], "C024 role citations")
            if facts[role]["p02_agrees"]:
                old.append(role)
            if any(r["signals"] for r in candidates):
                matches.append(role)
        if matches:
            direct += 1
        if old:
            historical += 1
            if all(facts[r]["public_category_only"] for r in old):
                broad.append(key)
        elif matches:
            added[key] = matches
        else:
            unresolved.append(key)
    same(added, reference["added_roles"], "five additional role comparisons")
    same(unresolved, reference["unresolved"], "unresolved sites")
    same(broad, reference["public_category_matches"], "broad categories")
    require((historical, len(broad), len(added), len(unresolved), direct) == (41, 32, 5, 11, 15),
            "historical and direct name comparisons differ")
    return dict(cohort=len(rows), historical=historical, broad_categories=len(broad),
                added_roles=added, corrected=historical + len(added), unresolved=unresolved,
                direct_signals=direct, current_control_claim=False)


def replay(args):
    sites, cards, editions, pin = state.inputs(args, args.swis)
    index = json.loads(args.index.read_bytes())
    reference = baseline(sites, index, cards)
    _, _, read = state.reader(args, cards, pin, bead="BD-046", timeout=240)
    keys = sorted(reference["sites"])

    def observe(key, cut, label):
        result, _ = read(label + "-" + key, "owner show hh:" + key, cut)
        return check_site(result["owner"], index, cards, key, cut)

    require(not observe("1004010", "2026-12-01T05:46:54Z", "before"), "role appeared ahead of release")
    for number, (cut, _, _) in enumerate(editions):
        rows = {k: observe(k, cut, f"capture-{number}") for k in keys}
        signals = Counter(r["parent_comparison"]["signal"] for records in rows.values() for r in records)
        summary = dict(cut=cut, roles=sum(signals.values()), by_signal=dict(signals))
        if number == 0:
            summary.update(reconcile(rows, reference), sources=reference["digest_sha256"],
                           excluded=reference["excluded_by_reason"], unmatched=len(reference["unmatched"]))
        print(json.dumps(summary, sort_keys=True), file=sys.stderr)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", default="fwaste")
    parser.add_argument("--index", type=Path, required=True)
    parser.add_argument("--cards", type=Path, required=True)
    parser.add_argument("--swis", nargs=2, action="append", default=[], metavar=("DIR", "SHA256"))
    try:
        replay(parser.parse_args())
    except (ValueError, TypeError, KeyError, OSError, AttributeError, IndexError, state.ghgrp.Refusal):
        print("Ownership replay failed. Check the original federal index, ordered SWIS captures, cards and CLI.",
              file=sys.stderr)
        sys.exit(8)
