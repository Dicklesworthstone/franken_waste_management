"""Independent exact answers for the fixed BD-039 pilot. Never executes a binary or reads a capture."""
from fractions import Fraction as Q
from hashlib import sha256
import json
from math import ceil, floor


def digest(data):
    return "sha256:" + sha256(data).hexdigest()


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False, allow_nan=False).encode()


def fixed(units, places):
    power = 10 ** places
    whole, remainder = divmod(abs(units), power)
    return f"{'-' if units < 0 else ''}{whole}.{remainder:0{places}}"


def bounds(pair, places=6, factor=1, quotient=False):
    scale = factor * 10 ** places
    lo, hi = pair
    result = dict(lo=fixed(floor(lo * scale), places),
                  hi=None if hi is None else fixed(ceil(hi * scale), places))
    if quotient:
        result["bounded"] = hi is not None
    return result


def pair(values):
    return tuple(map(Q, values))


def summed(pairs):
    lo = hi = Q(0)
    for left, right in pairs:
        lo += left
        hi += right
    return lo, hi


def ratio(a, b):
    return a[0] / b[1], a[1] / b[0] if b[0] > 0 else None


DEFINITIONS = {
    "gross": ("in_place_gross", "waste mass / (waste volume + cover volume)"),
    "waste_only": ("in_place", "waste mass / waste volume"),
    "net_apparent": ("permitted", "mass / surveyed change in volume"),
}


def airspace(f, pin, operation):
    """Calculate in filed units. Round only the final displayed endpoints."""
    first, last = f["surveys"]
    mass = pair(f["mass"]["waste"])
    waste, cover, surveyed = (pair(f["volume"][k]) for k in ("waste", "cover", "surveyed"))
    gross = summed([waste, cover])
    credited = summed(pair(z["settled"]) for z in f["zones"] if z["settlement_credited"])
    residual = summed([surveyed, (-gross[1], -gross[0]), credited])
    consistency = "volumes_close" if residual[0] <= 0 <= residual[1] else "volumes_leave_a_residual"
    report = dict(kind="report", scope="synthetic", decision_grade=False, site=f["site"],
                  period={"from": first["flown_on"], "to": last["flown_on"]}, residual_yd3=bounds(residual))

    def claim(what, volume):
        return dict(measurand=what, basis=dict(mass="as_received", volume=volume),
                    evidence=dict(file=pin, surveys=[first["id"], last["id"]], **{"class": "synthetic"}),
                    knowledge=dict(availability="reported_inputs", consistency=consistency,
                                   estimation="interval", freshness=last["flown_on"], visibility="internal"))

    net = (mass[0], mass[1] + Q(f["mass"]["alternative_cover"][1]))
    if operation != "status":
        state, formula = DEFINITIONS[operation]
        top, bottom = {"gross": (mass, gross), "waste_only": (mass, waste),
                       "net_apparent": (net, surveyed)}[operation]
        factor = ratio(top, bottom)
        inverse = ratio((max(0, bottom[0]), bottom[1]), top)
        kilograms_per_cubic_meter = Q("907.18474") / Q("0.764554857984")
        report["auf"] = dict(claim("airspace_utilization_factor", state), definition=operation,
                             formula=formula, mass_st=bounds(top), volume_yd3=bounds(bottom),
                             st_per_yd3=bounds(factor, quotient=True),
                             kg_per_m3=bounds(factor, factor=kilograms_per_cubic_meter, quotient=True),
                             yd3_per_st=bounds(inverse, quotient=True))
        return report

    zones, usable, today = [], [], []
    for z in f["zones"]:
        stopped = []
        if not z["authorized"]:
            stopped.append("not_authorized")
        if z["construction"] != "accepted":
            stopped.append("not_accepted")
        if z["cover"] == "final" and not z["refill_authorized"]:
            stopped.append("under_final_cover")
        space = pair(z["remaining"])
        if space[1] <= 0:
            stopped.append("no_room_left")
        if not stopped:
            usable.append(space)
            if z["placement"] == "accepting":
                today.append(space)
        shown = {k: z[k] for k in ("id", "authorized", "construction", "cover", "placement", "settlement_credited")}
        zones.append(dict(shown, stopped_by=stopped, usable=not stopped,
                          remaining_yd3=bounds(space), settled_yd3=bounds(pair(z["settled"]))))
    room = summed(usable)
    low, high = ratio(net, surveyed)
    tons = (room[0] * low, (room[1] * high if high is not None else None) if room[1] else Q(0))
    permit = summed(pair(z["remaining"]) for z in f["zones"] if z["authorized"])
    not_counted = dict(applications=[e["id"] for e in f["expansion"]], why="not permitted yet",
                       expansion_yd3=bounds(summed(pair(e["volume"]) for e in f["expansion"])))
    holds = dict(assumes="the next loads pack, are covered and settle as the last ones did",
                 definition="net_apparent", status="answered", st=bounds(tons, quotient=True))
    report.update(zones=zones, airspace=dict(claim("usable_airspace", "permitted"), holds=holds,
                  permit=f["permit"], permitted_yd3=bounds(permit), usable_yd3=bounds(room),
                  accepting_today_yd3=bounds(summed(today)), settlement_credited_yd3=bounds(credited),
                  not_counted=not_counted))
    return report


def travel(f, pin, operation, node=None):
    """Price round trips from directed legs, then compare exact minima before rounding."""
    snapshot, = f["snapshots"]
    head = {k: v for k, v in snapshot.items() if k not in ("legs", "places")}
    head["digest"] = digest(encode(snapshot))
    report = dict(kind="report", scope="synthetic", decision_grade=False)
    if operation == "list":
        return dict(report, snapshots=[head])
    report["snapshot"] = head
    if operation == "show":
        return dict(report, places=snapshot["places"], legs=snapshot["legs"])
    group = f["path_set"]
    if group["snapshot_digest"] != head["digest"] or group["priced_on"] < snapshot["as_of"]:
        raise ValueError("paths do not match the dated snapshot")
    report.update(path_set=group["id"], priced_on=group["priced_on"])
    by_pair = {(leg["from"], leg["to"]): leg for leg in snapshot["legs"]}
    if len(by_pair) != len(snapshot["legs"]):
        raise ValueError("ambiguous directed leg")
    origin = "cell-17"
    money = dict(money="USD", mass="as_received", prices=group["price_basis"])

    def claim(what, basis):
        return dict(measurand=what, basis=basis, evidence=dict(file=pin, **{"class": "synthetic"},
                    snapshot=head["id"], path_set=group["id"], priced_on=group["priced_on"]),
                    knowledge=dict(availability="recorded_paths", consistency="one_snapshot",
                                   estimation="interval", freshness=head["as_of"], visibility="internal"))

    def way(stops):
        return list(zip(stops, stops[1:]))

    def drive(stops):
        basis = dict(clock=head["clock"], vehicle=head["vehicle"], time="loaded_one_way",
                     leaves_out=["loading", "unloading", "waiting"])
        path = claim("drive_time", basis)
        gaps = [edge for edge in way(stops) if edge not in by_pair]
        if gaps:
            return dict(path, status="no_road", no_road=gaps)
        loaded = [by_pair[edge] for edge in way(stops)]
        minutes = summed(pair(leg["minutes"]) for leg in loaded)
        distance = sum(Q(leg["miles"]) for leg in loaded)
        rows = [{"from": leg["from"], "to": leg["to"], "minutes": bounds(pair(leg["minutes"]), 2)} for leg in loaded]
        return dict(path, status="answered", minutes=bounds(minutes, 2),
                    miles=fixed(round(distance * 100), 2), legs=rows)

    def price(p):
        stops = [{"law": rule["kind"]} for rule in p["law"] if not rule["allows"]]
        terms = [pair(charge) for charge in p["usd_per_st"].values()]
        for stage in p["stages"]:
            edges = way(stage["out"]) + way(stage["back"])
            missing = [edge for edge in edges if edge not in by_pair]
            if missing:
                stops.extend({"no_road": edge} for edge in missing)
                continue
            minutes = summed(pair(by_pair[e]["minutes"]) for e in edges)
            rate, load = pair(stage["usd_per_minute"]), pair(stage["st_per_load"])
            terms.append((minutes[0] * rate[0] / load[1], minutes[1] * rate[1] / load[0]))
        if p.get("st_per_day") is not None and Q(p["st_per_day"]) == 0:
            stops.append("zero_capacity")
        cost = None if stops else summed(terms)
        basis = dict(money, priced_on=group["priced_on"], counts="driving out and back, and every charge on the way")
        assumes = {k: p[k] for k in ("stages", "contracts", "service", "law")}
        assumes.update(charges_usd_per_st=p["usd_per_st"], st_per_day=p.get("st_per_day"))
        return cost, dict(claim("delivered_cost", basis), assumes=assumes, kind=p["kind"],
                          usable=not stops, stopped_by=stops, usd_per_st=None if stops else bounds(cost, 2))

    rows, alternatives, services = [], {}, set()
    for p in group["paths"]:
        stops = [origin] + [step for stage in p["stages"] for step in stage["out"][1:]]
        to = stops[-1]
        if operation == "time":
            if to != node:
                continue
            result = drive(stops)
        else:
            cost, result = price(p)
            if cost is not None:
                services.add(p["service"])
                other = alternatives.get(to, cost)
                alternatives[to] = (min(cost[0], other[0]), min(cost[1], other[1]))
            if operation == "catchment" and to != node:
                continue
        rows.append(dict(result, path=p["id"], stops=stops))
    report["paths"] = rows
    if operation == "paths":
        return dict(report, origin=origin)
    if operation == "time":
        return dict(report, **{"from": origin, "to": node})
    if operation != "catchment" or len(services) > 1:
        raise ValueError("no common service basis")
    ours = alternatives.pop(node, None)
    rivals = alternatives.values()
    if ours is None:
        standing = "unreachable"
    elif all(ours[1] < c[0] for c in rivals):
        standing = "dominated"
    elif any(c[1] < ours[0] for c in rivals):
        standing = "lost"
    else:
        standing = "contested"
    row = claim("delivered_cost", dict(money, service=next(iter(services), None)))
    row.update(origin=origin, usd_per_st=None if ours is None else bounds(ours, 2), standing=standing,
               others_usd_per_st={k: bounds(v, 2) for k, v in alternatives.items()})
    report["catchment"] = dict(contested_origins=[origin] if standing == "contested" else [],
                              dominated_origins=[origin] if standing == "dominated" else [],
                              legal_market=False, node=node, origins=[row], path_set=group["id"],
                              price_basis=group["price_basis"])
    return report
