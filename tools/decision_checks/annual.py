"""Verify saved quote.special --annual-cy answers from the CLI or the calculator.

Derive the displaced stream from cumulative endpoints. Discount its actual
payments at arbitrary precision before looking at any reported dollar figure.
The caller supplies the volume and UTC cut separately from the saved answer.
"""
from fractions import Fraction as Q
from hashlib import sha256
from math import ceil, floor, lcm

import e124
import measurement


# Up to four schedules of 200 years, including pretty-printed intervals.
ANSWER_LIMIT = 8 * 1024 * 1024
USD = ("USD", "net_of_intercompany")
VOLUME = ("cy", "placed")
YEAR = ("yr", "reporting")
REVIEW = ("Check the delivery dates, incumbent flow and cost coverage against the site records. "
          "This timing comparison cannot authorize waste or certify a price.")
ASSUMPTIONS = [
    "Each life endpoint times the constant incumbent volume gives the starting stock. No expansion or other bottleneck is modeled.",
    "All stated costs and displaced contributions include applicable closure and post-closure accruals.",
    "The offer has priority on delivery. Other waste can be displaced without a penalty or backlog.",
    "Annual timing charges losses when they occur. One-date timing charges the same volume at baseline exhaustion.",
]


def require(ok, why):
    if not ok:
        raise e124.QuoteMismatch(why)


def schedule(q, flow, life, density):
    """Cumulative volume = min(stock, elapsed demand), with and without the offer."""
    stock = life * flow
    duration = q["years"]
    delivered = q["tons_per_year"] / density
    if stock < duration * delivered + (duration - 1) * flow:
        raise e124.QuoteMismatch("a promised delivery cannot fit the remaining stock")
    contribution = q["tons_per_year"] * (q["price_per_st"] - q["variable_cost_per_st"])

    def total(year, extra):
        return min(stock, year * flow + min(year, duration) * extra)

    for year in range(1, life + 1):
        usual = total(year, 0) - total(year - 1, 0)
        incoming = delivered if year <= duration else Q()
        retained = total(year, delivered) - total(year - 1, delivered) - incoming
        lost = usual - retained
        yield dict(year=year, baseline=usual, retained=retained, offer=incoming, displaced=lost,
                   remaining=stock - total(year, delivered),
                   offer_contribution=contribution if year <= duration else Q(),
                   displaced_contribution=lost * q["displaced_contribution_per_cy"])


def amount(integer, scale, unit):
    def show(value):
        if scale == 0:
            return str(value)
        whole, part = divmod(abs(value), 10**scale)
        return ("-" if value < 0 else "") + f"{whole}.{part:0{scale}}"
    return dict(amount=show(integer), quantum=show(1), unit=unit[0], basis=unit[1])


def interval(lo, hi, scale, unit):
    return dict(kind="interval", interval=dict(kind="certified_enclosure"),
                lo=amount(lo, scale, unit), hi=amount(hi, scale, unit))


def quantity(x, unit):
    """The most compact exact point through 12 places, else adjacent ticks."""
    for places in range(13):
        if x.denominator == 1:
            return dict(kind="point", value=amount(x.numerator, places, unit))
        if places < 12:
            x *= 10
    return interval(floor(x), ceil(x), 12, unit)


def short_sum(payments, growth):
    """Can the wire use exact ratios? Test the limits on each intermediate."""
    value = Q()
    for payment in reversed(payments):
        common = lcm(payment.denominator, value.denominator)
        a, b = int(payment * common), int(value * common)
        value = (value + payment) / growth
        if max(common, abs(a), abs(b), abs(a + b), abs(value.numerator), value.denominator) >= 2**127:
            return False
    return True


def endpoints(payments, growth):
    """Replay the two rounding directions in integer micros and 10^-18 factors."""
    scale = 10**18
    low = high = scale
    lower = upper = 0
    for payment in payments:
        low = floor(low / growth)
        high = ceil(high / growth)
        micros = payment * 10**6
        products = [p * d for p in (floor(micros), ceil(micros)) for d in (low, high)]
        lower += floor(Q(min(products), scale))
        upper += ceil(Q(max(products), scale))
    return lower, upper


def present(payments, growth):
    exact = sum((p / growth**year for year, p in enumerate(payments, 1)), Q())
    if short_sum(payments, growth):
        wire = quantity(exact, USD)
        lo = hi = exact
    else:
        lower, upper = endpoints(payments, growth)
        lo, hi = Q(lower, 10**6), Q(upper, 10**6)
        require(lo <= exact <= hi, "discounted amount outside the micro-dollar bounds")
        wire = interval(lower, upper, 6, USD)
    sign = "gain" if lo > 0 else "loss" if hi < 0 else "tie" if hi == lo else "unresolved"
    return dict(sign=sign, representation=wire), exact


def compare_case(c, q, flow, life, density, cut):
    fields = {"life", "auf", "stock", "curve", "years", "offer_pv", "displaced_pv",
              "one_date_net_pv", "annual_net_pv"}
    require(isinstance(c, dict) and set(c) == fields, "incomplete or extended timing case")
    rate = q["rate"]
    curve = f"real.usd.annual.{int(cut[:4])}.{rate.numerator}.{rate.denominator}"
    require(c["curve"] == curve and c["life"] == quantity(life, YEAR)
            and c["auf"] == quantity(density, ("st/cy", "placed"))
            and c["stock"] == quantity(life * flow, VOLUME), "wrong curve, endpoint or stock")
    years = list(schedule(q, flow, life, density))
    require(isinstance(c["years"], list) and len(c["years"]) == len(years), "wrong schedule length")
    for row, reported in zip(years, c["years"], strict=True):
        expected = {key: quantity(value, YEAR if key == "year" else USD if key.endswith("_contribution") else VOLUME)
                    for key, value in row.items()}
        require(reported == expected, f"annual volumes or margins differ in year {row['year']}")

    incoming = [y["offer_contribution"] for y in years]
    outgoing = [y["displaced_contribution"] for y in years]
    one_date = incoming.copy()
    one_date[-1] -= sum(outgoing)
    annual = [gain - loss for gain, loss in zip(incoming, outgoing, strict=True)]
    amounts = {}
    for key, cash in (("offer_pv", incoming), ("displaced_pv", outgoing),
                      ("annual_net_pv", annual), ("one_date_net_pv", one_date)):
        value, exact = present(cash, 1 + rate)
        require(c[key] == value, f"{key} differs from the discounted cash flows")
        amounts[key] = exact
    a = amounts["annual_net_pv"]
    b = amounts["one_date_net_pv"]
    return dict(life_years=life, density_st_per_cy=str(density),
                loss_years=[y["year"] for y in years if y["displaced"]],
                annual_net_cents=measurement.cents(a), one_date_net_cents=measurement.cents(b),
                opposite_signs=a * b < 0)


def verify(profile, answer, annual_cy, cut):
    _, q, densities, lives = e124.profile(profile)
    flow = e124.amount(annual_cy, "--annual-cy")
    if flow <= 0:
        raise ValueError("--annual-cy must be positive")
    digest = sha256(profile).hexdigest()
    env = e124.read_quote(answer, limit=ANSWER_LIMIT, annual_cy=annual_cy)
    require(env["as_of"] == cut, "annual cut differs")
    require(env["next_actions"] == [dict(kind="human", argv=[], why=REVIEW)], "expected a human review")
    result = env["result"]
    e124.check_plan(result, digest)
    fields = {"kind", "measurand", "profile_sha256", "basis", "evidence", "knowledge", "incumbent",
              "rate", "terms", "cases", "lambda_certified", "action", "assumptions"}
    require(set(result) - {"example", "plan"} == fields and result["action"] is None
            and result["lambda_certified"] is False and result["kind"] == "set"
            and result["measurand"] == "annual_displacement_comparison"
            and result["profile_sha256"] == "sha256:" + digest, "wrong annual profile or decision boundary")
    require(result["knowledge"] == dict(availability=dict(state="observed"), freshness=dict(state="current"),
                                         consistency=dict(state="consistent"), visibility=dict(state="visible"),
                                         estimation="estimated")
            and result["evidence"] == {"class": "derived", "derivation": "special.annual.displacement"},
            "wrong derivation or knowledge status")
    require(result["basis"] == dict(value="ContributionPerCy", volume="placed", regime="lifetime",
                                     valued_at=cut[:10], year_basis="reporting",
                                     prices="real USD at the valuation date", timing="end of each reporting year")
            and result["assumptions"] == ASSUMPTIONS, "wrong timing assumptions")
    terms = dict(offer=quantity(q["tons_per_year"], ("st/yr", "as_stated")),
                 duration=quantity(q["years"], YEAR),
                 price=quantity(q["price_per_st"], ("USD/st", "external")),
                 variable_cost=quantity(q["variable_cost_per_st"], ("USD/st", "all_in")),
                 displaced_contribution=quantity(q["displaced_contribution_per_cy"], ("USD/cy", USD[1])))
    require(result["terms"] == terms and result["incumbent"] == quantity(flow, ("cy/yr", "placed"))
            and result["rate"] == quantity(q["rate"], ("ratio", "real_annual")), "wrong timing inputs")
    pairs = [(life, d) for life in sorted({lives[0], lives[-1]}) for d in sorted(set(densities))]
    cases = result["cases"]
    require(isinstance(cases, list) and len(cases) == len(pairs), "wrong number of life and density endpoints")
    checked = [compare_case(c, q, flow, life, density, cut)
               for c, (life, density) in zip(cases, pairs, strict=True)]
    return dict(profile_sha256=digest, quote_sha256=sha256(answer).hexdigest(), as_of=cut,
                annual_cy=e124.decimal(annual_cy), timing=checked, lambda_certified=False, action=None)
