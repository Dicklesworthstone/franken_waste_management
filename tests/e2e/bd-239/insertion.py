"""BD-239. Enumerate the commercial day in §57.65. Synthetic, read-only and independent of the kernel.

All times are minutes after midnight. One scale count is 0.001 short ton.
The gate has no queue or competing user. The quoted crew minutes are paid at
an explicitly variable rate. No release of a route, vehicle or worker is priced.
"""
import argparse
from dataclasses import asdict, dataclass, replace
from fractions import Fraction as Q
from itertools import permutations
import json
import sys

START = 8 * 60
UG_PER_COUNT = 2 * 453_592_370  # 2 lb
TARE = 16_500                 # assumed synthetic tare in scale counts
TRUCK_DENSITY = 300           # counts per cubic yard, in truck
CELL_DENSITY = 500            # counts per cubic yard, as placed
DUMP = "gate-1"
YARD = "yard"


@dataclass(frozen=True)
class Day:
    mandatory: int = 8850
    lift: int = 150
    legal: int = 9000
    body_milli_cy: int = 32000
    detour: int = 0
    gate_opens: int = START
    gate_closes: int = 9 * 60 + 40
    crew_back: int = 10 * 60
    fee_usd: int = 38
    crew_usd_hour: int = 110
    disposal_usd_st: int = 60
    transfer_usd_st: int = 0

    def __post_init__(self):
        if any(type(x) is not int or x < 0 for x in asdict(self).values()):
            raise ValueError("use nonnegative integers in the stated units")
        if min(self.mandatory, self.lift, self.legal, self.body_milli_cy) == 0:
            raise ValueError("both indivisible pickups and both limits must be positive")
        if not self.gate_opens <= self.gate_closes < 1440 or not START <= self.crew_back < 1440:
            raise ValueError("use a single day with ordered windows")


BASE = Day()
HEAVY = replace(BASE, mandatory=BASE.mandatory + 1)
CASES = {
    "fit": BASE,
    "detour": replace(BASE, detour=15),
    "heavy": HEAVY,
    "early": replace(HEAVY, gate_closes=HEAVY.gate_closes - 1),
    "volume": replace(BASE, body_milli_cy=29999),
    "transfer": replace(BASE, transfer_usd_st=99),
}


def orders():
    """A dump must empty a nonempty truck. The last pickup always needs a dump."""
    yield ("mandatory", DUMP, YARD)
    for first, second in permutations(("mandatory", "lift")):
        yield (first, second, DUMP, YARD)
        yield (first, DUMP, second, DUMP, YARD)


def schedule(day, order):
    """The earliest schedule suffices. Waiting voluntarily cannot improve either upper bound."""
    if order not in orders():
        raise ValueError("invalid service or dump sequence")
    legs = []
    result = {"order": order, "legs": legs}
    now, load, disposed, fee = START, 0, 0, 0
    previous = YARD

    def blocked(code, why, next_step):
        # A failed prefix is diagnostic only. No ticket, fee or margin is credited to an incomplete day.
        return dict(result, failed_leg=len(legs), code=code, why=why, next_step=next_step)

    for stop in order:
        drive = 10 if previous == YARD else 20 if DUMP in (previous, stop) else 0
        if stop == "lift":
            # An optional approach adds this many paid minutes once, in either order.
            drive += day.detour
        arrival = now + drive
        wait = max(0, day.gate_opens - arrival) if stop == DUMP else 0
        service = {"mandatory": 15, "lift": 5, DUMP: 5, YARD: 0}[stop]
        now = arrival + wait + service
        leg = dict(stop=stop, drive=drive, arrival=arrival, wait=wait, service=service,
                   finish=now, before=load)
        legs.append(leg)
        if stop == DUMP:
            if now > day.gate_closes:
                return blocked(815, "unload finishes after closing", "Keep mandatory service and reschedule the lift.")
            gross = TARE + load
            net = gross - TARE
            leg["ticket"] = dict(gross=gross, tare=TARE, net_ug=net * UG_PER_COUNT,
                                 cell="cell-1", debit_cy=Q(net, CELL_DENSITY))
            disposed += net
            load -= net
        elif stop == YARD:
            if now > day.crew_back:
                return blocked(840, "late return", "Split the day or add a truck-day.")
        else:
            pickup = day.mandatory if stop == "mandatory" else day.lift
            leg["pickup"] = pickup
            if load + pickup > day.legal:
                return blocked(841, "legal payload exceeded", "Unload first or split the day.")
            if (load + pickup) * 1000 > day.body_milli_cy * TRUCK_DENSITY:
                return blocked(840, "truck body full", "Unload first or use a larger body.")
            load += pickup
            if stop == "lift":
                fee += day.fee_usd
        leg["after"] = load
        previous = stop

    residual = (day.mandatory + (day.lift if "lift" in order else 0) - disposed) * UG_PER_COUNT
    if load or residual:
        raise ArithmeticError("custody does not balance")
    minutes = now - START
    crew = Q(day.crew_usd_hour * minutes, 60)
    cost = Q(day.disposal_usd_st * disposed, 1000)
    internal = Q(day.transfer_usd_st * disposed, 1000)
    return dict(result, minutes=minutes, residual_ug=residual, disposed_ug=disposed * UG_PER_COUNT,
                crew_usd=crew, disposal_usd=cost, lift_fee_usd=fee, transfer_usd=(-internal, internal),
                external_usd=fee - cost - crew)


def display(amount):
    """Round once, ties to even, after comparing exact external dollars."""
    scaled = round(amount * 10000)
    dollars, digits = divmod(abs(scaled), 10000)
    return f"{'-' if scaled < 0 else ''}{dollars}.{digits:04d}"


def compare(day):
    routes = [schedule(day, order) for order in orders()]
    original = routes[0]
    volume_counts = Q(day.body_milli_cy * TRUCK_DENSITY, 1000)
    report = dict(synthetic=True, truck="commercial-FEL-1", day=asdict(day), routes=routes,
                  ug_per_count=UG_PER_COUNT, in_truck_counts_cy=TRUCK_DENSITY,
                  placed_counts_cy=CELL_DENSITY, payload_counts=min(day.legal, volume_counts),
                  binding="both" if day.legal == volume_counts else "legal" if day.legal < volume_counts else "body")
    if "code" in original:
        return dict(report, decision="reschedule mandatory", refusal=original)
    feasible = [i for i in range(1, len(routes)) if "code" not in routes[i]]
    if not feasible:
        return dict(report, decision="decline", selected=0)
    # Equal times preserve mandatory-first service. A zero contribution keeps the original day.
    best = max(feasible, key=lambda i: routes[i]["external_usd"])
    delta = routes[best]["external_usd"] - original["external_usd"]
    return dict(report, decision="accept" if delta > 0 else "decline", selected=best if delta > 0 else 0,
                best_insertion=best, delta_minutes=routes[best]["minutes"] - original["minutes"],
                delta_usd=delta, display_usd=display(delta))


def quote(day, require_lift=False):
    report = compare(day)
    failed = report.pop("refusal", None)
    if not failed and require_lift and "best_insertion" not in report:
        # Report the first route to get furthest down the road. Retain all earlier violations.
        failed = max(report["routes"][1:], key=lambda route: route["failed_leg"])
    if not failed:
        return report, 0
    code = failed["code"]
    action = failed["next_step"]
    if code == 815 and report["decision"] == "reschedule mandatory":
        action = "Reschedule the mandatory stop to use an open gate."
    report["refusals"] = [{"code": f"FWASTE-REF-{code}", "why": failed["why"]}]
    report["next_actions"] = [{"kind": "human", "argv": [], "why": action}]
    return report, {815: 7, 840: 3, 841: 7}[code]


def response(report, status):
    """Label this synthetic comparison when it crosses the wire to the journal test."""
    result = dict(report)
    actions = result.pop("next_actions", [])
    refusals = [dict(code=r["code"], exit=status, cause=r["why"], evidence=[],
                     next=actions[0], retry="after_input_change")
                for r in result.pop("refusals", [])]
    flags = ("execution_authorized", "regulatory_compliance_claim", "engineering_signoff",
             "capacity_disclosure_claim", "emissions_report_claim", "waste_acceptance_determination",
             "competition_law_clearance_claim", "billing_entitlement_determination")
    return dict(fmt="FMT-ENV-1", verb="reference.paid-stop", ok=status == 0, exit=status,
                world="sim", as_of="2026-12-01T08:00:00Z", determinism="bitwise",
                principal=None, mandate=None, plan_digest=None, receipts=[],
                result=dict(kind="report", **result), refusals=refusals, next_actions=actions,
                no_claim=dict.fromkeys(flags, False))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("case", choices=CASES)
    parser.add_argument("--require-lift", action="store_true", help="refuse if neither stop order can serve both")
    parser.add_argument("--wire", action="store_true", help="wrap the synthetic report in FMT-ENV-1")
    args = parser.parse_args()
    report, status = quote(CASES[args.case], args.require_lift)
    if args.wire:
        report = response(report, status)
    print(json.dumps(report, sort_keys=True, separators=(",", ":"), default=str))
    return status


if __name__ == "__main__":
    sys.exit(main())
