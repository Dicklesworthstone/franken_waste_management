"""Recompute one offline diagnostic. Never promotes an F3 claim or an offer."""
import argparse
import hashlib
import json
import re
import sys
from datetime import datetime
from functools import partial
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import annual
import bootstrap
import california
import contradictions
import e124
import f3
import measurement
import national
import portfolio
import portfolio_review
import queue_review
import site_card
import texas
import texas_review
import texas_source
import transfer
from federal_mirror import FilingStore

QUARANTINE = {"kind": "cmd", "argv": ["fwaste-verify", "bundle"],
              "why": "Quarantine the run and check the original bundle."}


def mismatch(name, digest):
    print(json.dumps({"case": name, "observed_sha256": digest,
                      "refusals": [{"code": "FWASTE-REF-530"}],
                      "next_actions": [QUARANTINE]}))
    return 8


def incomplete_measurement(reason, result=None):
    """A pin verifies a complete comparison. An unavailable search has no such digest."""
    action = ("Keep the quote. Check that the scenario fits within 1,024 joint states and "
              "1,024 report cells. For a timeout, retry the same inputs with the full 100 ms budget."
              if result is not None else "Rerun the measurement example when resources permit.")
    event = {"case": "measurement", "diagnostic_only": True,
             "refusals": [{"code": "FWASTE-REF-531", "why": reason}],
             "next_actions": [{"kind": "human", "argv": [], "why": action}]}
    if result is not None:
        event["result"] = result
    print(json.dumps(event, sort_keys=True))
    return 8


class ReviewMismatch(ValueError):
    pass


def review(report, *, reviews=None, stress_pct=0, method="optimal", seconds=0.1, proposed=()):
    raw = texas.SOURCE.read_bytes()
    observed = hashlib.sha256(raw).hexdigest()
    if observed != texas.DIGEST:
        raise texas.SourceMismatch(observed)
    try:
        return texas_review.verify(report, raw, texas.DIGEST, reviews=reviews,
                                   stress_pct=stress_pct, method=method, seconds=seconds, proposed=proposed)
    except ValueError as exc:
        raise ReviewMismatch(str(exc)) from exc


def incomplete_review(name, result, reason):
    """Keep the verified queue or site audit. A digest cannot certify a missing choice."""
    action = "Keep the source checks. Retry with the full 100 ms review limit."
    if name == "contradictions":
        action = ("Keep the ranking. Reopen it with --queue and --report, a common cost for all optional "
                  "reviews and the full 100 ms limit, or omit the optional review and its pin.")
    print(json.dumps({"case": name, "diagnostic_only": True, "result": result,
                      "refusals": [{"code": "FWASTE-REF-531", "why": "Incomplete Texas review. " + reason}],
                      "next_actions": [{"kind": "human", "argv": [], "why": action}]}, sort_keys=True))
    return 8


def payload(name, result, *, point=False):
    event = {"case": name, "diagnostic_only": True, "result": result}
    if point:
        event["refusals"] = [{"code": "FWASTE-REF-230", "why": "no single site value is justified"}]
        event["next_actions"] = [{"kind": "human", "argv": [],
                                  "why": "Omit --point and compare the dated source members."}]
    return json.dumps(event, sort_keys=True)


def checked_bootstrap(expected, *, wire):
    """Pin the original diagnostic bytes, with or without an envelope."""
    report = dict(case="bootstrap", diagnostic_only=True)
    try:
        law = bootstrap.challenge()
    except (TimeoutError, ArithmeticError, ValueError) as exc:
        # A budget stop has no mass or digest to compare.
        action = dict(kind="human", argv=[], why="Keep the 200 draws. Check the original rankings and "
                      "repeat the diagnostic within the five-second and 25,000-state limits.")
        code, cause = "FWASTE-REF-531", str(exc)
        if not wire:
            print(json.dumps(dict(report, unavailable=cause, refusals=[dict(code=code, why=cause)],
                                  next_actions=[action]), sort_keys=True))
            return 8
    else:
        output = payload("bootstrap", law)
        observed = hashlib.sha256((output + "\n").encode()).hexdigest()
        if not wire:
            if observed != expected:
                return mismatch("bootstrap", observed)
            print(output)
            return 0
        report["observed_sha256"] = observed
        if observed == expected:
            report["result"] = law
            code = None
        else:
            code, cause, action = "FWASTE-REF-530", "bootstrap digest mismatch", QUARANTINE

    status = 8 if code else 0
    refusal = [dict(code=code, exit=status, cause=cause, evidence=[], next=action,
                    retry="after_input_change")] if code else []
    reply = dict(fmt="FMT-ENV-1", verb="reference.bootstrap", ok=status == 0, exit=status,
                 world="sim", as_of="2026-12-02T00:00:00Z", determinism="bitwise",
                 principal=None, mandate=None, plan_digest=None, receipts=[],
                 result=dict(kind="report", **report), refusals=refusal,
                 next_actions=[action] if code else [], no_claim=dict.fromkeys(e124.FLAGS, False))
    print(json.dumps(reply, sort_keys=True, separators=(",", ":")))
    return status


def emit(name, result, *, point=False, expected=None):
    if expected is not None:
        if name == "f3" and "unavailable" in result.get("exact_diagnostic", {}):
            # A reproducible notice cannot stand in for the requested calculation.
            reason = result["exact_diagnostic"]["unavailable"]
            action = ("Keep the registered 200-draw decision. To check it separately, omit --exact-tail "
                      "and use the digest for that report. Retry a timeout with the original limits.")
            print(json.dumps({"case": name, "diagnostic_only": True, "result": result,
                              "refusals": [{"code": "FWASTE-REF-531", "why": "No exact tail. " + reason}],
                              "next_actions": [{"kind": "human", "argv": [], "why": action}]}, sort_keys=True))
            return 8
        if name == "texas-source" and "review_unavailable" in result:
            return incomplete_review(name, result, result["review_unavailable"])
        if name == "contradictions" and "unavailable" in result.get("texas_review", {}):
            return incomplete_review(name, result, result["texas_review"]["unavailable"])
    output = payload(name, result, point=point)
    if expected is not None:
        digest = hashlib.sha256((output + "\n").encode()).hexdigest()
        if expected != digest:
            return mismatch(name, digest)
    print(output)
    return 3 if point else 0


def read_input(path, limit):
    if path == Path("-"):
        return sys.stdin.buffer.read(limit + 1)
    with path.open("rb") as saved:
        return saved.read(limit + 1)


def transfer_report(path, cut, expected):
    def refused(code, message, **fields):
        return json.dumps({"case": "transfer", "diagnostic_only": True, "result": None,
                           **fields,
                           "refusals": [{"code": f"FWASTE-REF-{code}"}],
                           "next_actions": [{"kind": "human", "argv": [], "why": message}]}, sort_keys=True)

    try:
        saved = read_input(path, transfer.LIMIT)
        output = payload("transfer", transfer.replay(saved, as_of=cut or transfer.START))
        status = 0
    except OSError:
        print(refused(253, "Supply a readable transfer.json from the station example."))
        return 5
    except transfer.Mismatch as exc:
        print(refused(531, f"{exc}. Save the station inputs and answer together and check the time."))
        return 8
    except transfer.Intake as exc:
        output = refused(845, str(exc), saved_sha256=hashlib.sha256(saved).hexdigest())
        status = 7
    if expected is not None and hashlib.sha256((output + "\n").encode()).hexdigest() != expected:
        print(refused(530, "Keep the original transfer file and compare it with the pinned replay."))
        return 8
    print(output)
    return status


def main():
    diagnostics = {"bootstrap": bootstrap.challenge, "measurement": measurement.challenge}
    parser = argparse.ArgumentParser(description=__doc__)
    california_cases = ("california-source", "california-owners", "california-basis")
    parser.add_argument("case", choices=[*diagnostics, "f3", "texas", "texas-review", "texas-source",
                                         *california_cases, "site", "national", "contradictions", "transfer"])
    selector = parser.add_mutually_exclusive_group()
    selector.add_argument("--facility-id", action="append", help="seven-digit EPA ID, repeat for several sites")
    selector.add_argument("--lmop-id", help="look up a national LMOP landfill ID and any linked reporters")
    selector.add_argument("--near", nargs=3, metavar=("LAT", "LON", "METERS"),
                          help="national search around decimal degrees, inclusive whole-meter radius")
    selector.add_argument("--name", help="substring of the EPA facility name (national also searches LMOP)")
    selector.add_argument("--all-sites", action="store_true", help="include all national site details")
    parser.add_argument("--state", help="two-letter postal code (site supports TX and CA)")
    parser.add_argument("--history", action="store_true",
                        help="show each selected national reporter's annual totals and original source rows")
    parser.add_argument("--compare-states", action="store_true",
                        help="include local TX and CA evidence for selected national reporters")
    parser.add_argument("--threshold-st", help="test a historical remainder against this many whole short tons")
    parser.add_argument("--point", action="store_true", help="request a single value for the site (refused)")
    parser.add_argument("--warc", type=Path, help="local BD-000 EPA rows archive")
    parser.add_argument("--lmop-warc", type=Path, help="local BD-000 LMOP archive for national")
    parser.add_argument("--stage", type=Path, help="check national inputs against a standalone T1 CAS stage")
    parser.add_argument("--from-mirror", type=Path, help="read national HH and LMOP from a BD-001 store at --as-of")
    parser.add_argument("--hh-store", type=Path,
                        help="read just the 97 HH pages from a BD-001 store for a state or contradiction check")
    parser.add_argument("--pages", type=Path, help="new private directory or complete recovered response set")
    parser.add_argument("--swis-warc", type=Path, help="local BD-000 California SWIS archive")
    registry = parser.add_mutually_exclusive_group()
    registry.add_argument("--check-frs", dest="echo", action="store_const", const=site_card.frs.WARC,
                          help="compare site registry IDs with the local EPA ECHO release")
    registry.add_argument("--echo-warc", dest="echo", type=Path,
                          help="compare registry IDs using another local copy of the pinned ECHO archive")
    registry.add_argument("--frs-pages", type=Path,
                          help="compare registry IDs from the mirror in a separate private response directory")
    parser.add_argument("--echo-observation", nargs=2, metavar=("DIR", "SHA256"), action="append", default=[],
                        help="site only, compare a later ECHO capture at --as-of, repeat in acquisition order")
    parser.add_argument("--as-of", help="capture cut in UTC, YYYY-MM-DDTHH:MM:SSZ")
    parser.add_argument("--report", type=Path, help="stored measurement, transfer, Texas, twin-tasks or twin-f3-eval output, or -")
    parser.add_argument("--markets", type=Path, help="original twin-f3-eval market roster, or - for stdin")
    parser.add_argument("--exact-tail", action="store_true", help="compare the separate exact F3 law when supported")
    task_input = parser.add_mutually_exclusive_group()
    task_input.add_argument("--queue", type=Path, help="original twin-tasks queue for contradictions")
    task_input.add_argument("--scenario", type=Path, help="assumptions for every P02 finding plus other tasks")
    parser.add_argument("--rank-in", type=Path, help="run the native mirror in a new private directory")
    parser.add_argument("--mirror-binary", help="fwaste-mirror executable for a native ranking or restored read")
    parser.add_argument("--texas-report", type=Path, help="check saved Texas choices beside the ranked queue")
    parser.add_argument("--review-costs", type=Path, help="optional Texas review costs in USD by facility ID")
    parser.add_argument("--review-ms", type=int, help="lower the search limit per width to 0–100 ms")
    parser.add_argument("--reviews", type=int, choices=(1, 2, 3),
                        help="show sites and pairs for this many additional equal-cost Texas reviews")
    parser.add_argument("--compare-site", action="append", default=[], metavar="ID",
                        help="compare your optional Texas sites with the same number from --method (repeat up to 3)")
    parser.add_argument("--stress-pct", type=int, choices=texas_review.WIDTHS,
                        help="widen both Texas balances by this percentage (default 0)")
    parser.add_argument("--method", choices=texas_review.METHODS,
                        help="which Texas selection to explain (default optimal)")
    parser.add_argument("--profile", type=Path, help="measurement on a quote special profile, or - for stdin")
    parser.add_argument("--quote", type=Path, help="compare a saved quote special envelope, or - for stdin")
    parser.add_argument("--annual-cy", help="check annual timing at this usual placed volume in cy/year")
    parser.add_argument("--lifetime-task", help="price or check one acceptance task against the profile and quote")
    parser.add_argument("--reading-years", type=int, help="reported remaining life in whole years")
    parser.add_argument("--error-years", type=int, choices=range(7), help="maximum absolute error of the reading")
    parser.add_argument("--measurements", type=Path, help="compare a dated measurement scenario before any reading")
    parser.add_argument("--measurement-ms", type=int, help="lower the joint measurement search limit to 0–100 ms")
    parser.add_argument("--observed", action="append", default=[], metavar="ID=INTEGER",
                        help="condition a verified measurement report on one or two readings")
    parser.add_argument("--expected-sha256", help="compare a stored diagnostic by content digest")
    parser.add_argument("--wire", action="store_true",
                        help="wrap a pinned bootstrap diagnostic in an FMT-ENV-1 simulation reply")
    args = parser.parse_args()
    name = args.case
    if args.wire and (name != "bootstrap" or args.expected_sha256 is None):
        parser.error("--wire requires bootstrap and --expected-sha256")
    if args.near:
        if name != "national":
            parser.error("--near requires national")
        try:
            args.near = national.radius_query(*args.near)
        except ValueError as exc:
            parser.error(str(exc))
    if name != "national" and (args.stage is not None or args.lmop_warc is not None or args.all_sites
                               or args.lmop_id is not None):
        parser.error("--stage, --lmop-warc, --lmop-id and --all-sites require national")
    if args.hh_store is not None:
        if name not in ("texas-source", *california_cases, "site", "contradictions"):
            parser.error("--hh-store requires a state source, site or contradictions check")
        if args.warc or args.from_mirror or not (args.pages and args.as_of):
            parser.error("use --hh-store STORE --pages DIR --as-of UTC without --warc or --from-mirror")
        if args.frs_pages is not None and name != "site":
            parser.error("--hh-store with --frs-pages requires site")
    elif args.from_mirror is not None or args.pages is not None or args.frs_pages is not None:
        if name != "national" or not (args.from_mirror and args.pages and args.as_of):
            parser.error("use national --from-mirror STORE --pages DIR --as-of UTC together")
        if args.warc or args.lmop_warc or args.stage:
            parser.error("--from-mirror cannot be combined with --warc, --lmop-warc or --stage")
    if args.echo_observation and (name != "site" or not args.as_of or not (args.echo or args.frs_pages)):
        parser.error("--echo-observation requires site, --as-of and --check-frs, --echo-warc or --frs-pages")
    if args.lmop_id is not None and not re.fullmatch("[0-9]+", args.lmop_id):
        parser.error("expected a numeric LMOP landfill ID")
    if (args.compare_states or args.history) and (name != "national" or not any(
            (args.all_sites, args.name, args.near, args.lmop_id, args.facility_id, args.state))):
        parser.error("--history and --compare-states require national and a selection or --all-sites")
    if name != "site" and not args.compare_states and args.threshold_st is not None:
        parser.error("--threshold-st requires site or national --compare-states")
    if name in ("site", "national"):
        if args.state is not None:
            if args.all_sites or not re.fullmatch("[A-Z]{2}", args.state):
                parser.error("expected a two-letter --state without --all-sites")
            if name == "site" and args.state not in ("TX", "CA"):
                parser.error("site supports TX and CA, use national for other states")
        if args.name is not None and not 1 <= len(args.name.strip()) <= 200:
            parser.error("expected a nonblank --name of at most 200 characters")
        if args.facility_id:
            if (len(args.facility_id) != len(set(args.facility_id))
                    or any(not re.fullmatch("[0-9]{7}", key) for key in args.facility_id)):
                parser.error("expected distinct seven-digit EPA facility IDs")
        elif name == "site" and args.name is None and args.state is None:
            parser.error("select sites by --facility-id, --name or --state")
        if args.threshold_st is not None and not re.fullmatch("[1-9][0-9]{0,11}", args.threshold_st):
            parser.error("expected a positive whole --threshold-st of at most 12 digits")
    elif args.point or any(x is not None for x in (args.facility_id, args.name, args.state, args.echo)):
        parser.error("facility selection, registry comparison and --point require site or national")
    if args.warc is not None and name not in ("texas-source", *california_cases, "site", "national", "contradictions"):
        parser.error("--warc requires a source comparison")
    if args.swis_warc is not None and ((name not in (*california_cases, "site") and not args.compare_states)
                                       or args.state not in (None, "CA")):
        parser.error("--swis-warc requires a California source comparison")
    if args.annual_cy is not None and (name != "measurement" or not args.profile or not args.quote or not args.as_of
                                       or args.measurements is not None or args.reading_years is not None):
        parser.error("use measurement --annual-cy CY with --profile, --quote and --as-of, without readings")
    if args.as_of is not None:
        if (not args.hh_store and name not in ("california-owners", "california-basis", "site", "national", "transfer")
                and args.annual_cy is None):
            parser.error("--as-of requires california-owners, california-basis, site, national, transfer, --annual-cy or --hh-store")
        try:
            if datetime.strptime(args.as_of, "%Y-%m-%dT%H:%M:%SZ").isoformat() + "Z" != args.as_of:
                raise ValueError
        except ValueError:
            parser.error("expected --as-of in UTC to the second, YYYY-MM-DDTHH:MM:SSZ")
    proposed = sorted(args.compare_site)
    if proposed:
        if name not in ("texas-review", "texas-source", "contradictions"):
            parser.error("--compare-site requires texas-review, texas-source or a ranked contradictions queue")
        if (len(proposed) > 3 or len(set(proposed)) != len(proposed)
                or not all(re.fullmatch("[0-9]{7}", key) for key in proposed)):
            parser.error("supply one to three distinct seven-digit IDs with --compare-site")
        if args.reviews is not None and args.reviews != len(proposed):
            parser.error("--reviews must equal the number of --compare-site IDs")
        args.reviews = len(proposed)
    queued = name == "contradictions" and args.reviews is not None
    if (args.texas_report is not None or args.review_costs is not None) and not queued:
        parser.error("--texas-report and --review-costs require contradictions --reviews")
    if (args.review_ms is not None and not queued and name not in ("texas", "texas-review")
            and not (name == "texas-source" and args.reviews is not None)):
        parser.error("--review-ms requires a Texas comparison or review")
    if args.review_ms is not None and not 0 <= args.review_ms <= 100:
        parser.error("--review-ms must be between 0 and 100")
    review_ms = 100 if args.review_ms is None else args.review_ms
    if name == "f3":
        if args.markets is None or args.report is None or args.queue is not None:
            parser.error("f3 requires --markets FILE and --report FILE without a task queue")
    elif args.markets is not None or args.exact_tail:
        parser.error("--markets and --exact-tail require f3")
    if args.rank_in is not None:
        if (name != "contradictions" or args.report is not None or not (args.queue or args.scenario)):
            parser.error("--rank-in requires contradictions with --queue or --scenario and no --report")
    elif args.scenario is not None:
        parser.error("--scenario requires --rank-in")
    elif args.mirror_binary is not None and not (args.from_mirror or args.hh_store):
        parser.error("--mirror-binary requires --rank-in, --from-mirror or --hh-store")
    if name == "contradictions":
        if args.rank_in is None and (args.report is None) != (args.queue is None):
            parser.error("supply --queue and --report together to check a ranked mirror response")
        if args.reviews is not None and not (args.rank_in or args.report):
            parser.error("contradictions --reviews requires a complete queue and ranking")
    elif args.queue is not None:
        parser.error("--queue requires contradictions")
    elif name == "measurement" and args.report is not None:
        if args.measurements is None:
            parser.error("measurement --report requires --profile and --measurements")
    elif (name in ("texas-review", "f3", "transfer")) != (args.report is not None):
        parser.error("use --report FILE with texas-review, f3, transfer, contradictions or measurement")
    if args.observed and (name != "measurement" or args.report is None):
        parser.error("--observed requires a saved measurement --report")
    if args.reviews is not None and name not in ("texas-review", "texas-source", "contradictions"):
        parser.error("--reviews requires texas-review, texas-source or a ranked contradictions queue")
    if args.reviews is None and (args.method is not None or args.stress_pct is not None):
        parser.error("--method and --stress-pct require --reviews")
    if args.lifetime_task is not None:
        if (name != "contradictions" or not (args.queue or args.scenario) or not args.lifetime_task.strip()
                or not args.profile or not args.quote or args.error_years is None
                or args.reading_years is not None or args.measurements is not None):
            parser.error("--lifetime-task needs a contradictions queue, --profile, --quote and --error-years only")
    elif args.profile is not None and name != "measurement":
        parser.error("--profile requires measurement or contradictions --lifetime-task")
    elif (args.reading_years is None) != (args.error_years is None) or (
            args.reading_years is not None and args.profile is None):
        parser.error("use --reading-years and --error-years together with a measurement --profile")
    if args.measurements is not None and (args.profile is None or args.reading_years is not None):
        parser.error("--measurements requires a profile without an observed reading")
    if args.measurement_ms is not None and (args.measurements is None or not 0 <= args.measurement_ms <= 100):
        parser.error("--measurement-ms requires --measurements and a limit between 0 and 100")
    if args.quote is not None and args.profile is None:
        parser.error("--quote requires --profile FILE")
    if (args.profile, args.quote, args.measurements, args.queue, args.report, args.scenario, args.markets,
            args.texas_report, args.review_costs).count(Path("-")) > 1:
        parser.error("only one input may come from stdin")
    if name == "transfer":
        return transfer_report(args.report, args.as_of, args.expected_sha256)
    if name == "bootstrap" and args.expected_sha256 is not None:
        return checked_bootstrap(args.expected_sha256, wire=args.wire)
    filings = args.warc or california.EPA
    if args.hh_store is not None:
        filings = FilingStore(args.hh_store, args.pages, args.mirror_binary or "fwaste-mirror", args.as_of)
    try:
        if proposed:
            # Validate before --rank-in or a mirror export can create any files.
            balances = texas.read_pinned()
            for key in proposed:
                if key not in balances:
                    parser.error(f"{key} is outside the open A/B Texas cohort with unshared permits")
                if balances[key][1] < 0:
                    parser.error(f"{key} is already mandatory. Choose a different optional --compare-site")
        if name == "f3":
            try:
                result = f3.check(read_input(args.markets, f3.wire.LIMIT), read_input(args.report, f3.wire.LIMIT),
                                  exact=args.exact_tail)
            except OSError as exc:
                raise texas_source.ghgrp.Refusal(253, 5, "unreadable F3 inputs",
                                                 "Supply readable markets and a complete mirror report.") from exc
        elif name == "texas":
            result = texas.comparison(texas.SOURCE.read_bytes(), seconds=review_ms / 1000)
        elif name == "texas-review":
            report = read_input(args.report, texas_review.REPORT_LIMIT)
            result = review(report, reviews=args.reviews, stress_pct=args.stress_pct or 0,
                            method=args.method or "optimal", seconds=review_ms / 1000, proposed=proposed)
        elif name == "contradictions":
            ranking = companion = price = None
            try:
                queue = read_input(args.queue, contradictions.LIMIT) if args.queue else None
                report = read_input(args.report, contradictions.LIMIT) if args.report else None
                scenario = read_input(args.scenario, contradictions.LIMIT) if args.scenario else None
                if args.lifetime_task:
                    price = queue_review.lifetime_measurement(read_input(args.profile, e124.LIMIT),
                                                              read_input(args.quote, e124.LIMIT),
                                                              args.lifetime_task, args.error_years,
                                                              queue=queue, scenario=scenario, cut=args.as_of)
                if args.rank_in:
                    ranking = partial(queue_review.rank, directory=args.rank_in, scenario=scenario,
                                      binary=args.mirror_binary or "fwaste-mirror", measurement=price)
                if args.reviews:
                    limit = texas_review.REPORT_LIMIT
                    companion = partial(queue_review.annotate, reviews=args.reviews,
                                        stress_pct=args.stress_pct or 0, method=args.method or "optimal",
                                        milliseconds=review_ms, proposed=proposed,
                                        costs=read_input(args.review_costs, limit) if args.review_costs else None,
                                        saved=read_input(args.texas_report, limit) if args.texas_report else None)
            except OSError as exc:
                raise texas_source.ghgrp.Refusal(253, 5, "unreadable queue or review input",
                                                 "Supply readable copies of the requested inputs.") from exc
            result = contradictions.challenge(filings, queue, report, ranking=ranking,
                                              review=companion, rank_in=args.rank_in)
            if price is not None:
                result["lifetime_measurement"] = price
        elif name == "national":
            state_check = None
            if args.compare_states:
                threshold = int(args.threshold_st) if args.threshold_st else None
                state_check = national.StateCheck(args.swis_warc or california.SWIS, threshold)
            mirror = None
            if args.from_mirror:
                mirror = national.Mirror(args.from_mirror, args.pages, args.mirror_binary or "fwaste-mirror",
                                         args.frs_pages)
            result = national.challenge(args.warc, args.lmop_warc, mirror=mirror,
                                        ids=args.facility_id, name=args.name, state=args.state, as_of=args.as_of,
                                        stage=args.stage, all_sites=args.all_sites, echo=args.echo,
                                        lmop_id=args.lmop_id, near=args.near, state_check=state_check,
                                        history=args.history)
        elif name == "site":
            result = site_card.challenge(filings, args.swis_warc or california.SWIS,
                                         ids=args.facility_id, name=args.name, state=args.state,
                                         as_of=args.as_of, threshold=int(args.threshold_st) if args.threshold_st else None,
                                         echo=args.echo, frs_pages=args.frs_pages,
                                         observations=[(Path(d), pin) for d, pin in args.echo_observation])
        elif name in california_cases:
            result = california.challenge(filings, args.swis_warc or california.SWIS,
                                          owners=name == "california-owners", basis=name == "california-basis",
                                          as_of=args.as_of)
        elif name == "texas-source":
            result = texas_source.challenge(filings, reviews=args.reviews,
                                            stress_pct=args.stress_pct or 0, method=args.method or "optimal",
                                            seconds=review_ms / 1000, proposed=proposed)
        elif args.profile is not None:
            profile = read_input(args.profile, e124.LIMIT)
            limit = annual.ANSWER_LIMIT if args.annual_cy is not None else e124.LIMIT
            quote = read_input(args.quote, limit) if args.quote else None
            if args.annual_cy is not None:
                result = annual.verify(profile, quote, args.annual_cy, args.as_of)
            elif args.measurements is not None:
                limit = 100 if args.measurement_ms is None else args.measurement_ms
                instruments = read_input(args.measurements, e124.LIMIT)
                if args.report is not None:
                    report = read_input(args.report, portfolio_review.REPORT_LIMIT)
                    result = portfolio_review.verify(profile, instruments, report, quote,
                                                     observed=args.observed, seconds=limit / 1000)
                    unavailable = result["measurement_review"].get("unavailable")
                else:
                    result = portfolio.analyze(profile, instruments, quote, seconds=limit / 1000)
                    unavailable = result["measurements"].get("unavailable")
                    if not unavailable and args.expected_sha256 is not None:
                        # A pinned result must also agree with a reverse reconstruction
                        # of the reports. Never retry or replace a withdrawn search.
                        saved = (payload(name, result) + "\n").encode()
                        reviewed = portfolio_review.verify(profile, instruments, saved, quote,
                                                           seconds=limit / 1000)
                        if "unavailable" in reviewed["measurement_review"]:
                            return incomplete_measurement(reviewed["measurement_review"]["unavailable"], reviewed)
                if unavailable and (args.report is not None or args.expected_sha256 is not None):
                    return incomplete_measurement(unavailable, result)
            else:
                result = e124.analyze(profile, quote, reading=args.reading_years, error=args.error_years)
        else:
            result = diagnostics[name]()
        if name == "texas":
            review(payload(name, result).encode(), seconds=review_ms / 1000)
        return emit(name, result, point=args.point, expected=args.expected_sha256)
    except texas_source.ghgrp.Refusal as exc:
        print(json.dumps({"case": name, "refusals": [{"code": f"FWASTE-REF-{exc.code}", "why": str(exc)}],
                          "next_actions": [{"kind": "human", "argv": [], "why": exc.remedy}]}))
        return exc.status
    except texas.SourceMismatch as exc:
        return mismatch(name, exc.observed)
    except FileNotFoundError:
        why = "check the profile, quote and measurement paths" if args.profile else "restore the pinned input and retry"
        print(json.dumps({"case": name, "unavailable": why}))
        return 5
    except TimeoutError as exc:
        if name == "measurement" and args.expected_sha256 is not None:
            return incomplete_measurement(str(exc))
        event = {"case": name, "unavailable": str(exc)}
        if name in ("texas", "texas-review"):
            event["next_actions"] = [{"kind": "human", "argv": [],
                                      "why": "Keep the existing queue. Retry the same cut with the default "
                                             "100 ms limit when resources permit."}]
            # A requested digest makes this a verification, even if no result was available to hash.
            if args.expected_sha256 is not None:
                event["refusals"] = [{"code": "FWASTE-REF-531", "why": "Incomplete pinned Texas replay."}]
                print(json.dumps(event))
                return 8
        print(json.dumps(event))
        return 4
    except portfolio_review.Conflict as exc:
        print(json.dumps({"case": name, "diagnostic_only": True, "observed": exc.observed,
                          "possible": exc.possible, "refusals": [{"code": "FWASTE-REF-904", "why": str(exc)}],
                          "next_actions": [{"kind": "human", "argv": [],
                                            "why": "Reconcile the readings with the dated scenario before repricing."}]}))
        return 4
    except e124.ConflictingLife as exc:
        print(json.dumps({"case": name, "profile_years": exc.profile, "reported_years": exc.observation,
                          "refusals": [{"code": "FWASTE-REF-904", "why": str(exc)}],
                          "next_actions": [{"kind": "human", "argv": [],
                                            "why": "Reconcile the profile and reading before repricing."}]}))
        return 4
    except e124.Rule as exc:
        print(json.dumps({"case": name, "refusals": [{"code": exc.code}],
                          "next_actions": [{"kind": "human", "argv": [], "why": str(exc)}]}))
        return 3
    except e124.QuoteMismatch as exc:
        if args.annual_cy is not None:
            action = ("Keep both originals. Rerun fwaste quote special with the same --profile, --annual-cy "
                      "and --as-of. Check the new successful --quote against those inputs.")
        elif args.quote is not None:
            action = ("Keep the originals. Run fwaste quote special --plan with the original --profile and "
                      "--as-of time. Repeat the comparison with the new --quote.")
        else:
            action = "Recompute the comparison with the original profile and measurement scenario before reviewing it."
        print(json.dumps({"case": name, "unavailable": str(exc),
                          "refusals": [{"code": "FWASTE-REF-531"}],
                          "next_actions": [{"kind": "human", "argv": [], "why": action}]}))
        return 8
    except ReviewMismatch as exc:
        print(json.dumps({"case": name, "unavailable": str(exc),
                          "refusals": [{"code": "FWASTE-REF-531"}],
                          "next_actions": [{"kind": "cmd", "argv": ["fwaste", "replay", "diff"],
                                            "why": "Compare the saved output with a fresh replay."}]}))
        return 8
    except ValueError as exc:
        if args.profile is not None:
            parser.error(str(exc))
        print(json.dumps({"case": name, "unavailable": str(exc)}))
        return 8
    except (ArithmeticError, OSError) as exc:
        print(json.dumps({"case": name, "unavailable": str(exc)}))
        return 8


if __name__ == "__main__":
    sys.exit(main())
