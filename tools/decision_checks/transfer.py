"""Reprice the site's twenty-truck example from transfer.json (KA-26..29).

Keep the observed ordering of the synthetic arrivals. Compare the same
unloads to the grouped counts, to extra bays and to even three-minute
spacing. No measured demand, station design, dispatch or cash saving.
"""
from fractions import Fraction as Q
from hashlib import sha256
import json
import re

from e124 import FLAGS
from measurement import cents
from mirror_wire import parse

LIMIT = 64 * 1024
START = "2026-12-01T08:00:00Z"
TRUCKS = 20
SERVICE = 90  # seconds
HOUR = 3600


class Mismatch(ValueError):
    """The input and result do not reproduce this example."""


class Intake(ValueError):
    """A verified refusal. No cost comparison on an inadmissible load."""


def require(ok, why):
    if not ok:
        raise Mismatch(why)


def same(actual, expected):
    # Python equality alone would accept false for 0 or true for one bay.
    return json.dumps(actual, sort_keys=True) == json.dumps(expected, sort_keys=True)


def controls(x):
    """Restrict the reader to what the sliders can generate, including bin edges."""
    def integer(s, low, high):
        require(isinstance(s, str) and re.fullmatch(r"[1-9][0-9]?", s)
                and low <= int(s) <= high, "invalid station setting")
        return int(s)

    direct = integer(x["direct_min"], 30, 90)
    intake = integer(x["intake_left"], 8, 20)
    trailer = x["trailer_payload"]
    require(isinstance(trailer, str) and re.fullmatch(r"2[0-3](?:\.[1-9])?|24", trailer),
            "expected a trailer carrying 20 to 24 short tons in tenths")
    queue = x["queue"]
    bays = queue["bays"]
    require(type(bays) is int and 1 <= bays <= 3, "expected one, two or three bays")
    bands = queue["bands"]
    require(isinstance(bands, list) and len(bands) in (1, 12), "expected hourly or five-minute counts")
    width = 60 // len(bands)
    times = queue["arrival_minutes"]
    require(isinstance(times, list) and len(times) == TRUCKS and isinstance(times[0], str)
            and re.fullmatch(r"0|[1-5]?[0-9]", times[0]), "expected twenty arrival times")
    # Each spread starts on a whole minute and places 20 arrivals in
    # [start, 09:00). The zero setting puts all twenty at 08:59.
    start = int(times[0])
    step = 0 if times == ["59"] * TRUCKS else 3 * (60 - start)
    seconds = [60 * start + i * step for i in range(TRUCKS)]
    counts = [0] * len(bands)
    for t in seconds:
        counts[t // (60 * width)] += 1

    def minutes(t):
        n, f = divmod(t * 100 // 60, 100)
        return f"{n}.{f:02}".rstrip("0").rstrip(".")

    expected = dict(
        basis="st", truck_payload="10", truck_usd_hour="115", direct_min=str(direct),
        direct_gate="55", local_min="20", handling="8", trailer_payload=trailer,
        assumed_haul_usd_hour="145", round_trip_min="120", destination_fee="38",
        intake_left=str(intake),
        queue=dict(kind="recorded", service_min="1.5", bays=bays,
                   bands=[dict(minutes=str(width), arrivals=n) for n in counts],
                   arrival_minutes=list(map(minutes, seconds))))
    require(same(x, expected), "transfer terms, arrivals or counts differ from the calculator")
    return direct, Q(trailer), intake, bays, seconds, counts


def ratio(x):
    x = Q(x)
    return {"num": str(x.numerator), "den": str(x.denominator)}


def delays(total, maximum, overrun):
    return dict(total_truck_min=ratio(Q(total, 60)), average_min=ratio(Q(total, 60 * TRUCKS)),
                maximum_min=ratio(Q(maximum, 60)), drain_min=ratio(Q(overrun, 60)))


def grouped(counts, bays):
    """Integrate queue delay over each band, splitting at the instant the queue empties."""
    width = HOUR // len(counts)
    work = peak = total = Q(0)
    for n in counts:
        change = Q(n * SERVICE, bays) - width
        end = max(Q(0), work + change)
        if n:
            busy = work / -change if work + change < 0 else Q(1)
            total += n * (work + end) * busy / 2
            peak = max(peak, work, end)
        work = end
    return delays(total, peak, work), total


def schedule(seconds, bays):
    free = [0] * bays
    trucks = []
    waits = []
    for number, at in enumerate(seconds, 1):
        bay = min(range(bays), key=free.__getitem__)
        begin = max(free[bay], at)
        free[bay] = begin + SERVICE
        waits.append(begin - at)
        trucks.append(dict(truck=number, bay=bay + 1, arrived=at, began=begin,
                           finished=free[bay], waited=begin - at))
    total = sum(waits)
    return delays(total, max(waits), max(0, max(free) - HOUR)), total, trucks


def price(direct, trailer, total):
    wait = Q(total, TRUCKS * 60)
    # A collection truck brings 10 st. Two hours of assumed line haul
    # are spread across the transfer trailer's own, different payload.
    per_minute = Q(115, 60 * 10)
    haul = 2 * 145 / trailer
    here = 55 + direct * per_minute
    there = 8 + 38 + haul + (20 + wait) * per_minute
    gap = here - there
    comparison = dict(per="st", direct_usd=ratio(here), transfer_usd=ratio(there),
                      transfer_advantage_usd=ratio(gap), break_even_minutes=ratio((there - 55) / per_minute),
                      limit_gate_usd=ratio(there - direct * per_minute))
    report = dict(comparison=comparison, local_usd=ratio(20 * per_minute), line_haul_usd=ratio(haul),
                  wait_usd=ratio(wait * per_minute), collection_minutes_freed=ratio(direct - 20 - wait))
    return report, gap


def lower(gap):
    return "transfer" if gap > 0 else "direct" if gap < 0 else "tie"


def summary(bays, direct, trailer, total):
    _, advantage = price(direct, trailer, total)
    return dict(bays=bays, total_truck_seconds_waiting=str(total),
                mean_wait_seconds=str(Q(total, TRUCKS)), lower_cost=lower(advantage),
                direct_minus_transfer_cents_per_st=cents(advantage))

def replay(raw, *, as_of=START):
    try:
        doc = parse(raw) if len(raw) <= LIMIT else None
        require(isinstance(doc, dict) and set(doc) == {"input", "answer"},
                "expected the saved transfer input and answer")
        direct, trailer, intake, bays, seconds, counts = controls(doc["input"])
    except Mismatch:
        raise
    except (KeyError, TypeError, ValueError) as exc:
        raise Mismatch("invalid saved transfer example") from exc

    envelope = dict(as_of=as_of, fmt="FMT-ENV-1", world="sim", verb="sim.transfer",
                    determinism="bitwise", principal=None, mandate=None, plan_digest=None,
                    receipts=[], no_claim=dict.fromkeys(FLAGS, False))
    if intake < 10:
        hold = dict(kind="human", why="divert or hold", argv=[])
        refusal = dict(code="FWASTE-REF-845", exit=7, next=hold, evidence=[],
                       cause="the load exceeds the remaining daily transfer intake", retry="after_input_change")
        envelope.update(ok=False, exit=7, result=None, refusals=[refusal], next_actions=[hold])
        require(same(doc["answer"], envelope), "expected the original intake refusal without prices")
        raise Intake(f"Only {intake} st remain for a 10 st truck. Hold or divert the load.")

    fluid, grouped_total = grouped(counts, bays)
    events, total, trucks = schedule(seconds, bays)
    coarse, estimated = price(direct, trailer, grouped_total)
    timed, observed = price(direct, trailer, total)
    waits = dict(minutes=ratio(60), arrivals=ratio(TRUCKS), service_min=ratio(Q(SERVICE, 60)),
                 bays=bays, mean_per_hour=ratio(TRUCKS), peak_factor=ratio(1), fluid=fluid, events=events)
    changed = lower(estimated) != lower(observed)
    day = dict(recorded=True, waits=waits, fluid=coarse, events=timed, ranking_changes=changed)
    report = dict(kind="report", synthetic=True, action=None, cash_saving_usd=None,
                  scenario=dict(kind="replay", day=day))
    envelope.update(ok=True, exit=0, result=report, refusals=[], next_actions=[])
    require(same(doc["answer"], envelope), "the saved answer differs from the twenty-truck replay")

    # Hold the intake check and haul terms fixed. Only the arrival
    # schedule or the number of available bays changes in each alternative.
    alternatives = [summary(n, direct, trailer, schedule(seconds, n)[1]) for n in (1, 2, 3)]
    even = list(range(0, HOUR, HOUR // TRUCKS))
    spread = summary(bays, direct, trailer, schedule(even, bays)[1])
    penalty = abs(observed) if changed else Q(0)
    return dict(saved_sha256=sha256(raw).hexdigest(), as_of=as_of, synthetic=True,
                action=None, cash_saving_usd=None, band_minutes=60 // len(counts),
                grouped=summary(bays, direct, trailer, grouped_total), recorded=alternatives[bays - 1],
                ranking_changes=changed, seconds_after_0800=trucks,
                cost_of_following_counts_cents_per_st=cents(penalty) if estimated else None,
                same_arrivals_by_bay_count=alternatives, arrivals_every_three_minutes=spread,
                limits=["This checks the arithmetic of the supplied simulation. It cannot authenticate the file.",
                        "The load must fit the remaining intake. The other trucks are a fixed waiting-time example.",
                        "Costs exclude staffing, construction and any cash effect of freeing truck time."])
