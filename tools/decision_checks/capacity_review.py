"""Keep the two P02 state comparisons, the federal findings and the review experiment separate."""

from fractions import Fraction
from math import ceil, floor

import california as ca
import contradictions
import texas
import texas_review as audit
import texas_source as tx
from us_assets import canonical, payload, require

FORMAT = "fwaste-capacity-review-v1"
CLAIMS = {
    "export_authorized": False,
    "decision_grade": False,
    "capacity_disclosure_claim": False,
    "ranking_changed": False,
    "physical_identity_claim": False,
}
WIDTHS = audit.WIDTHS
RATES = (400, 800, 1200, 1600, 2000)


def enclose(x):
    return [floor(x), ceil(x)]


def pair(a, b, values):
    """Return the exact limiting width and the two closest possible leads. State orders the endpoints."""
    a, b = sorted((a, b), key=lambda k: values[k][0])
    sa, ga = map(Fraction, values[a])
    sb, gb = map(Fraction, values[b])
    require(0 < sa < sb and ga > gb >= 0, "not a strict reversal")
    left = 100 * (sb - sa) / (sb + sa)
    right = 100 * (ga - gb) / (ga + gb)
    limit = min(left, right)
    leads = {
        str(w): [
            enclose(((100 - w) * sb - (100 + w) * sa) / 100),
            enclose(((100 - w) * ga - (100 + w) * gb) / 100),
        ]
        for w in WIDTHS
        if w < limit
    }
    return {
        "higher_federal": a,
        "higher_state": b,
        "ends_at_pct": str(limit),
        "limiting": "both" if left == right else "state" if left < right else "federal",
        "leads_st": leads,
    }


def review(raw, exact, seconds=0.1):
    """Check every benchmark against the separate reader and the unrounded source balances."""
    report = texas.comparison(raw, seconds=seconds)
    checked = audit.verify(
        canonical({"diagnostic_only": True, "case": "texas", "result": report}),
        raw,
        texas.DIGEST,
        seconds=seconds,
    )
    saved = texas.pinned_balances(raw)
    pool = {k: v for k, v in saved.items() if v[1] >= 0}
    require(
        set(saved) == set(exact) and (set(saved) - set(pool)) == {k for k, v in exact.items() if v[1] < 0},
        "different mandatory reviews at source precision",
    )
    edges = [pair(i, j, pool) for i, j in texas.conflicts(pool, 0)]
    original = {k: v for k, v in exact.items() if k in pool}
    require(
        all(
            original[e["higher_federal"]][1] > original[e["higher_state"]][1]
            and original[e["higher_state"]][0] > original[e["higher_federal"]][0]
            for e in edges
        ),
        "pair direction differs before rounding",
    )
    for w in WIDTHS:
        frozen = {
            tuple(sorted((r["higher_federal"], r["higher_state"]))) for r in edges if str(w) in r["leads_st"]
        }
        require(
            frozen == set(texas.conflicts(pool, w)) == set(texas.conflicts(original, w)),
            "P02 ordering differs from the unrounded comparison",
        )
    return {"checked": checked, "comparison": report, "edges": edges, "optional": sorted(pool)}, pool


def rate_experiment(pool, key, cy, rate):
    """Vary one reported conversion in isolation. No recommendation survives a changed input."""
    require(key in pool and type(rate) is int and rate in RATES and cy > 0, "invalid compaction comparison")
    alternate = Fraction(cy) * rate / 2000
    changed = {**pool, key: (alternate, pool[key][1])}
    rows = {}

    def opponents(values, w):
        a, b = values[key]
        return {
            i
            for i, (s, g) in values.items()
            if ((100 - w) * a > (100 + w) * s and (100 - w) * g > (100 + w) * b)
            or ((100 - w) * s > (100 + w) * a and (100 - w) * b > (100 + w) * g)
        }

    for w in WIDTHS:
        before, after = opponents(pool, w), opponents(changed, w)
        rows[str(w)] = {
            "lost": sorted(before - after),
            "gained": sorted(after - before),
            "retained": sorted(before & after),
        }
    return {"state_st": enclose(alternate), "changes": rows}


def texas_rows(sites, seconds):
    programs, permits = tx.read_csv(tx.FRS), tx.read_csv(tx.STATE)
    links, unmatched = tx.join(sites, programs, permits)
    report, values = tx.reconstruct(sites, links)
    saved = tx.read_csv(texas.SOURCE)
    tx.compare_saved(report, values, saved)
    raw = payload.verified(texas.SOURCE, texas.DIGEST, 2 << 20)
    benchmark, pool = review(raw, values, seconds)
    by_id = {p["permit"]: (i, p) for i, p in enumerate(permits, 2)}
    for line, reference in enumerate(saved, 2):
        k = reference["facility_id"]
        row = report["sites"][k]
        row["join_row"] = line
        row["records"] = []
        for pid in row["permits"]:
            n, p = by_id[pid]
            program_rows = [
                r
                for r, pgm in enumerate(programs, 2)
                if pgm["facility_id"] == k
                and pgm["pgm_sys_acrnm"] == "TX-TCEQ ACR"
                and pgm["pgm_sys_id"].strip().upper() in p["rn"].upper().split("|")
                and pgm["pgm_sys_id"].strip()
            ]
            row["records"].append(
                dict(
                    row=n,
                    frs_rows=program_rows,
                    counted=pid in row["counted"],
                    **{
                        f: p[f]
                        for f in (
                            "permit",
                            "site_name",
                            "county",
                            "type",
                            "rem_cy",
                            "rate_lb_cy",
                            "rem_tons_st",
                            "tons_fy2024_st",
                            "rem_yrs",
                        )
                    },
                )
            )
        if k in values:
            row["exact_remainder_st"] = enclose(values[k][1])
            row["p02_remainder_st"] = enclose(
                (Fraction(reference["capacity_t"]) - Fraction(reference["g_cum_t_asof"])) / tx.TONNES_PER_ST
            )
        if k in pool:
            counted = [p for p in row["records"] if p["counted"]]
            if len(counted) == 1 and Fraction(counted[0]["rem_cy"]) > 0:
                cy = Fraction(counted[0]["rem_cy"])
                row["break_even_lb_cy"] = str(pool[k][1] * 2000 / cy)
                row["experiments"] = {str(rate): rate_experiment(pool, k, cy, rate) for rate in RATES}
    return dict(**report, unmatched=unmatched, matched=len(links), eligible=len(values), **benchmark)


def california_rows(sites, archive):
    report, _, links, _ = ca.replay(sites, archive, owners=False, as_of=None)
    for line, joined in enumerate(ca.saved(ca.JOINED, ca.JOINED_SHA), 2):
        key = joined["facility_id"]
        link = links[key]
        public = report["sites"][key]
        # No ownership, operator, contact, street or unparsed SWIS fields enter the page.
        public.update(
            join_row=line,
            swis=link["swis"],
            shared=link["shared"],
            units=link["uoms"],
            records=[
                {
                    "row": q["row"],
                    "swis": q["swis"],
                    "name": q["site_name"],
                    "activity": q["activity"],
                    "on": ca.measurement_date(q["rem_cap_date"])[0],
                    "remaining_cy": str(q["rem_cap"]),
                    "maximum_cy": str(q["max_permit_cap"]),
                }
                for q in link["cy"]
            ],
        )
    return report


def study(national, intake_pin, *, warc=ca.EPA, swis=ca.SWIS, seconds=0.1):
    sites = tx.ghgrp.read_sites(warc)
    archive = payload.verified(swis, ca.SWIS_SHA, 2 << 20)
    inventory = contradictions.inventory(sites)
    texas_report = texas_rows(sites, seconds)
    california_report = california_rows(sites, archive)
    rows = {}
    for state, report in (("TX", texas_report), ("CA", california_report)):
        keys = {k for k, site in sites.items() if site["state"] == state}
        require(
            keys == {k for k, v in national["sites"].items() if v["state"] == state and "2023" in v["history"]}
            and keys == set(report["sites"]) | set(report["unmatched"])
            and len(keys) == len(report["sites"]) + len(report["unmatched"]),
            "state reporter missing, duplicated or absent from 2023 filings",
        )
        for k in sorted(keys):
            site = sites[k]
            us = national["sites"][k]
            f = us["history"]["2023"]
            require(
                site["is_open"] == f["open"] and Fraction(site["capacity_t"]) == Fraction(f["design_t"]),
                "different 2023 report at " + k,
            )
            if k in texas_report["sites"] and not texas_report["sites"][k]["excluded_for"]:
                tx_site = texas_report["sites"][k]
                require(
                    tx.display(Fraction(f["design_t"]) - Fraction(f["balance_t"]))
                    == tx_site["reported_cumulative_t"]
                    and tx.display(Fraction(f["annual_t"]) * 2 / 3) == tx_site["extrapolated_t"],
                    "different historical disposal at " + k,
                )
            rows[k] = {
                "name": site["facility_name"],
                "state": state,
                "county": site["county"],
                "point": us["point"],
                "hh": f["ref"],
                "status": us["status"],
                "open": f["open"],
                "design_t": f["design_t"],
                "balance_t": f["balance_t"],
                "annual_t": f["annual_t"],
            }
    return dict(
        format=FORMAT,
        intake_pin=intake_pin,
        sites=rows,
        texas=texas_report,
        california=california_report,
        inventory=inventory,
        known_from=max(national["known_from"], california_report["swis_captured_at"]),
        **CLAIMS,
    )


def evaluate(data, selection):
    """The same fixed list at every width. Count each edge once, in review order."""
    graph = data["texas"]
    require(
        isinstance(selection, (list, tuple))
        and 1 <= len(selection) <= 3
        and all(isinstance(k, str) and k in graph["optional"] for k in selection)
        and len(set(selection)) == len(selection),
        "choose one to three different optional Texas reporters",
    )
    results = []
    for cohort in graph["comparison"]["cohorts"]:
        w = cohort["stress_pct"]
        edges = [(e["higher_state"], e["higher_federal"]) for e in graph["edges"] if str(w) in e["leads_st"]]
        gains = [0] * len(selection)
        overlap = 0
        for edge in edges:
            hit = [i for i, k in enumerate(selection) if k in edge]
            if hit:
                gains[hit[0]] += 1
                overlap += len(hit) - 1
        best = cohort["alternatives"][len(selection) - 1]["optimal"]["reached"]
        require(sum(gains) <= best, "comparison exceeded the checked maximum")
        results.append(
            {
                "width": w,
                "conflicts": len(edges),
                "reached": sum(gains),
                "marginal": gains,
                "overlap": overlap,
                "untouched": len(edges) - sum(gains),
                "behind": best - sum(gains),
            }
        )
    return {"selection": list(selection), "tests": results}
