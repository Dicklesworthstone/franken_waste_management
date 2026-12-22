"""Reproduce a local atlas cell scenario, with separate volumes and conservative tracer masses."""
import argparse
import base64
from datetime import date, timedelta
import math
from pathlib import Path
import struct
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import storm
from storm import assets, payload, relief, require, src, weather

DEFAULT = dict(half=4, east=0, north=0, divert=75, cover="mixed", thermal=False,
               pump=180, sump=150, tank=450, outlet=80, trucks=2, trigger=60,
               outage="outlet", start=-1, days=4, concentration=175, load=8, moisture=4)
LIMITS = dict(half=(2, 8), east=(-8, 8), north=(-8, 8), divert=(0, 100),
              pump=(0, 1200), sump=(0, 2000), tank=(0, 5000), outlet=(0, 600),
              trucks=(0, 6), trigger=(0, 100), start=(-1, 365), days=(0, 30),
              concentration=(0, 1000), load=(0, 100), moisture=(0, 40))
COVER = dict(active=.30, covered=.05, capped=.02, mixed=.5*.30+.3*.05+.2*.02)
OUTAGES = ("none", "pump", "outlet", "haul", "all")
# Screen assumptions. No costs or concentrations are inferred from billing or permit evidence.
ASSUME = dict(runoff=.25, melt=3, fresh=20, resident=350, tanker=20, trip_usd=350, treatment_usd_m3=14)


def options(changes):
    if isinstance(changes, dict) and "recirculation" in changes:
        raise payload.Refusal(804, 3, "recirculation is outside the water model",
                              "Use the basic flow case or obtain a coupled biodegradation study.")
    require(isinstance(changes, dict) and changes.keys() <= DEFAULT.keys(), "unknown scenario option")
    p = dict(DEFAULT, **changes)
    require(isinstance(p["thermal"], bool) and isinstance(p["cover"], str)
            and p["cover"] in COVER and p["outage"] in OUTAGES
            and all(isinstance(p[k], int) and not isinstance(p[k], bool) and a <= p[k] <= b
                    for k, (a, b) in LIMITS.items()),
            "scenario control outside its range")
    return p


def drainage(heights, p):
    """Trace every finite cell to the first strictly downhill neighbour. Edge cells terminate."""
    n = relief.N
    require(len(heights) == n*n and relief.VOID not in heights, "incomplete terrain")
    target = [-1]*(n*n)
    for y in range(1, n-1):
        for x in range(1, n-1):
            i = y*n+x
            best, norm = 0, 1
            for dx in (-1, 0, 1):
                for dy in (-1, 0, 1):
                    j = i+dx+n*dy
                    drop, sq = heights[i]-heights[j], dx*dx + dy*dy
                    if drop > 0 and drop*drop*norm > best*sq:
                        target[i], best, norm = j, drop*drop, sq

    def mask(x, y):
        h = p["half"]
        inside = {j*n+i for i in range(x-h, x+h+1) for j in range(y-h, y+h+1)}
        reaching = set(inside)
        for i in order:
            if target[i] in reaching:
                reaching.add(i)
        return inside, reaching-inside

    order = sorted(range(len(heights)), key=heights.__getitem__)
    x, y = n//2+p["east"], n//2-p["north"]
    inside, upstream = mask(x, y)
    alternatives = [len(mask(x+dx, y+dy)[1]) for dx, dy in ((0, 0), (-4, 0), (4, 0), (0, -4), (0, 4))]
    area = relief.STEP**2
    return dict(cell_m2=len(inside)*area, upslope_m2=len(upstream)*area, offsets_m2=[v*area for v in alternatives],
                center_dm=heights[y*n+x], interior_stops=sum(target[i] < 0 for i in inside))


def unpack_temp(encoded, year):
    return struct.unpack("<"+"h"*weather.DAYS[int(year)], base64.b64decode(encoded, validate=True))


def forcing(data, key, year, station, thermal):
    if key not in data["records"]:
        raise payload.Refusal(253, 5, "unknown record", "Select a reported point in Storm operations.")
    row = data["records"][key]
    if not row["full"]:
        raise payload.Refusal(253, 5, "terrain window is missing samples", "Choose a complete terrain window.")
    choices = row["rain"].get(year, [])
    if not choices or station is not None and station not in {k for k, _ in choices}:
        raise payload.Refusal(253, 5, "no matching complete precipitation year",
                              "Choose a listed station with a complete nearby year.")
    station = station or choices[0][0]
    rainfall = weather.unpack(data["stations"][station]["years"][year]["rain"], int(year))
    require(weather.complete(weather.counts(rainfall)), "incomplete precipitation series")
    temperature = None
    if thermal:
        if year not in row["temp"]:
            raise payload.Refusal(253, 5, "missing daily temperature pair",
                                  "Choose a year with paired temperatures or select the liquid-only scenario.")
        name = row["temp"][year][0]
        pair = data["stations"][name]["years"][year]
        low, high = (unpack_temp(pair[k], year) for k in ("minimum", "maximum"))
        require(all(storm.climate.GAP < x <= y for x, y in zip(low, high, strict=True)), "invalid temperature pair")
        temperature = [(a+b)/20 for a, b in zip(low, high, strict=True)]
    return station, [max(0, amount)/10 for amount in rainfall], temperature


def solve(daily, temp, terrain, coefficients, p, *, even=False, detail=False, drain=None):
    """Daily forcing, hourly dispatch, independent of presentation and browser clocks."""
    return next(sequence(daily, temp, terrain, coefficients, p, even=even, detail=detail, drain=drain))


def sequence(daily, temp, terrain, coefficients, p, *, even=False, detail=False, drain=None, appointments=None,
             hourly=None, hour_log=None):
    """Pause at each shared decision clock after treatment. Send True for a pickup due now.

    With no appointments the original per-cell policy runs to completion in one step.
    Both paths yield the annual ledger last. A shared booking consumes no water until loading.
    """
    p = options(p)
    require(appointments is None or (p["trucks"] == 0 and p["outage"] not in ("haul", "all")),
            "cannot combine independent truck slots or local haul outages with a fleet")
    require(len(daily) >= 3 and all(math.isfinite(x) and x >= 0 for x in daily)
            and p["start"] < len(daily) and (not p["thermal"] or temp is not None and len(temp) == len(daily)),
            "invalid calendar or thermal forcing")
    total_mm = math.fsum(daily)
    if hourly is not None:
        # Paired HPD experiments replace only the distribution of liquid input within each day.
        require(not even and not p["thermal"] and p["start"] >= 0 and len(hourly) == 24*len(daily)
                and all(type(x) in (int, float) and math.isfinite(x) and x >= 0 for x in hourly)
                and all(abs(math.fsum(hourly[i*24:i*24+24])-mm) < 1e-9 for i, mm in enumerate(daily)),
                "hourly depths need complete matching liquid days and a fixed calendar")
    start = p["start"]
    if start < 0:
        start = max(range(len(daily)-2), key=lambda i: sum(round(d*10) for d in daily[i:i+3]))
    (a, b), (c, d) = coefficients
    area, contributing = terrain["cell_m2"], terrain["upslope_m2"]
    require(drain is None or (drain.area == area and drain.hours == 0), "different or previously filled layer")
    catchment = (area+contributing)/1000
    penetration = COVER[p["cover"]]
    exposure = ASSUME["runoff"]*(1-p["divert"]/100)
    fast = slow = snow = sump = tank = sump_kg = tank_kg = 0.
    excluded = surface = treated = hauled = outside = 0.
    pumped = runon = input_water = input_kg = treated_kg = hauled_kg = lost_kg = 0.
    peak_sump = peak_tank = max_error = max_mass_error = 0.
    first = peak_day = None
    trips = blocked = constrained = 0
    rows = []
    for day, measured in enumerate(daily):
        precip = total_mm/len(daily) if even else measured
        solid = melt = 0.
        if p["thermal"]:
            # Uniform melt screen. Temperature is the midpoint of the observed daily extrema.
            solid = precip * max(0., min(1., (2-temp[day])/3))
            snow += solid
            melt = min(snow, ASSUME["melt"]*max(0., temp[day]))
            snow -= melt
        liquid = precip-solid+melt
        contact = liquid*contributing/1000*exposure
        runon += contact
        excluded += liquid*contributing/1000-contact
        inflow = (liquid*area/1000+contact)/24
        q_fast, q_slow = inflow*(1-penetration), inflow*penetration
        incoming = daily_tracer = 0.
        down = p["outage"] if start <= day < start+p["days"] else "none"
        before = outside
        before_haul, before_treated = hauled, treated
        high = sump_high = 0.
        for hour in range(24):
            if hourly is not None:
                depth = hourly[day*24+hour]
                inflow = depth*area/1000 + depth*contributing/1000*exposure
                q_fast, q_slow = inflow*(1-penetration), inflow*penetration
            new_fast, new_slow = a*fast+b*q_fast, c*slow+d*q_slow
            surface += fast+q_fast-new_fast
            drainage_water = slow+q_slow-new_slow
            fast, slow = new_fast, new_slow
            moisture = p["moisture"]/24
            water = drainage_water+moisture
            solute = (drainage_water*ASSUME["fresh"]+moisture*ASSUME["resident"])/1000
            pump_space = min(p["pump"]/24, max(0., p["tank"]-tank)) if down not in ("pump", "all") else 0.
            overflow = escaped = 0.
            if drain is not None:
                room = max(0., p["sump"]-sump)+pump_space
                water, solute, overflow, escaped = drain.dispatch(water, solute, room)
            incoming += water
            sump += water
            sump_kg += solute
            input_kg += (q_slow*ASSUME["fresh"]+moisture*ASSUME["resident"])/1000
            # The pump can only use headroom available at this dispatch instant.
            density = sump_kg/sump if sump > 0 else 0.
            draw = min(sump, pump_space)
            spill = max(0., sump-draw-p["sump"])
            if drain is not None:
                require(spill <= 1e-9, "drain sent more than the available space")
                # The constrained transfer can only exceed the cap by floating point roundoff.
                spill = 0.
            sump = max(0., sump-draw-spill)
            sump_kg = density*sump
            outside += spill+overflow
            lost_kg += density*spill+escaped
            tank += draw
            tank_kg += density*draw
            pumped += draw
            high, sump_high = max(high, tank), max(sump_high, sump)
            density = tank_kg/tank if tank > 0 else 0.
            allowed = min(tank, p["outlet"]/24) if down not in ("outlet", "all") else 0.
            served = allowed
            if density*1000 > p["concentration"] + 1e-10:
                blocked += allowed > 0
                served = 0.
            elif density > 0:
                served = min(allowed, max(0., p["load"]-daily_tracer)/density)
                constrained += served < allowed-1e-9
            tank -= served
            treated += served
            treated_kg += density*served
            daily_tracer += density*served
            if appointments is None:
                collect = (down not in ("haul", "all") and hour in range(7, 7+2*p["trucks"], 2)
                           and tank > 1e-9 and tank+1e-9 >= p["tank"]*p["trigger"]/100)
            elif hour+1 in appointments:
                collect = yield tank, sump, density
                require(type(collect) is bool, "missing fleet decision")
            else:
                collect = False
            if collect:
                truck = min(ASSUME["tanker"], tank)
                tank -= truck
                hauled += truck
                hauled_kg += density*truck
                trips += 1
            tank_kg = density*tank
            if hour_log is not None:
                hour_log.append(dict(inlet=water, tank=tank, sump=sump, deficit=spill+overflow,
                                     hauled=truck if collect else 0., treated=served, pumped=draw))
            if spill+overflow > 1e-9 and first is None:
                first = day*24+hour
            require(min(tank, sump, fast, slow, tank_kg, sump_kg) >= -1e-9 and tank <= p["tank"]+1e-9
                    and sump <= p["sump"]+1e-9 and daily_tracer <= p["load"]+1e-9, "invalid hourly stocks")
        if high > peak_tank:
            peak_day = day
        peak_tank, peak_sump = max(high, peak_tank), max(sump_high, peak_sump)
        input_water += precip*catchment+p["moisture"]
        stocks = snow*catchment+fast+slow+sump+tank
        mass = slow*ASSUME["fresh"]/1000+sump_kg+tank_kg
        if drain is not None:
            stocks += drain.held
            mass += drain.mass
        error = input_water - (excluded+surface+treated+hauled+outside+stocks)
        mass_error = input_kg - (treated_kg+hauled_kg+lost_kg+mass)
        max_error = max(max_error, abs(error))
        max_mass_error = max(max_mass_error, abs(mass_error))
        require(abs(error) < 1e-6+input_water*1e-10 and abs(mass_error) < 1e-8+input_kg*1e-10,
                "water or tracer ledger failed")
        if detail:
            rows.append(dict(day=day, rain=precip, snow=snow, melt=melt, contact=contact, inlet=incoming,
                             tank=tank, sump=sump, peak=high, peak_sump=sump_high, treated=treated-before_treated,
                             hauled=hauled-before_haul, deficit=outside-before, outage=down,
                             concentration=tank_kg*1000/tank if tank > 1e-9 else None, load=daily_tracer))
    yield dict(days=len(daily), start=start, rain=total_mm, runon=runon, input=input_water, excluded=excluded,
                surface=surface, held=stocks, fast=fast, slow=slow, snow_m3=snow*catchment,
                peak=peak_tank, peak_day=peak_day, peak_sump=peak_sump, sump=sump, tank=tank,
                pumped=pumped, treated=treated, hauled=hauled, deficit=outside, first=first,
                blocked_hours=blocked, limited_hours=constrained, trips=trips,
                service_usd=ASSUME["treatment_usd_m3"]*treated+trips*ASSUME["trip_usd"],
                input_kg=input_kg, treated_kg=treated_kg, hauled_kg=hauled_kg, residual_kg=mass,
                uncontained_kg=lost_kg, error_m3=max_error, error_kg=max_mass_error, rows=rows)


def base_for(data, key, relief_path):
    if data["records"].get(key, {}).get("source") in ("echo", None):
        return None
    if not relief_path:
        raise payload.Refusal(253, 5, "missing original terrain", "Pass --relief from this same atlas.")
    raw = payload.verified(relief_path, data["pins"]["relief"], assets.LIMIT)
    return src.debris.decode_json(raw, "US relief")


def terrain(data, base, key, p):
    row = data["records"][key]
    source = data if row["source"] == "echo" else base
    require(source is not None, "the original point needs its pinned relief study")
    patch = source["patches"][row["grid"]]
    heights = struct.unpack("<"+"h"*relief.N**2, base64.b64decode(patch["heights"], validate=True))
    site = drainage(heights, p)
    site["center_dm"] += patch["low_dm"]
    return site


def run(data, base, key, year, p, station=None, *, detail=False):
    station, rain, temp = forcing(data, key, year, station, p["thermal"])
    site = terrain(data, base, key, p)
    coeff = data["response"]["coefficients"]
    result = solve(rain, temp, site, coeff, p, detail=detail)
    normal = solve(rain, temp, site, coeff, dict(p, outage="none"))
    even = solve(rain, temp, site, coeff, p, even=True)
    trials = [solve(rain, temp, site, coeff, dict(p, trucks=k))["deficit"] for k in range(7)]
    first = result["first"]
    return dict(record=key, year=year, gauge=station,
                thermal=data["records"][key]["temp"].get(year) if p["thermal"] else None,
                cell=site, settings=p, assumptions=ASSUME, response=data["response"], operation=result,
                first_shortfall=(date(int(year), 1, 1)+timedelta(days=first//24)).isoformat() if first is not None else None,
                even=even, uninterrupted=normal, deficits_by_daily_slots=trials, **storm.CLAIMS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for k in ("study", "relief"):
        parser.add_argument("--"+k, type=Path, required=k == "study")
    for k in ("id", "pin", "as-of"):
        parser.add_argument("--"+k, required=True)
    parser.add_argument("--year", choices=("2024", "2025"), default="2025")
    parser.add_argument("--station")
    parser.add_argument("--settings", default="{}", help="JSON object with scenario overrides")
    parser.add_argument("--days", action="store_true", help="include the full daily ledger")
    parser.add_argument("--require-feasible", action="store_true", help="refuse a shortfall under assumed limits")
    args = parser.parse_args()
    p = options(src.debris.decode_json(args.settings.encode(), "cell settings"))
    data = storm.load(args.study, args.pin, args.as_of)
    base = base_for(data, args.id, args.relief)
    result = run(data, base, args.id, args.year, p, args.station, detail=args.days)
    if args.require_feasible and result["first_shortfall"]:
        raise payload.Refusal(818, 6, "scenario exceeds storage on "+result["first_shortfall"],
                              "Test hauling, treatment, bypass or storage and reconcile the deficit.")
    return dict(result, pin=args.pin, known_from=data["known_from"])


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
