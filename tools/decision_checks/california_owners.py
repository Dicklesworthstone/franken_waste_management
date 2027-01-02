"""C024. Reproduce the historical labels and distinguish them from evidence of control."""
from collections import Counter, defaultdict
from datetime import datetime
import gzip
import io
import re

from ghgrp import Refusal
import warcread


REFERENCE_SHA = "16584497707e2ac6831f8f664a29dc234165af8c0bc54d80da1d8913c382d78d"
PREFIX = "https://www2.calrecycle.ca.gov/SolidWaste/Site/Site"
ROLES = {
    "owner": ("Owners", "35fafafe2b6f73015a65cf5e128d3ed93f87b2ef8253fbcf35663efa0a82bc5c"),
    "operator": ("Operators", "6d6f41feaa6b12c61c6bb0b0fc5f9ef0d87261fe699768b0b852ec51e0416c72"),
}


def read_roles(body, role, selected):
    # The two pinned files contain unescaped quotes, including in contact
    # fields. Validate the release's quoted delimiters before projecting only
    # the role columns. Do not decode a contact as an organization or log it.
    lines = iter(body.decode("utf-16-le").splitlines())
    header = next(lines, "").split(",")
    if (header[1:2] != ["SWIS Number"]
            or header[8:11] != ["Is Archived", role.title()+" Name", "Started On"]):
        raise ValueError(f"unexpected SWIS {role} schema")
    groups = defaultdict(list)
    for index, line in enumerate(lines, 2):
        fields = line[1:-2].split('","')
        if (not line.startswith('"') or not line.endswith('",') or len(fields) != 22
                or fields[8] not in ("Yes", "No")):
            raise ValueError(f"invalid SWIS {role} row {index}")
        if fields[8] == "Yes" or fields[1] not in selected:
            continue
        if not fields[9].strip() or '"' in fields[9]:
            raise ValueError(f"ambiguous SWIS {role} name at row {index}")
        try:
            start = datetime.strptime(fields[10], "%m/%d/%Y").date().isoformat() if fields[10] else None
        except ValueError as exc:
            raise ValueError(f"invalid SWIS {role} start at row {index}") from exc
        groups[fields[1]].append(dict(row=index, name=fields[9].strip(), started_on=start))
    return groups


def role_sources(archive, selected):
    tables, sources = {}, {}
    urls = {PREFIX + kind + "Exports?format=2": role for role, (kind, _) in ROLES.items()}
    with gzip.GzipFile(fileobj=io.BytesIO(archive)) as stream:
        for response in warcread.responses(stream, keep_limit=3 << 20):
            url = response["url"]
            if url not in urls:
                continue
            role = urls[url]
            if (role in tables or response["status"] != 200 or not response["body"]
                    or response["sha256"] != ROLES[role][1]):
                raise ValueError(f"invalid SWIS {role} response")
            tables[role] = read_roles(response["body"], role, selected)
            sources[role] = dict(url=url, sha256=response["sha256"], captured_at=response["date"])
    if tables.keys() != ROLES.keys():
        raise ValueError("incomplete SWIS role exports")
    return tables, sources


def historical_label(name):
    """Reproduce P02 step 7 verbatim in meaning, including its County false positive."""
    text = name.upper()
    public = (r"COUNTY|CITY|DISTRICT|AUTHORITY|AGENCY|DEPARTMENT|UNITED STATES|U\.S\.|\bUS\b|STATE OF|"
              r"ARMY|NAVY|MARINE|AIR FORCE|JPA|JOINT POWERS|SANITATION|\bOC WASTE")
    if re.search(public, text) and "WASTE CONNECTIONS US" not in text:
        return "PUBLIC"
    for label, pattern in (("WM", r"WASTE MANAGEMENT|USA WASTE|\bWM\b|WMI\b"),
                           ("REPUBLIC", r"REPUBLIC|BROWNING|\bBFI\b|ALLIED WASTE"),
                           ("WCN", "WASTE CONNECTIONS"), ("GFL", r"\bGFL\b")):
        if re.search(pattern, text):
            return label
    return "OTHER:" + re.sub(r"\s*\(\d+%\)", "", text)[:30]


def organization(name):
    """Keep the whole organization and legal suffix, with limited spelling normalization."""
    # A printed share can be fractional or blank. Compatibility folding
    # would also equate distinct printed names such as ① and 1.
    text = re.sub(r"\s*\((?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)?%\)$", "", name.upper().strip())
    words = re.sub(r"[.,]", " ", text).split()
    if words and words[-1] == "CO":
        words[-1] = "COMPANY"
    return " ".join(words)


def witness(parent, role_name):
    a, b = organization(parent), organization(role_name)
    if a and a == b:
        return "normalized_name"
    for brand in ("REPUBLIC SERVICES", "RECOLOGY", "WASTE MANAGEMENT", "WASTE CONNECTIONS"):
        if all(name == brand or name.startswith(brand + " ") for name in (a, b)):
            return "shared_brand"
    return None


def reconcile(key, parent, records, expected):
    parents = [part.strip() for part in parent.split(";") if part.strip()]
    labels = {historical_label(p) for p in parents}
    if (not labels or expected["ghgrp_parent"] != ";".join(parents)
            or expected["ghgrp_brand"] != "|".join(sorted(labels))):
        raise ValueError(f"{key} differs at GHGRP parent")
    result = {}
    for role in ROLES:
        rows = records[role]
        names = {historical_label(r["name"]) for r in rows}
        match = labels & names
        if (expected["swis_"+role+"_brand"] != "|".join(sorted(names))
                or expected["agree_"+role] != str(bool(match))):
            raise ValueError(f"{key} differs at SWIS {role}")
        evidence = []
        for row in rows:
            reasons = {witness(p, row["name"]) for p in parents} - {None}
            evidence.append(dict(row=row["row"], started_on=row["started_on"], signals=sorted(reasons)))
        result[role] = dict(p02_agrees=bool(match), public_category_only=match == {"PUBLIC"},
                            candidates=sorted(evidence, key=lambda r: r["row"]))
    return result


def cohort_sites(report, joined, reference):
    cohort = {key for key, row in report["sites"].items() if not row["excluded_for"]}
    if len(reference) != len(cohort) or {r["facility_id"] for r in reference} != cohort:
        raise ValueError("owner comparison differs from the open California A/B population")
    selected = [r for r in joined if r["facility_id"] in cohort]
    swis = {r["facility_id"]: r["swis"] for r in selected}
    if (len(selected) != len(cohort) or swis.keys() != cohort
            or len(set(swis.values())) != len(cohort) or any(not s or "|" in s for s in swis.values())):
        raise ValueError("ambiguous SWIS membership on the owner comparison")
    if any(swis[r["facility_id"]] != r["swis"] for r in reference):
        raise ValueError("different SWIS association on the owner comparison")
    return swis


def compare(archive, sites, report, joined, stamp, as_of, reference):
    swis = cohort_sites(report, joined, reference)
    tables, sources = role_sources(archive, set(swis.values()))
    latest = max(stamp, *(r["captured_at"] for r in sources.values()),
                 max(p["captured_at"] for site in sites.values() for p in site["pages"]))
    if as_of is not None and as_of < latest:
        raise Refusal(253, 5, "incomplete ownership evidence at this cut",
                      "Use a snapshot available at the requested cut or replay the later comparison.")

    rows, additions, unresolved, broad = {}, {}, [], []
    counts, evidence = Counter(), Counter()
    for expected in sorted(reference, key=lambda r: r["facility_id"]):
        key = expected["facility_id"]
        records = {role: tables[role].get(swis[key], []) for role in ROLES}
        roles = reconcile(key, sites[key]["parent_company"], records, expected)
        historical = [role for role in ROLES if roles[role]["p02_agrees"]]
        signals = [role for role in ROLES if any(r["signals"] for r in roles[role]["candidates"])]
        counts.update(historical)
        evidence.update(signals)
        if signals:
            evidence["either"] += 1
        if historical:
            counts["either"] += 1
            if all(roles[r]["public_category_only"] for r in historical):
                broad.append(key)
        elif signals:
            additions[key] = signals
        else:
            unresolved.append(key)
        rows[key] = dict(parent_source=sites[key]["parent_source"], grade=report["sites"][key]["grade"],
                         frs_conflict=report["sites"][key]["frs_conflict"], **roles)
    reasons = Counter(reason for row in report["sites"].values() for reason in row["excluded_for"])
    return dict(cohort=len(rows), p02_agreements=dict(counts), public_category_matches=broad,
                added_roles=additions, corrected_agreements=counts["either"]+len(additions),
                unresolved=unresolved, role_sources=sources, sites=rows, direct_signals=dict(evidence),
                known_from=latest, as_of=as_of or latest, current_control_claim=False,
                excluded=report["excluded"], excluded_by_reason=reasons, unmatched=report["unmatched"],
                digest_sha256={"ca_owner_operator_check.csv": REFERENCE_SHA})
