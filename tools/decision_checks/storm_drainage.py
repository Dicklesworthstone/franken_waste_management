"""A conditional drainage experiment. Explicit geometry and conductivity hypotheses, no inferred site design."""
import argparse
from fractions import Fraction
import math
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import storm_case as case
from storm import payload, require, src

# The length is horizontal. Thickness is normal to the assumed plane. Conductivity is in m/s.
GEOMETRY = dict(length=30, grade=2, pores=30, thickness=60)
BOUNDS = dict(length=(5, 100), grade=(0, 10), pores=(10, 60), thickness=(30, 120))
CONDUCTIVITY = (1e-5, 1e-4, 1e-3, 1e-2)
MARK = .30
PEAK_BINS_PER_M = 10**9
EXCLUSIONS = dict(site_head=False, measured_conductivity=False, compliance_determination=False,
                  liner_performance=False, calibrated=False, decision_grade=False, export_authorized=False)


def geometry(overrides):
    require(isinstance(overrides, dict) and overrides.keys() <= GEOMETRY.keys(), "unknown drainage option")
    settings = {**GEOMETRY, **overrides}
    require(all(isinstance(settings[k], int) and not isinstance(settings[k], bool)
                and lo <= settings[k] <= hi for k, (lo, hi) in BOUNDS.items()), "drainage option out of range")
    return settings


def numeric(v):
    return isinstance(v, (int, float)) and not isinstance(v, bool) and math.isfinite(v)


def check_k(k):
    if k is None:
        raise payload.Refusal(807, 4, "drainage conductivity is unknown",
                              "Test an explicit range of conductivity assumptions or collect measurements.")
    require(numeric(k) and 1e-10 <= k <= 1., "invalid hydraulic conductivity")


def steady(q, k, length, grade):
    """Original Giroud equation (16), with q the flux per horizontal area. No pump or storage dynamics."""
    check_k(k)
    require(all(numeric(v) for v in (q, length, grade)) and 0 <= q <= 1 and 0 < length <= 10000
            and 0 <= grade <= 1, "invalid steady flow or geometry")
    if q == 0:
        return 0.
    # Rationalize the difference of nearly equal terms on steep, freely draining slopes.
    ratio = q/k
    return 2*ratio*length*math.hypot(1., grade)/(math.sqrt(grade*grade+4*ratio)+grade)


def annual(rain_inches, acres, fraction):
    """US gallon = 231 cubic inches. Keep fractions through the final display rounding."""
    require(all(numeric(v) and v >= 0 for v in (rain_inches, acres, fraction))
            and fraction <= 1, "invalid cover assumptions")
    return (Fraction(str(rain_inches))*Fraction(str(acres))*Fraction(str(fraction))
            * 43560*144 / 231)


def cover_trade(rain_inches, acres, before, after, extra_mm, before_ce, after_ce):
    """Compare one footprint. A covered fraction does not specify its thickness or collection efficiency."""
    require(before in case.COVER and after in case.COVER and numeric(extra_mm)
            and all(numeric(v) and 0 <= v <= 1 for v in (before_ce, after_ce)),
            "give explicit cover, thickness and efficiency assumptions")
    saved = annual(rain_inches, acres, case.COVER[before])-annual(rain_inches, acres, case.COVER[after])
    return dict(gallons_saved=round(saved), dollars_at_eight_cents=round(saved*Fraction(8, 100)),
                extra_airspace_m3=acres*43560*.3048**2*extra_mm/1000,
                collection_delta_points=float(100*(Fraction(str(after_ce))-Fraction(str(before_ce)))))


def examples():
    active = annual(40, 20, case.COVER["active"])
    capped = annual(40, 100, case.COVER["capped"])
    saved = annual(40, 10, case.COVER["active"])-annual(40, 10, case.COVER["covered"])
    price = Fraction(8, 100)
    values = [dict(k=k, maximum_m=steady(1e-8, k, 30, .02)) for k in (1e-2, 1e-4, 1e-5)]
    return dict(active_gallons=round(active), active_usd=round(active*price), capped_gallons=round(capped),
                saved_gallons=round(saved), saved_usd=round(saved*price), assumptions=dict(rain_inches=40,
                active_acres=20, capped_acres=100, rain_cover_acres=10, usd_per_gallon=.08,
                flux_m_s=1e-8, length_m=30, slope=.02), steady=values, **EXCLUSIONS)


class Drain:
    """One well-mixed layer in series with the existing sump. Each instance belongs to one integration."""

    def __init__(self, area, k, settings, detail=False):
        check_k(k)
        require(numeric(area) and 0 < area <= 1e8, "invalid cell area")
        g = geometry(settings)
        slope = g["grade"]/100
        cosine = 1/math.hypot(1., slope)
        ratio = cosine/g["length"]
        self.area, self.k, self.settings = area, k, g
        self.scale = area*(g["pores"]/100)/(2*cosine)
        self.capacity = self.scale*g["thickness"]/100
        self.alpha = area*k*ratio*ratio
        self.beta = area*k*ratio*slope
        self.held = self.mass = self.arrival = self.delivered = self.above = self.above_kg = 0.
        self.high = self.max_m3_error = self.max_kg_error = self.largest_in = 0.
        self.constrained = self.hours = self.marked = self.streak = self.longest = 0
        self.first = self.peak_hour = self.first_excess = None
        self.samples = [] if detail else None

    def free_stock(self, initial, incoming=0., seconds=3600):
        """Exact free response to constant input over the step, before applying the downstream limits."""
        require(numeric(seconds) and seconds > 0 and numeric(initial) and initial >= 0
                and numeric(incoming) and incoming >= 0, "invalid free-drainage interval or stock")
        # V' = rate - u V - v V². Subtract the positive stationary root and integrate the reciprocal.
        # This form also handles a flat bed and zero rain, where the decay is algebraic.
        u, v = self.beta/self.scale, self.alpha/(self.scale*self.scale)
        rate = incoming/seconds
        decay = math.sqrt(u*u+4*v*rate)
        if decay == 0:
            return initial/(1+v*initial*seconds)
        root = 2*rate/(u+decay)
        duration = -math.expm1(-decay*seconds)/decay
        top = initial*(math.exp(-decay*seconds)+v*root*duration)+rate*duration
        value = top/(1+v*(initial-root)*duration)
        require(0 <= value <= initial+incoming+1e-8, "impossible unconstrained drain stock")
        return min(initial+incoming, value)

    def dispatch(self, water, kg, room):
        """Receive one hour, send at most room to the sump and book any out-of-envelope volume once."""
        require(all(math.isfinite(v) and v >= 0 for v in (water, kg, room)) and (water > 0 or kg == 0),
                "invalid drainage transfer")
        available = self.held+water
        solute = self.mass+kg
        concentration = solute/available if available else 0.
        free = available-self.free_stock(self.held, water)
        release = min(free, room)
        left = available-release
        self.held = min(self.capacity, left)
        above = left-self.held
        self.mass = self.held*concentration
        transferred, outside = release*concentration, above*concentration
        self.max_m3_error = max(self.max_m3_error, abs(available-self.held-above-release))
        self.max_kg_error = max(self.max_kg_error, abs(solute-self.mass-outside-transferred))
        require(self.max_m3_error <= 1e-7 and self.max_kg_error <= 1e-8 and
                0 <= self.held <= self.capacity and 0 <= release <= room and above >= 0,
                "drainage mass or stock violation")
        height = self.held/self.scale
        blocked = free-room > 1e-9
        self.constrained += blocked
        self.delivered += release
        self.arrival += water
        self.largest_in = max(self.largest_in, water)
        self.above += above
        self.above_kg += outside
        if above > 1e-9 and self.first_excess is None:
            self.first_excess = self.hours
        # On an equilibrium plateau the final bits depend on the analytic form used by each engine.
        # Date the first maximum to the nearest nm, without rounding any stock or peak amount.
        if height > self.high:
            if self.peak_hour is None or (math.floor(height*PEAK_BINS_PER_M+.5)
                                          > math.floor(self.high*PEAK_BINS_PER_M+.5)):
                self.peak_hour = self.hours
            self.high = height
        if height >= MARK-1e-12:
            if self.first is None:
                self.first = self.hours
            self.streak += 1
            self.longest = max(self.longest, self.streak)
            self.marked += 1
        else:
            self.streak = 0
        if self.samples is not None:
            self.samples.append(dict(hour=self.hours, height=height, inflow=water, delivery=release,
                                     outside=above, retained=self.held, kg=self.mass, constrained=blocked))
        self.hours += 1
        return release, transferred, above, outside

    def summary(self):
        require(self.hours and abs(self.arrival-self.delivered-self.held-self.above) < 1e-6+self.arrival*1e-10,
                "incomplete drainage balance")
        q = self.arrival/(self.area*self.hours*3600)
        return dict(k=self.k, geometry=self.settings, capacity=self.capacity, held=self.held, kg=self.mass,
                    inflow=self.arrival, delivery=self.delivered, outside=self.above, outside_kg=self.above_kg,
                    first_excess=self.first_excess, constrained=self.constrained, max_height=self.high,
                    peak_hour=self.peak_hour, first_mark=self.first, hours_at_mark=self.marked, longest=self.longest,
                    max_inflow=self.largest_in, steady_flux=q,
                    at_mean=steady(q, self.k, self.settings["length"], self.settings["grade"]/100),
                    residual_m3=self.max_m3_error, residual_kg=self.max_kg_error)


def controls():
    return dict(defaults=GEOMETRY, bounds=BOUNDS, k=CONDUCTIVITY, mark=MARK,
                peak_bins_per_m=PEAK_BINS_PER_M, **EXCLUSIONS)


def dispatch_scenarios(weather, thermal, cell, coeff, settings, structure, k, hourly=False):
    """Change one premise at a time. All runs use the same forcing calendar and start day."""
    def simulate(params, even=False, detail=False):
        layer = Drain(cell["cell_m2"], k, structure, detail)
        result = case.solve(weather, thermal, cell, coeff, params, even=even, drain=layer)
        require(len(weather)*24 == layer.hours and abs(layer.delivered-result["pumped"]-result["sump"]) < 1e-6
                and abs(layer.above-result["deficit"]) < 1e-6, "unexplained drainage movement")
        summary = dict(layer=layer.summary(), service={key: value for key, value in result.items() if key != "rows"})
        if detail:
            summary["hours"] = layer.samples
        return summary

    selected = simulate(settings, detail=hourly)
    fixed = dict(settings, start=selected["service"]["start"])
    return dict(selected=selected, even=simulate(fixed, even=True, detail=hourly),
                available=simulate(dict(fixed, outage="none"), detail=hourly))


def run(data, base, key, year, params, station, structure, selected, hourly):
    check_k(selected)
    require(selected in CONDUCTIVITY, "choose a displayed conductivity")
    gauge, daily, temp = case.forcing(data, key, year, station, params["thermal"])
    cell = case.terrain(data, base, key, params)
    coeff = data["response"]["coefficients"]
    scenarios = [dispatch_scenarios(daily, temp, cell, coeff, params, structure, k, hourly and k == selected)
                 for k in CONDUCTIVITY]
    return dict(record=key, year=year, gauge=gauge, settings=params, cell=cell, selected=selected,
                hypotheses=scenarios, mark_m=MARK, response=data["response"], **EXCLUSIONS)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    cmd = ap.add_subparsers(dest="mode", required=True)
    cmd.add_parser("reference", help="conditional examples from KA-WST-12 and 13")
    flux = cmd.add_parser("steady", help="thickness range at fixed flux, no storage or service dynamics")
    for field in ("flux", "length", "grade"):
        flux.add_argument("--"+field, required=True, type=float, help={"grade": "rise divided by horizontal distance",
                          "flux": "m/s over horizontal area", "length": "horizontal metres"}[field])
    flux.add_argument("--k", type=float, nargs=2, metavar=("LOW", "HIGH"), help="conductivity interval in m/s")
    trade = cmd.add_parser("cover", help="annual volume, airspace and collection assumptions on the same area")
    for field in ("rain-inches", "acres", "extra-mm", "before-ce", "after-ce"):
        trade.add_argument("--"+field, required=True, type=float)
    for field in ("before", "after"):
        trade.add_argument("--"+field, required=True, choices=tuple(case.COVER))
    study = cmd.add_parser("scenario", help="compare hourly storage for each drainage hypothesis")
    study.add_argument("--study", type=Path, required=True)
    study.add_argument("--relief", type=Path)
    for key in ("id", "pin", "as-of"):
        study.add_argument("--"+key, required=True)
    study.add_argument("--year", choices=("2024", "2025"), default="2025")
    study.add_argument("--station")
    study.add_argument("--settings", default="{}", help="JSON object for the original storm controls")
    study.add_argument("--geometry", default="{}", help="JSON for length in m, grade and pores in percent, thickness in cm")
    study.add_argument("--slice", type=float, choices=CONDUCTIVITY, default=1e-4, help="conductivity for --hourly")
    study.add_argument("--hourly", action="store_true", help="include every hour of the selected hypothesis")
    args = ap.parse_args()
    if args.mode == "reference":
        return examples()
    if args.mode == "cover":
        fields = {k: v for k, v in vars(args).items() if k != "mode"}
        return dict(**cover_trade(**fields), assumptions=fields, **EXCLUSIONS)
    if args.mode == "steady":
        if args.k is None:
            check_k(None)
        lo, hi = args.k
        require(lo <= hi, "reversed conductivity interval")
        thickness = [steady(args.flux, k, args.length, args.grade) for k in (hi, lo)]
        return dict(thickness_m=thickness, k_m_s=args.k, slope=args.grade, length_m=args.length,
                    q_m_s=args.flux, **EXCLUSIONS)
    params = case.options(src.debris.decode_json(args.settings.encode(), "cell settings"))
    structure = geometry(src.debris.decode_json(args.geometry.encode(), "drainage settings"))
    data = case.storm.load(args.study, args.pin, args.as_of)
    base = case.base_for(data, args.id, args.relief)
    result = run(data, base, args.id, args.year, params, args.station, structure, args.slice, args.hourly)
    return dict(result, pin=args.pin, known_from=data["known_from"])


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
