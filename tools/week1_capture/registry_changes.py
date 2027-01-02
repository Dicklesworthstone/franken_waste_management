"""Compare E-GGRT links across successive ECHO observations for the same BD-000 HH reporters."""
import argparse
from collections import Counter
import csv
from datetime import datetime
import io
from pathlib import Path
import sys
import zipfile
import zlib

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import frs
import payload
import refresh


def rows(archive, member, totals):
    # The old release has exact row pins in frs.members. A later release can
    # legitimately grow. Stream to EOF, checking the CRC, header and every row.
    if archive.namelist().count(member) != 1 or not 0 < archive.getinfo(member).file_size <= 2 << 30:
        refresh.drift(f"missing, repeated or oversized {member}")
    count = 0
    with archive.open(member) as stream, io.TextIOWrapper(stream, encoding="latin-1", newline="") as text:
        for number, cells in frs.records(text, member):
            count += 1
            yield number, cells
    if not count:
        refresh.incomplete(f"empty {member}")
    totals[member] = count


def registry(sites, body):
    totals = {}
    try:
        with zipfile.ZipFile(io.BytesIO(body)) as archive:
            records = frs.reconcile(sites, rows(archive, frs.LINKS, totals),
                                    rows(archive, frs.FACILITIES, totals))
    except payload.Refusal:
        raise
    except (csv.Error, zipfile.BadZipFile, EOFError, ArithmeticError, ValueError, RuntimeError, zlib.error):
        refresh.drift("unreadable FRS download or inconsistent reporter mapping")
    if any(row["echo"]["facility_record"] is None for row in records.values()):
        refresh.incomplete("E-GGRT link without a corresponding FRS facility")
    return records, totals


def differences(sites, before, after):
    if not sites or not sites.keys() == before.keys() == after.keys():
        refresh.incomplete("reporter populations differ")
    transitions = Counter()
    changed = {}

    def citation(row):
        # The optional local review attaches restricted evidence to its own
        # copies. Keep the public comparison limited to these federal fields.
        return {key: row["echo"][key] for key in ("frs_id", "facility_record", "distance_m")}

    for key in sorted(sites):
        first, last = before[key], after[key]
        transitions[first["comparison"] + "_to_" + last["comparison"]] += 1
        # A reassignment between two non-filing IDs still matters. CSV row
        # numbers alone move on reorder and are only used as citations.
        if first["echo"]["frs_id"] != last["echo"]["frs_id"]:
            changed[key] = dict(state=sites[key]["state"], filing=first["hh"]["frs_id"],
                                before=citation(first), after=citation(last),
                                program_records=[first["program_record"], last["program_record"]])
    return dict(reporters=len(sites), transitions=dict(transitions), changed_ids=changed,
                changed_by_state=dict(Counter(row["state"] for row in changed.values())))


def state_review(sites, records, cut):
    """Reuse the restricted local P02 reader. Release only public IDs and review reasons."""
    sys.path.insert(0, str(HERE.parent / "decision_checks"))
    import site_card
    cards = {key: dict(state=site["state"], registry={s: records[key][s].copy() for s in ("hh", "echo")})
             for key, site in sites.items() if site["state"] in ("TX", "CA")}
    result = dict(sites=cards, digest_sha256={}, known_from=cut, threshold_st=None)
    site_card.compare_states(sites, result, site_card.ca.SWIS, cut)
    return {k: v["reason"] for k, v in site_card.registry_review(cards).items()}


def checked_cuts(echo, swis, cut):
    """Check every manifest before opening any historical download."""
    if datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ").isoformat() + "Z" != cut:
        raise ValueError("expected a UTC timestamp to the second")
    required = []
    for lane, observations in (("ECHO", echo), ("SWIS", swis)):
        previous = None
        for root, pin in observations:
            if lane == "ECHO":
                received, _ = refresh.inputs(root, "echo", pin)
            else:
                import swis_refresh
                received, _ = refresh.pinned_files(root, swis_refresh.SCOPE, pin, [swis_refresh.NAME])
            if previous is not None and received <= previous:
                raise payload.Refusal(208, 3, f"out-of-order {lane} observations",
                                      "Supply distinct captures in acquisition order, earliest first.")
            previous = received
        if previous:
            required.append((previous, lane))
    latest, lane = max(required)
    if cut < latest:
        raise payload.Refusal(253, 5, f"{lane} observation not yet available", f"Retry at {latest} or later.")


def read_registry(sites, paths, batches, summary, prior):
    """Recheck each WARC. Identical FRS bytes need only one full CSV join."""
    name = "epa.echo-fetch"
    warc, digest, cdx, cdx_pin = paths[name]
    snap, = (r for r in batches[name] if r["url"] == frs.URL)
    meta = dict(known_from=summary["known_from"], capture_sha256=summary["capture_sha256"],
                warc_sha256=digest, snapshot_id=snap["id"], download_sha256=snap["payload_sha256"])
    if prior is not None and prior[0]["download_sha256"] == meta["download_sha256"]:
        return dict(meta, archive_records=prior[0]["archive_records"]), prior[1]
    index = payload.entries(payload.verified(cdx, cdx_pin, 128 << 10), name)
    with warc.open("rb") as stream:
        download, = payload.members(stream, index, [frs.URL], digest, name)
    if download["sha256"] != snap["payload_sha256"]:
        raise payload.Refusal(530, 8, "the registry download differs from the snapshot",
                              "Restore the selected ECHO archive and index together.")
    records, totals = registry(sites, download["body"])
    return dict(meta, archive_records=totals), records


def review_delta(old, new):
    return dict(before=old, after=new, newly_flagged=sorted(new.keys() - old.keys()),
                no_longer_flagged=sorted(old.keys() - new.keys()))


def compare_releases(sites, baseline, observations, cut, states):
    """Keep the first-to-last comparison and the changes between consecutive observations."""
    before = previous = baseline["sites"]
    old = prior_review = state_review(sites, before, cut) if states else None
    previous_cut = baseline["captured_at"]
    steps, seen = [], Counter()
    for meta, records in observations:
        step = differences(sites, previous, records)
        seen.update(step["changed_ids"].keys())
        step.update(meta, previous_known_from=previous_cut)
        if states:
            review = prior_review if records is previous else state_review(sites, records, cut)
            step["local_review"] = review_delta(prior_review, review)
            prior_review = review
        steps.append(step)
        previous, previous_cut = records, meta["known_from"]
    if not steps:
        refresh.incomplete("missing ECHO observation")
    result = differences(sites, before, previous)
    result.update(meta, as_known_at=cut, source=frs.URL, prior_sha256=baseline["digest_sha256"],
                  diagnostic_only=True, relation="CandidateMatch", export_authorized=False,
                  before=baseline["comparisons"], after=dict(Counter(r["comparison"] for r in previous.values())))
    if states:
        result["local_review"] = review_delta(old, prior_review)
    if len(steps) > 1:
        result["history"] = dict(steps=steps, reporters_changed=len(seen),
                                 changed_again=sorted(k for k, n in seen.items() if n > 1),
                                 returned_to_baseline=sorted(seen.keys() - result["changed_ids"].keys()))
    return result


def compare_support(result, observations):
    import swis_refresh
    # Cross each observed pair with each separate SWIS release. Use a
    # step number internally so a second change cannot erase the first.
    reports = [result, *result.get("history", {}).get("steps", [])]
    pairs = {(i, key): (row["before"]["frs_id"], row["after"]["frs_id"])
             for i, report in enumerate(reports) for key, row in report["changed_ids"].items()
             if row["state"] == "CA"}
    releases = swis_refresh.series(observations, pairs=pairs)
    result["swis_review"] = []
    for files, _, summary in releases:
        received = summary["known_from"]
        support = [{} for _ in reports]
        for (i, key), value in summary["exact_support"].items():
            support[i][key] = value
        row = dict(known_from=received, warc_sha256=files[swis_refresh.NAME][1],
                   exact_support=support[0], export_authorized=False)
        if len(reports) > 1:
            # A later state release cannot be attributed to an earlier federal cut.
            row["steps"] = [dict(echo_known_from=step["known_from"],
                                 known_from=max(received, step["known_from"]), exact_support=matches)
                            for step, matches in zip(reports[1:], support[1:], strict=True)]
        result["swis_review"].append(row)
    result.update(echo_known_from=result["known_from"],
                  known_from=max(result["known_from"], releases[-1][2]["known_from"]))


def registry_releases(sites, echo):
    """Read each complete population before a caller selects individual reporters."""
    prior = None
    for paths, batches, summary in refresh.ordered_observations("echo", echo):
        prior = read_registry(sites, paths, batches, summary, prior)
        yield prior


def compare(root, pin, cut, states, swis_observation=None, *, prior_echo=(), prior_swis=()):
    if (prior_swis or swis_observation) and not states:
        raise ValueError("a SWIS observation requires local state review")
    echo = [*prior_echo, (root, pin)]
    swis = list(prior_swis)
    if swis_observation:
        swis.append(swis_observation)
    checked_cuts(echo, swis, cut)
    sites = frs.ghgrp.read_sites(frs.ghgrp.WARC, include_parents=True)
    baseline = frs.compare(sites, frs.WARC)

    result = compare_releases(sites, baseline, registry_releases(sites, echo), cut, states)
    if swis:
        compare_support(result, swis)
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("capture", type=Path)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-known-at", required=True)
    parser.add_argument("--state-review", action="store_true", help="also check retained TX and restricted CA inputs")
    parser.add_argument("--prior-echo", nargs=2, metavar=("DIR", "SHA256"), action="append", default=[],
                        help="earlier ECHO observation, repeat in acquisition order")
    parser.add_argument("--swis-observation", nargs=2, metavar=("DIR", "SHA256"), action="append", default=[],
                        help="also check the registry keys against SWIS, repeat in acquisition order")
    args = parser.parse_args()
    if args.swis_observation and not args.state_review:
        parser.error("--swis-observation requires --state-review")
    swis = [(Path(root), pin) for root, pin in args.swis_observation]
    echo = [(Path(root), pin) for root, pin in args.prior_echo]
    sys.exit(payload.run(lambda: compare(args.capture, args.pin, args.as_known_at, args.state_review,
                                         swis[-1] if swis else None, prior_echo=echo, prior_swis=swis[:-1])))
