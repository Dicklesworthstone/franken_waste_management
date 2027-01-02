"""BD-043. Replay the frozen California comparison locally, without exporting SWIS rows."""
from collections import Counter, defaultdict
import csv
from datetime import datetime
from fractions import Fraction
import gzip
import hashlib
import io
from math import ceil, floor
import re

import texas_source as source
from ghgrp import Refusal, WARC as EPA, DIGEST as EPA_SHA, verified
from federal_mirror import filing_sites, with_filing_source
import warcread


SWIS = EPA.with_name("ca.swis-fetch.warc.gz")
SWIS_SHA = "838b5a9ba5809edfe2549af447f01c6303bf869476ecae416188ed424698e994"
URL = "https://www2.calrecycle.ca.gov/SolidWaste/Site/SiteActivityExports?format=2"
ACTIVITY_SHA = "eda2df6b944d357b3a12e27de416b90df0de5ef2bc250d7041ed96ca5b2a1398"
HEADER_SHA = "c56152ca9abd27c9214b9d7da8953dbf263c90618bb5ce1e3dfa0d6099b5dad9"
DISPOSAL = source.STATE.with_name("ca_swis_disposal_activities.csv")
DISPOSAL_SHA = "a9c063a808f5fdb78c24e0b85b33e39e16d1d43c7d3dd1c6d0c12bd73ec38d59"
JOINED = source.STATE.with_name("ca_joined.csv")
JOINED_SHA = "72a533d79b028b49ff82be2ea741b6cb2e4ff311f95a1b0c672d1ff13e512a2a"
TEXT = dict(swis="SWIS Number", site_name="Site Name", activity="Activity",
            act_status="Activity Operational Status", frs_id="EPA Federal RegistryID",
            rem_cap_date="Remaining Capacity Date", cap_uom="Capacity UoM")
NUMBERS = dict(lat="Latitude", lon="Longitude", rem_cap="Remaining Capacity",
               max_permit_cap="Max Permit Capacity")


def activity(row):
    result = {key: row[key].strip() for key in TEXT}
    for key in NUMBERS:
        value = row[key]
        if value and not re.fullmatch(r"-?[0-9]+(?:\.[0-9]+)?", value):
            raise ValueError(f"invalid SWIS {key}")
        result[key] = Fraction(value) if value else None
    return result


def activity_cells(line, index, width):
    before, marker, after = line.partition('"."')
    if not marker or '"."' in after or before.count('","') != 48:
        raise ValueError(f"unexpected SWIS ZIP boundary on line {index}")
    try:
        cells = next(csv.reader([before + '","' + after], strict=True))
    except csv.Error as exc:
        raise ValueError(f"invalid SWIS quoting on line {index}") from exc
    if len(cells) != width or cells[-1]:
        raise ValueError(f"unexpected SWIS activity width on line {index}")
    return cells


def disposal_rows(body):
    """Keep the source strings for exact comparisons with the installed adapter."""
    # The pinned CSV has a period instead of a comma at exactly one boundary
    # in the header AND each data record. Never repair periods inside fields.
    lines = body.decode("utf-16-le").splitlines()
    if not lines or hashlib.sha256(lines[0].encode()).hexdigest() != HEADER_SHA:
        raise ValueError("unrecognized SWIS activity header")
    fields = lines[0].replace("ZIP Code.Reporting", "ZIP Code,Reporting").split(",")
    records = []
    for i, line in enumerate(lines[1:], 2):
        cells = activity_cells(line, i, len(fields))
        row = dict(zip(fields, cells, strict=True))
        if row["Activity Category"] == "Disposal":
            records.append((i, row))
    return records, len(lines)-1


def parse_activity(body):
    records, count = disposal_rows(body)
    fields = {**TEXT, **NUMBERS}
    return [dict(activity({k: row[v] for k, v in fields.items()}), row=i) for i, row in records], count


def saved(path, digest):
    raw = verified(path, digest, 1 << 20)
    return list(csv.DictReader(io.StringIO(raw.decode()), strict=True))


def check_disposal(records, reference):
    # P02 used a tab export. Check the entire multiset including closed rows,
    # rather than assuming either identical transport bytes or identical order.
    def counts(rows):
        return Counter(tuple(row[k] for k in (*TEXT, *NUMBERS)) for row in rows)

    if counts(records) != counts(map(activity, reference)):
        raise ValueError("SWIS disposal activities differ from the P02 release")


def read_activity(raw, *, as_of=None):
    with gzip.GzipFile(fileobj=io.BytesIO(raw)) as stream:
        rows = [r for r in warcread.responses(stream, keep_limit=4 << 20) if r["url"] == URL]
    if len(rows) != 1 or rows[0]["status"] != 200 or not rows[0]["body"]:
        raise ValueError("missing, repeated or unsuccessful SWIS activity response")
    body = rows[0]["body"]
    if hashlib.sha256(body).hexdigest() != ACTIVITY_SHA:
        raise Refusal(530, 8, "SWIS activity digest mismatch", "Restore the anchored SWIS capture.")
    stamp = rows[0]["date"]
    if as_of is not None and as_of < stamp:
        raise Refusal(253, 5, "California activity records were not yet available",
                      f"Use --as-of {stamp} or later for the SWIS activity comparison.")
    records, size = parse_activity(body)
    check_disposal(records, saved(DISPOSAL, DISPOSAL_SHA))
    return records, size, stamp


def join(sites, records):
    groups = defaultdict(list)
    for row in records:
        if row["act_status"] in ("Active", "Inactive", "Closing"):
            groups[row["swis"]].append(row)
    registry = defaultdict(list)
    candidates = []
    for swis, rows in sorted(groups.items()):
        if not swis or len({(a["frs_id"], a["site_name"], a["lat"], a["lon"]) for a in rows}) != 1:
            raise ValueError("missing SWIS number or inconsistent site identity")
        row = rows[0]
        if row["frs_id"]:
            registry[row["frs_id"]].append(swis)
        candidates.append(dict(swis=swis, site_name=row["site_name"], list_name=row["site_name"],
                               list_lat=row["lat"], list_lon=row["lon"]))

    links, unmatched, uses = {}, [], Counter()
    for key, site in sorted(sites.items()):
        if site["state"] != "CA":
            continue
        frs = (site["frs_id"] or "").strip()
        ids = registry.get(frs)
        if ids:
            grade = "A"
        else:
            grade, matches = source.spatial(site, candidates)
            ids = [a["swis"] for a in matches]
        if not ids:
            unmatched.append(key)
            continue
        uses.update(ids)
        acts = [a for s in ids for a in groups[s] if a["rem_cap"] is not None]
        cy = [a for a in acts if a["cap_uom"] == "Cubic Yards"]
        ids_frs = {groups[s][0]["frs_id"] for s in ids} - {""}
        links[key] = dict(grade=grade, swis=ids, frs_conflict=bool(frs and ids_frs - {frs}),
                          n_disposal_acts_with_rem=len(acts), n_acts_cy=len(cy),
                          uoms=sorted({a["cap_uom"] for a in acts}), cy=cy)
    for link in links.values():
        link["shared"] = any(uses[s] > 1 for s in link["swis"])
    return links, unmatched, len(groups)


def measurement_date(text):
    # P02 uses the midpoint of the day on a 365.25-day year and rounds to
    # thousandths of a year before prorating the annual submission.
    day = datetime.strptime(text, "%m/%d/%Y %I:%M:%S %p").date()
    part = Fraction(4 * day.timetuple().tm_yday - 2, 1461)
    return day.isoformat(), day.year + round(part, 3)


def cumulative(key, site, when):
    # The sole closed P02 match stopped reporting before 2023. Reconstruct
    # that historical extrapolation but never include it in the open cohort.
    end = 2023 if site["is_open"] == "Y" else max((r["year"] for r in site["annual"]), default=2023)
    bounds, copies = source.year_bounds(key, site, through=end)
    for year, (low, high) in sorted(bounds.items()):
        if low != high:
            raise Refusal(531, 8, f"disagreeing disposal totals at {key} in {year}",
                          "Reconcile the repeated year before using the comparison.")
    if when < min(bounds):
        raise ValueError(f"state measurement predates disposal series at {key}")
    # All quantities are exact metric tons. Projection starts at the first
    # year without observations, even on a cut in a later partial year.
    observed = sum(low * min(1, max(0, when-y)) for y, (low, _) in bounds.items())
    projection = bounds[end][0] * max(0, when-end-1)
    return observed, projection, sum(len(v)-1 for v in copies.values())


def airspace_band(cy):
    if cy <= 0:
        raise ValueError("positive airspace required")
    return Fraction(2, 5) * cy, Fraction(9, 10) * cy


def airspace_screen(remainder_t, cy):
    """OPEN-TWIN-1 conditional consistency only, with the federal calculation held fixed."""
    federal = remainder_t / source.TONNES_PER_ST
    low, high = airspace_band(cy)
    position = "below" if federal < low else "above" if federal > high else "inside"
    return dict(position=position, state_st=[floor(low), ceil(high)],
                federal_st=[floor(federal), ceil(federal)],
                federal_minus_state_st=[floor(federal-high), ceil(federal-low)])


def balance(key, site, when):
    observed, projection, repeats = cumulative(key, site, when)
    return observed, projection, repeats, Fraction(site["capacity_t"]) - observed - projection


def compare_site(key, site, link):
    cy = link["cy"]
    if not cy or any(not a["rem_cap_date"] or not a["max_permit_cap"]
                     or a["max_permit_cap"] < 0 or a["rem_cap"] < 0 for a in cy):
        raise ValueError(f"incomplete cubic-yard evidence at {key}")
    dates = sorted({measurement_date(a["rem_cap_date"]) for a in cy})
    when = dates[-1][1]
    observed, projection, repeats, rem = balance(key, site, when)
    capacity = Fraction(site["capacity_t"])
    state = sum(a["rem_cap"] for a in cy)
    maximum = sum(a["max_permit_cap"] for a in cy)
    if capacity <= 0 or state <= 0:
        raise ValueError(f"nonpositive comparison denominator at {key}")
    fed_frac, state_frac = rem / capacity, state / maximum
    excluded = []
    if site["is_open"] != "Y":
        excluded.append("closed")
    if link["grade"] == "R":
        excluded.append("relaxed_only")
    if link["shared"]:
        excluded.append("shared_swis")
    # The saved P02 benchmark sums cubic-yard activities and takes their
    # latest date. Preserve that number for comparison while marking the
    # mixed-date case ineligible for any single-date screen.
    public = dict(grade=link["grade"], frs_conflict=link["frs_conflict"], excluded_for=excluded,
                  activity_dates=[day for day, _ in dates], cubic_yard_activities=len(cy),
                  repeated_rows=repeats, observed_t=source.display(observed),
                  extrapolated_t=source.display(projection), signed_remainder_t=source.display(rem),
                  ghgrp_fraction=source.display(fed_frac), swis_fraction=source.display(state_frac),
                  fraction_ratio=source.display(fed_frac/state_frac))
    if not excluded:
        if len(dates) != 1:
            public["screen_unavailable"] = "mixed_activity_dates"
        elif len(cy) != 1 or len(link["swis"]) != 1:
            public["screen_unavailable"] = "unresolved_activity_membership"
        else:
            public["conditional_airspace"] = airspace_screen(rem, state)
    # P02 divides the two four-place displayed fractions, not their inputs.
    # Never use that rounded ratio to decide which side of a boundary won.
    legacy = dict(n_disposal_acts_with_rem=link["n_disposal_acts_with_rem"], n_acts_cy=len(cy),
                  capacity_t=capacity, s_rem_cy=state, s_max_permit_cy=maximum, s_rem_date=when,
                  s_rem_date_spread_yrs=round(when-dates[0][1], 2), g_rem_t_at_sdate=round(rem),
                  g_frac_rem=round(fed_frac, 4), s_frac_rem=round(state_frac, 4))
    legacy["ratio_frac"] = round(legacy["g_frac_rem"]/legacy["s_frac_rem"], 4)
    return public, legacy, fed_frac/state_frac


def check_join(sites, links, results, reference):
    if len(reference) != len(links) or {r["facility_id"] for r in reference} != links.keys():
        raise ValueError("California facility inventory differs from P02")
    for row in reference:
        key = row["facility_id"]
        site, link = sites[key], links[key]
        facts = dict(swis="|".join(link["swis"]), grade=link["grade"], ghgrp_name=site["facility_name"],
                     is_open=site["is_open"], swis_shared_with_other_fid=str(link["shared"]),
                     uoms="|".join(link["uoms"]))
        for field, value in facts.items():
            if row[field] != value:
                raise ValueError(f"{key} differs at {field}")
        for field, value in results[key][1].items():
            if Fraction(row[field]) != value:
                raise ValueError(f"{key} differs at {field}")


def reconstruct(sites, records, reference):
    links, unmatched, group_count = join(sites, records)
    results = {k: compare_site(k, sites[k], m) for k, m in links.items()}
    check_join(sites, links, results, reference)
    rows = {k: result[0] for k, result in results.items()}
    cohort = {k: ratio for k, (row, _, ratio) in results.items() if not row["excluded_for"]}
    report = dict(sites=rows, matched=len(links), unmatched=unmatched, excluded=len(links)-len(cohort),
                hh_facilities=len(links)+len(unmatched), swis_active_disposal_sites=group_count,
                grades=Counter(row["grade"] for row in rows.values()),
                registry_conflicts=Counter(row["grade"] for row in rows.values() if row["frs_conflict"]),
                fraction_ratio=source.distribution(cohort.values()),
                p02_display_ratio=source.distribution(results[k][1]["ratio_frac"] for k in cohort),
                auf_st_per_cy=["0.40", "0.90"],
                conditional_airspace=Counter(row["conditional_airspace"]["position"]
                                             for row in rows.values() if "conditional_airspace" in row),
                screen_unavailable={k: r["screen_unavailable"] for k, r in rows.items()
                                    if "screen_unavailable" in r})
    return report, links


def replay(sites, archive, *, owners, as_of):
    """One checked join supplies both the cohort reports and the individual site view."""
    records, count, stamp = read_activity(archive, as_of=as_of)
    joined = saved(JOINED, JOINED_SHA)
    report, links = reconstruct(sites, records, joined)
    roles = None
    if owners:
        import california_owners
        reference = saved(JOINED.with_name("ca_owner_operator_check.csv"), california_owners.REFERENCE_SHA)
        roles = california_owners.compare(archive, sites, report, joined, stamp, as_of, reference)
    digests = {EPA.name: EPA_SHA, SWIS.name: SWIS_SHA, "activity_body": ACTIVITY_SHA,
               DISPOSAL.name: DISPOSAL_SHA, JOINED.name: JOINED_SHA}
    report["extrapolation"] = "last reported annual rate after last submitted year"
    for result in (report, roles):
        if result is not None:
            result.setdefault("digest_sha256", {}).update(digests)
            result.update(reporting_year=2023, swis_captured_at=stamp, swis_activity_rows=count,
                          disposal_activities=len(records), swis_tier="T3", export_authorized=False,
                          capacity_disclosure_claim=False, decision_grade=False)
    return report, roles, links, records


def challenge(path=EPA, swis=SWIS, *, owners=False, basis=False, as_of=None):
    try:
        if basis and owners:
            raise ValueError("the B4 comparison does not establish ownership")
        archive = verified(swis, SWIS_SHA, 2 << 20)
        sites, receipt = filing_sites(path, include_parents=owners)
        if basis:
            from twin_bench import basis_review
            report = basis_review(sites, archive, as_of)
            report["federal_archive_read"] = receipt is None
            return with_filing_source(report, receipt)
        report, roles, _, _ = replay(sites, archive, owners=owners, as_of=as_of)
        return with_filing_source(roles if owners else report, receipt)
    except Refusal as exc:
        # Do not echo a supplied path or filename in a captured refusal.
        if exc.code == 530:
            raise Refusal(530, 8, "unrecognized California comparison input", exc.remedy) from exc
        raise
    except FileNotFoundError as exc:
        raise Refusal(253, 5, "missing California comparison input",
                      "Restore the P02 files and supply the pinned local --swis-warc and EPA filings.") from exc
    except OSError as exc:
        raise Refusal(531, 8, "unreadable California comparison input",
                      "Check local file permissions and restore the pinned releases.") from exc
    except (ValueError, KeyError, ArithmeticError, csv.Error) as exc:
        raise Refusal(531, 8, str(exc), "Check the first difference and restore the frozen releases.") from exc
