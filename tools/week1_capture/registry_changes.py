"""Compare E-GGRT links across two ECHO observations for the same BD-000 HH reporters."""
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


def compare(root, pin, cut, states, swis_observation=None):
    if datetime.strptime(cut, "%Y-%m-%dT%H:%M:%SZ").isoformat() + "Z" != cut:
        raise ValueError("expected a UTC timestamp to the second")
    received, _ = refresh.inputs(root, "echo", pin)
    if cut < received:
        raise payload.Refusal(253, 5, "ECHO observation not yet available", f"Retry at {received} or later.")
    if swis_observation:
        import swis_refresh
        if not states:
            raise ValueError("a SWIS observation requires local state review")
        directory, swis_pin = swis_observation
        swis_cut, _ = refresh.pinned_files(directory, swis_refresh.SCOPE, swis_pin, [swis_refresh.NAME])
        if cut < swis_cut:
            raise payload.Refusal(253, 5, "SWIS observation not yet available", f"Retry at {swis_cut} or later.")
    paths, batches, _ = refresh.checked(root, "echo", pin)
    name = "epa.echo-fetch"
    warc, digest, cdx, cdx_pin = paths[name]
    index = payload.entries(payload.verified(cdx, cdx_pin, 128 << 10), name)
    with warc.open("rb") as stream:
        download, = payload.members(stream, index, [frs.URL], digest, name)
    snap, = (r for r in batches[name] if r["url"] == frs.URL)
    sites = frs.ghgrp.read_sites(frs.ghgrp.WARC, include_parents=True)
    baseline = frs.compare(sites, frs.WARC)
    before = baseline["sites"]
    after, totals = registry(sites, download["body"])
    result = differences(sites, before, after)
    result.update(known_from=received, as_known_at=cut, capture_sha256=pin, source=frs.URL,
                  prior_sha256=baseline["digest_sha256"], warc_sha256=digest, archive_records=totals,
                  snapshot_id=snap["id"], download_sha256=snap["payload_sha256"],
                  diagnostic_only=True, relation="CandidateMatch", export_authorized=False,
                  before=baseline["comparisons"], after=dict(Counter(r["comparison"] for r in after.values())))
    if states:
        old = state_review(sites, before, cut)
        new = state_review(sites, after, cut)
        result["local_review"] = dict(before=old, after=new, newly_flagged=sorted(new.keys() - old.keys()),
                                      no_longer_flagged=sorted(old.keys() - new.keys()))
    if swis_observation:
        pairs = {k: (row["before"]["frs_id"], row["after"]["frs_id"])
                 for k, row in result["changed_ids"].items() if row["state"] == "CA"}
        # Cross both ECHO keys with both SWIS releases. Changing the registry
        # key and the activity population at once would confound the two effects.
        releases = swis_refresh.series([swis_observation], pairs=pairs)
        result.update(known_from=max(swis_cut, received), echo_known_from=received)
        result["swis_review"] = [
            dict(known_from=r["known_from"], warc_sha256=files[swis_refresh.NAME][1],
                 exact_support=r["exact_support"], export_authorized=False)
            for files, _, r in releases]
    return result


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("capture", type=Path)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-known-at", required=True)
    parser.add_argument("--state-review", action="store_true", help="also check retained TX and restricted CA inputs")
    parser.add_argument("--swis-observation", nargs=2, metavar=("DIR", "SHA256"),
                        help="also check both ECHO IDs against a later isolated SWIS capture")
    args = parser.parse_args()
    if args.swis_observation and not args.state_review:
        parser.error("--swis-observation requires --state-review")
    swis = (Path(args.swis_observation[0]), args.swis_observation[1]) if args.swis_observation else None
    sys.exit(payload.run(lambda: compare(args.capture, args.pin, args.as_known_at, args.state_review, swis)))
