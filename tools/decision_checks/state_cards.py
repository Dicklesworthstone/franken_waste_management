"""BD-043. Prepare the pinned Texas and California evidence that fwaste site show, set show and owner show read.

The file holds state records and role names. Keep it in a private data directory. The fwaste
binary combines the figures. This program only joins the sources, dates them and writes them down.
"""
import argparse
from fractions import Fraction
import hashlib
import io
from math import ceil, floor
from pathlib import Path
import sys

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1] / "week1_capture")]
import california as ca
import california_owners
import federal_mirror
import ghgrp
import payload
import refresh
import site_index
import swis_refresh
import texas_source as tx

FORMAT = "fwaste-cards-v1"
AS187 = "https://www.tceq.texas.gov/downloads/permitting/waste-permits/publications/as-187-25-english.pdf"
AS187_AT = "2026-11-30T23:59:59Z"  # P02 recorded the retrieval date, without a time. Use the end of that day.
FISCAL_YEAR_END = "2024-08-31"
NOTICES = {"tx": "Texas Commission on Environmental Quality MSW registry",
           "ca": "CalRecycle SWIS public facility registry"}
ROLE_URL = {role: california_owners.PREFIX + kind + "Exports?format=2"
            for role, (kind, _) in california_owners.ROLES.items()}


def outward(low, high):
    """Six decimal places, rounded away from the interval so the exact endpoints stay inside it."""
    def text(n):
        return ("-" if n < 0 else "") + f"{abs(n) // 10**6}.{abs(n) % 10**6:06d}"

    return text(floor(low * 10**6)), text(ceil(high * 10**6))


def disposed(on, observed, extrapolated):
    low, high = outward(observed[0] + extrapolated[0], observed[1] + extrapolated[1])
    return dict(on=on, lo_t=low, hi_t=high, extrapolated_t=outward(extrapolated[0], extrapolated[1])[1])


def card(grade, excluded, records=(), roles=(), waste=None):
    if (waste is None) != bool(excluded):
        raise ValueError("a comparable card needs a dated disposal total, and only a comparable card")
    return dict(grade=grade, excluded_for=sorted(set(excluded)), disposed=waste, records=list(records),
                roles=list(roles))


def record(source, name, row, amount, unit, on, limit=None, excluded=None):
    return dict(source=source, record=name, row=row, amount=amount, unit=unit, measured_on=on,
                limit=limit, excluded_for=excluded)


def exact(value):
    """The published decimal, digit for digit. Never round a state amount to make it fit."""
    scaled = Fraction(value) * 1000
    if scaled.denominator != 1 or scaled < 0:
        raise ValueError("expected a nonnegative state amount with at most three decimal places")
    return f"{scaled.numerator // 1000}.{scaled.numerator % 1000:03d}".rstrip("0").rstrip(".")


def texas(sites, programs, permits, source):
    links, unmatched = tx.join(sites, programs, permits)
    report, balances = tx.reconstruct(sites, links)
    rows = {p["permit"]: (i, p) for i, p in enumerate(permits, 2)}
    cards = {key: card(None, ["unmatched"]) for key in unmatched}
    for key, link in links.items():
        records = []
        for permit in link["permits"]:
            index, row = rows[permit]
            records.append(record(source, "permit " + permit, index, exact(row["rem_tons_st"]), "st", FISCAL_YEAR_END,
                                  excluded=None if permit in link["counted"] else "permit_type"))
        waste = None
        if key in balances:
            series = tx.union(key, sites[key])
            waste = disposed(FISCAL_YEAR_END, series["observed"], series["extrapolation"])
        cards[key] = card(link["grade"], report["sites"][key]["excluded_for"], records, waste=waste)
    return cards


def swis_record(source, row):
    day = ca.measurement_date(row["rem_cap_date"])[0] if row["rem_cap_date"] else None
    reason = ("status" if row["act_status"] not in ("Active", "Inactive", "Closing")
              else "missing_remainder" if row["rem_cap"] is None
              else "unit" if row["cap_uom"] != "Cubic Yards"
              else "missing_date" if day is None else None)
    known = row["cap_uom"] == "Cubic Yards"
    return record(source, f'{row["swis"]} {row["activity"]}', row["row"],
                  exact(row["rem_cap"]) if known and row["rem_cap"] is not None else None, "cy" if known else None, day,
                  limit=exact(row["max_permit_cap"]) if known and row["max_permit_cap"] is not None else None,
                  excluded=reason)


def california(sites, records, joined, tables, source, role_source):
    links, unmatched, _ = joined
    cards = {key: card(None, ["unmatched"]) for key in unmatched}
    for key, link in links.items():
        own = [swis_record(source, r) for r in records if r["swis"] in link["swis"]]
        roles = []
        # A registry number shared by two federal reporters cannot say which of them a role belongs to.
        if len(link["swis"]) == 1 and not link["shared"] and link["grade"] in ("A", "B"):
            roles = [dict(source=role_source[role], role=role, name=r["name"], started_on=r["started_on"], row=r["row"])
                     for role in sorted(tables) for r in tables[role].get(link["swis"][0], [])]
        waste, excluded = None, []
        try:
            public = ca.compare_site(key, sites[key], link)[0]
        except ghgrp.Refusal as error:
            excluded = ["conflicting_totals" if error.code == 531 else "incomplete_federal_history"]
        except ValueError:
            excluded = ["incomplete_state_record"]
        else:
            excluded = public["excluded_for"] + [public[k] for k in ("screen_unavailable",) if k in public]
        if not excluded:
            on, when = ca.measurement_date(link["cy"][0]["rem_cap_date"])
            observed, extrapolated, _ = ca.cumulative(key, sites[key], when)
            waste = disposed(on, (observed, observed), (extrapolated, extrapolated))
        cards[key] = card(link["grade"], excluded, own, roles, waste)
    return cards


def revise(history, known_from, batch):
    """Append a card only when it differs. An earlier card is never edited or removed."""
    for key, body in sorted(batch.items()):
        versions = history.setdefault(key, [])
        if versions and versions[-1]["known_from"] >= known_from:
            raise ValueError("captures must arrive in order")
        if not versions or {k: v for k, v in versions[-1].items() if k != "known_from"} != body:
            versions.append(dict(body, known_from=known_from))


def check_swis_times(times, received, previous):
    """No observation may predate its responses or overlap the preceding admission."""
    if (not times or times != sorted(times) or times[0][:10] != times[-1][:10]
            or (previous is not None and times[0] <= previous)
            or (received is not None and times[-1] > received)):
        raise ghgrp.Refusal(208, 3, "inconsistent SWIS observation times",
                            "Use disjoint captures in order with receipts at or after the final response.")


def swis(paths, headers, sites, *, received=None, previous=None):
    """Verify one SWIS capture and read the activity table and both role tables from those bytes."""
    warc, digest, cdx, cdx_pin = paths
    index = payload.entries(payload.verified(cdx, cdx_pin, 128 << 10), swis_refresh.NAME)
    rows = list(payload.record_members(io.BytesIO(payload.verified(warc, digest, 16 << 20)), index, index, digest,
                                       swis_refresh.NAME))
    if [r["url"] for r in rows] != swis_refresh.urls() or any(r["status"] != 200 or not r["body"] for r in rows):
        refresh.incomplete("unexpected SWIS response inventory")
    check_swis_times([r["date"] for r in rows], received, previous)
    shapes, _, records = swis_refresh.exports(rows, headers)
    by_url = {r["url"]: r for r in rows}
    joined = ca.join(sites, records)
    # Read names only for the sites in the join. Other rows of the export have damaged name cells.
    wanted = {number for link in joined[0].values() for number in link["swis"]}
    tables = {role: california_owners.read_roles(by_url[url]["body"], role, wanted) for role, url in ROLE_URL.items()}
    sources, names = {}, {}
    for name, url in [("activity", ca.URL), *ROLE_URL.items()]:
        row = by_url[url]
        names[name] = f'ca.swis.{name}@{row["date"][:10]}'
        sources[names[name]] = dict(source="ca.swis", url=url, sha256=row["sha256"], captured_at=row["date"],
                                    digest_of="response body", attribution=NOTICES["ca"])
    batch = california(sites, records, joined, tables, names["activity"], names)
    return shapes, sources, batch, max(s["captured_at"] for s in sources.values())


def check_cut(at, cut):
    if cut is not None and at > cut:
        raise ghgrp.Refusal(253, 5, "state evidence was not available at this cut",
                            f"Omit the later observation or use --as-known-at {at} or later.")


def build(args):
    mirror = None
    if args.from_mirror is not None:
        federal_mirror.check_destination(args.from_mirror, args.pages, args.out, reuse=True)
        mirror, records = federal_mirror.read_mirror(args.from_mirror, args.mirror_binary or "fwaste-mirror",
                                                    args.as_known_at, args.pages, history=False, reuse=True)
        sites, _, hh_at, _ = records
    else:
        sites, hh_at = ghgrp.read_release(args.warc or ghgrp.WARC, include_parents=True)
    history, sources = {}, {}
    as187 = "tx.as187@fy2024"
    sources[as187] = dict(source="tx.tceq", url=AS187, sha256=tx.DIGESTS[tx.STATE], captured_at=AS187_AT,
                          digest_of="P02 table parsed from this PDF", attribution=NOTICES["tx"])
    revise(history, max(hh_at, AS187_AT), texas(sites, tx.read_csv(tx.FRS), tx.read_csv(tx.STATE), as187))
    headers, found, batch, at = swis(swis_refresh.baseline(), None, sites)
    sources.update(found)
    latest = max(hh_at, at, AS187_AT)
    check_cut(latest, args.as_known_at)
    revise(history, max(hh_at, at), batch)
    for root, pin in args.swis or []:
        received, paths = refresh.pinned_files(Path(root), swis_refresh.SCOPE, pin, [swis_refresh.NAME])
        # Even a repeat filing has a receipt. Do not backdate a refresh
        # to the last changed card or the date printed on its measurement.
        check_cut(received, args.as_known_at)
        _, found, batch, _ = swis(paths[swis_refresh.NAME], headers, sites, received=received, previous=latest)
        if found.keys() & sources.keys():
            raise ghgrp.Refusal(208, 3, "two SWIS captures on one date", "Supply captures from different days.")
        sources.update(found)
        revise(history, received, batch)
        latest = received
    receipt = publish(compile_cards(history, sources, scope="bd-000", hh_sha256=ghgrp.DIGEST), args.out)
    if mirror is not None:
        # Keep the transport receipt separate. The same source observations
        # must have the same card bytes and pin, whichever way we read them.
        receipt.update(federal_mirror=mirror, state_known_from=latest)
    return receipt


def compile_cards(history, sources, *, scope, hh_sha256):
    return dict(format=FORMAT, scope=scope, tier="T3", use="internal_state_facts", hh_sha256=hh_sha256,
                states=["CA", "TX"], auf_st_per_cy=["0.40", "0.90"], sources=sources, sites=history)


def filed(version):
    """What the state said, without the release and row it was read from."""
    return ([{k: v for k, v in r.items() if k not in ("source", "row")} for r in version["records"]],
            [(r["role"], r["name"], r["started_on"]) for r in version["roles"]])


def publish(cards, path):
    raw = site_index.encode(cards)
    site_index.write_new(raw, path)
    versions = [v for site in cards["sites"].values() for v in site]
    return dict(pin="sha256:" + hashlib.sha256(raw).hexdigest(), scope=cards["scope"], sites=len(cards["sites"]),
                comparable_now=sum(not v[-1]["excluded_for"] for v in cards["sites"].values()),
                revised=sum(filed(v[0]) != filed(v[-1]) for v in cards["sites"].values()),
                known_from=max(v["known_from"] for v in versions), export_authorized=False)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    source = parser.add_mutually_exclusive_group()
    source.add_argument("--warc", type=Path, help="local BD-000 federal archive")
    source.add_argument("--from-mirror", type=Path, help="read the federal release from a BD-001 store")
    parser.add_argument("--pages", type=Path, help="new private directory or complete set of federal responses")
    parser.add_argument("--as-known-at", help="UTC cut for the mirror and every state observation")
    parser.add_argument("--mirror-binary", help="path to fwaste-mirror")
    parser.add_argument("--swis", nargs=2, action="append", metavar=("DIR", "SHA256"),
                        help="a later capture from swis_refresh.py and its manifest digest, oldest first")
    parser.add_argument("--out", type=Path, required=True, help="new file under a private data directory")
    options = parser.parse_args()
    if options.from_mirror is None:
        if any(v is not None for v in (options.pages, options.as_known_at, options.mirror_binary)):
            parser.error("--pages, --as-known-at and --mirror-binary require --from-mirror")
    elif options.pages is None or not options.as_known_at:
        parser.error("--from-mirror requires --pages and --as-known-at")
    sys.exit(ghgrp.run(lambda: build(options)))
