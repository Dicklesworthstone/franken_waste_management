"""Offline sensitivity of a BD-084a profile to lifetime evidence. No acceptance authority."""
from datetime import datetime
from fractions import Fraction
from hashlib import sha256
import json
from math import ceil, floor
from pathlib import Path
import re
import unicodedata

import measurement


LIMIT = 64 * 1024
AMOUNTS = ("tons_per_year", "price_per_st", "variable_cost_per_st", "displaced_contribution_per_cy", "rate")
FLAGS = {"execution_authorized", "regulatory_compliance_claim", "engineering_signoff",
         "capacity_disclosure_claim", "emissions_report_claim", "waste_acceptance_determination",
         "competition_law_clearance_claim", "billing_entitlement_determination"}


class Rule(ValueError):
    def __init__(self, code, remedy):
        super().__init__(remedy)
        self.code = f"FWASTE-REF-{code}"


class QuoteMismatch(ValueError):
    pass


class ConflictingLife(ValueError):
    def __init__(self, lives, reading, error):
        self.profile = [lives[0], lives[-1]]
        self.observation = [reading-error, reading+error]
        super().__init__("the reported lifetime interval does not intersect the profile")


def document(raw, *, limit=LIMIT):
    def distinct(pairs):
        result = dict(pairs)
        if len(result) != len(pairs):
            raise ValueError("duplicate JSON key")
        return result

    def number(token):
        # The only numeric token on either wire is the successful envelope exit.
        if token != "0":
            raise ValueError("use decimal strings for E124 quantities")
        return 0

    if len(raw) > limit:
        raise ValueError(f"expected at most {limit // 1024} KiB of JSON")
    try:
        obj = json.loads(raw.decode("utf-8"), object_pairs_hook=distinct, parse_int=number,
                         parse_float=number, parse_constant=number)
    except (UnicodeError, json.JSONDecodeError, RecursionError) as exc:
        raise ValueError("expected one UTF-8 JSON object") from exc
    if not isinstance(obj, dict):
        raise ValueError("expected a JSON object")
    return obj


def amount(text, field):
    if (not isinstance(text, str) or not re.fullmatch(r"(0|[1-9][0-9]{0,38})(\.[0-9]{1,18})?", text)
            or int(text.replace(".", "")) >= 2**127):
        raise ValueError(f"{field} requires a canonical nonnegative decimal string within i128 and scale 18")
    return Fraction(text)


def years(text, field):
    if not isinstance(text, str) or not re.fullmatch(r"0|[1-9][0-9]{0,2}", text) or int(text) > 200:
        raise ValueError(f"{field} requires a whole year string from 0 through 200")
    return int(text)


def interval(obj, key, parse):
    pair = obj[key]
    if not isinstance(pair, dict) or set(pair) != {"lo", "hi"}:
        raise ValueError(f"{key} requires lo and hi")
    lo, hi = parse(pair["lo"], key), parse(pair["hi"], key)
    if hi < lo:
        raise ValueError(f"reversed {key} interval")
    return lo, hi


def profile(raw):
    p = document(raw)
    fields = {*AMOUNTS, "format", "id", "displaced_basis", "years", "auf_st_per_cy", "life_years"}
    if (set(p) - {"determination", "objective"} != fields
            or p["format"] != "fwaste.special_waste_profile.v1"
            or not isinstance(p["id"], str) or not re.fullmatch("[a-z0-9-]+", p["id"])):
        raise ValueError("expected a complete fwaste.special_waste_profile.v1 with a lowercase ID")
    if "determination" not in p:
        raise Rule(808, "Screen the waste and provide a profile determination before pricing.")
    if (not isinstance(p["determination"], str) or not p["determination"].strip()
            or re.search(r"[\ud800-\udfff]", p["determination"])):
        raise ValueError("determination must be a nonblank string")
    objective = p.get("objective", "company_score")
    if not isinstance(objective, str):
        raise ValueError("objective must be a string")
    if objective != "company_score":
        raise Rule(174 if objective == "internalization_rate" else 185, "Use the company_score objective.")
    if p["displaced_basis"] == "gross":
        raise Rule(122, "Restate both sides on contribution per cubic yard.")
    if p["displaced_basis"] != "contribution":
        raise ValueError("expected displaced_basis contribution")
    q = {key: amount(p[key], key) for key in AMOUNTS}
    q["years"] = years(p["years"], "years")
    lo, hi = interval(p, "auf_st_per_cy", amount)
    first, last = interval(p, "life_years", years)
    if not all((lo, q["tons_per_year"], q["years"], q["price_per_st"], q["displaced_contribution_per_cy"])):
        raise ValueError("positive AUF, tons, years, price and displaced contribution required")
    return p, q, (lo, hi), range(first, last + 1)


def decimal(text):
    return text.rstrip("0").rstrip(".") if "." in text else text


def money(cents):
    sign = "-" if cents < 0 else ""
    return f"{sign}{abs(cents) // 100}.{abs(cents) % 100:02}"


def rounded_life(q, density, last, pv_tons):
    """Compare the unrounded root to half hundredths without a logarithm or binary float."""
    offer = (q["price_per_st"] - q["variable_cost_per_st"]) * pv_tons
    displaced = q["tons_per_year"] * q["years"] * q["displaced_contribution_per_cy"] / density
    # T* = (m + 1/2) / 100 iff (1+r)^(2m+1) = (displaced/offer)^200.
    target = (displaced / offer) ** 200
    lo, hi = 0, last * 100
    while lo < hi:
        m = (lo + hi) // 2
        at_half = (1 + q["rate"]) ** (2*m + 1)
        if at_half < target or (at_half == target and m % 2):
            lo = m + 1
        else:
            hi = m
    return f"{lo // 100}.{lo % 100:02d}"


def quote_actions(terms):
    """Reconstruct the human advice from the profile, without trusting a card's stated flip."""
    def human(why):
        return dict(kind="human", argv=[], why=why)

    prices, q, densities, lives, low, high, pv_tons = terms
    worst, best = low[lives[0]], high[lives[-1]]
    if worst > 0:
        return []
    price = money(prices["first_strictly_positive_price_cents_per_st"])
    counter = human(f"Counter at ${price}/st or more for positive net value across every stated life and density.")
    if best < 0:
        return [counter]
    if worst == best == 0:
        review = "The offer breaks even throughout the stated ranges. Review the price before deciding."
    elif worst == 0 or best == 0:
        review = "An endpoint breaks even. The stated range does not contain both a strict gain and a strict loss."
    elif densities[0] != densities[1]:
        if q["rate"] == 0 or len(lives) == 1:
            review = "The sign depends on placed density. Verify the tons per cubic yard and quote again."
        else:
            review = "Check placed density and remaining life together. Quote again with the supported bounds."
    else:
        years = rounded_life(q, densities[0], lives[-1], pv_tons)
        review = (f"Check remaining life against T* = {years} yr. The displayed threshold is rounded. "
                  "Requote with the supported bounds.")
    return [human(review), counter]


def check_plan(card, profile_digest):
    pin = f"sha256:{profile_digest}"
    if "plan" in card:
        plan = card["plan"]
        if (not isinstance(plan, dict) or plan.get("commit_supported") is not False
                or plan != dict(verbs=["quote.special"], admissions=[], effects=[],
                                commit_supported=False, profile_sha256=pin)):
            raise QuoteMismatch("expected a read-only quote plan pinned to these exact profile bytes")
    if "example" in card:
        example = Path(__file__).resolve().parents[2] / "tests/e2e/gate-decide-01-m0-arm/e124.json"
        if (card["example"] != dict(name="fwaste:example/e124", scope="synthetic", profile_sha256=pin)
                or sha256(example.read_bytes()).hexdigest() != profile_digest):
            raise QuoteMismatch("the quote's synthetic example differs from the bundled profile")


def check_components(card, q, densities, pv_tons):
    # Historical price-only comparisons did not include these supporting rows.
    if not {"annuity_factor", "airspace_cy", "offer_pv", "displaced_value",
            "quantity_claims", "plan", "example"}.intersection(card):
        return

    def tight(lo, hi):
        return dict(lo=money(floor(lo*100)), hi=money(ceil(hi*100)))

    annuity = pv_tons / q["tons_per_year"]
    lower, upper = floor(annuity * 10**8), ceil(annuity * 10**8)
    def factor_text(ticks):
        whole, rest = divmod(ticks, 10**8)
        return f"{whole}.{rest:08}"

    factor = dict(lo=factor_text(lower), hi=factor_text(upper))
    offer = pv_tons * (q["price_per_st"] - q["variable_cost_per_st"])
    tons = q["tons_per_year"] * q["years"]
    small, large = tons / densities[1], tons / densities[0]
    value = q["displaced_contribution_per_cy"]
    if (card.get("annuity_factor") != factor or card.get("offer_pv") != tight(offer, offer)
            or card.get("airspace_cy") != tight(small, large)
            or card.get("displaced_value") != tight(small * value, large * value)):
        raise QuoteMismatch("quote annuity, offer PV, airspace or displaced contribution differs from the profile")


PORTABLE = ("Reopen this quote with the same profile and caller at the reviewed time. "
            "Use your authorized local files.")


def portable_card(env, annual_cy):
    """Validate a printed portable read before comparing its original card and human advice."""
    plan = dict(env["result"]["plan"])
    pin = plan.pop("read_pin")
    actions = env["next_actions"]
    if (not isinstance(pin, str) or not isinstance(actions, list) or not actions
            or not isinstance(actions[0], dict) or not isinstance(argv := actions[0].get("argv"), list)
            or not all(isinstance(word, str) for word in argv)
            or actions[0] != dict(kind="cmd", argv=argv, why=PORTABLE) or argv[:1] != ["fwaste"]):
        raise QuoteMismatch("expected one printed portable quote command")
    rest = iter(argv[1:])
    bad = "unexpected portable quote command, path, caller or annual volume"

    def take(word):
        if next(rest, None) != word:
            raise QuoteMismatch(bad)

    def filename(flag):
        token = next(rest, "")
        if token == flag:
            value = next(rest, "")
            if value.startswith("--") or value == "-h":
                raise QuoteMismatch(bad)
        elif token.startswith(flag + "="):
            value = token[len(flag) + 1:]
            if not value.startswith("--") and value != "-h":
                raise QuoteMismatch(bad)
        else:
            raise QuoteMismatch(bad)
        if flag == "--profile" and value == "fwaste:example/e124":
            return value
        if (not value.strip() or value in (".", "..")
                or re.search(r"[/\\:<>\x00-\x1f\x7f-\x9f]", value)):
            raise QuoteMismatch(bad)
        return value

    if argv[1:2] == ["--world"]:
        take("--world")
        take(env["world"])
    if env["principal"] is not None and filename("--principal") != env["principal"]:
        raise QuoteMismatch(bad)
    if env["mandate"] is not None:
        filename("--mandate")
    take("quote")
    take("special")
    flags = {}
    if annual_cy is not None:
        take("--annual-cy")
        take(annual_cy)
        flags["--annual-cy"] = annual_cy
    flags["--profile"] = filename("--profile")
    if (flags["--profile"] == "fwaste:example/e124") != ("example" in env["result"]):
        raise QuoteMismatch("unexpected portable example")
    if list(rest) != ["--read-pin", pin, "--as-of", env["as_of"]]:
        raise QuoteMismatch(bad)
    # Recreate the unhashed request and response. Only after this check
    # can the two existing numerical readers consume the ordinary card.
    original = dict(env, result=dict(env["result"], plan=plan), next_actions=actions[1:])
    fields = ("verb", "principal", "world", "mandate", "as_of", "result", "receipts", "next_actions")
    request = dict({k: original[k] for k in fields}, args=[], flags=flags, argv=argv[:-4] + argv[-2:])
    try:
        text = json.dumps(request, sort_keys=True, separators=(",", ":"), ensure_ascii=False)
        if not unicodedata.is_normalized("NFC", text):
            raise QuoteMismatch("portable inputs must use NFC")
        checked = sha256(b"fwaste\0read_result\0v1\0" + text.encode("utf-8")).hexdigest()
    except UnicodeError as exc:
        raise QuoteMismatch(bad) from exc
    if pin != "sha256:" + checked:
        raise QuoteMismatch("portable command or reviewed quote differs from its pin")
    return original


def read_quote(raw, *, limit=LIMIT, annual_cy=None):
    """Shared read-only boundary for the decision card and annual comparison."""
    try:
        env = document(raw, limit=limit)
    except ValueError as exc:
        raise QuoteMismatch(str(exc)) from exc
    fields = {"fmt", "ok", "exit", "verb", "world", "mandate", "principal", "plan_digest", "as_of",
              "determinism", "result", "refusals", "next_actions", "receipts", "no_claim"}
    if (set(env) != fields or env["receipts"] != [] or env["plan_digest"] is not None
            or any(env[k] is not None and not isinstance(env[k], str) for k in ("principal", "mandate"))):
        raise QuoteMismatch("expected the complete read-only quote envelope")
    try:
        timestamp = datetime.strptime(env["as_of"], "%Y-%m-%dT%H:%M:%SZ")
    except (TypeError, ValueError) as exc:
        raise QuoteMismatch("expected quote as_of in UTC to the second") from exc
    if timestamp.isoformat() + "Z" != env["as_of"]:
        raise QuoteMismatch("noncanonical quote time")
    flags = env.get("no_claim")
    if (env.get("fmt") != "FMT-ENV-1" or env.get("verb") != "quote.special"
            or env.get("ok") is not True or type(env.get("exit")) is not int or env["exit"] != 0
            or env.get("world") != "sim" or env.get("determinism") != "bitwise"
            or env.get("refusals") != [] or not isinstance(flags, dict) or set(flags) != FLAGS
            or any(v is not False for v in flags.values())):
        raise QuoteMismatch("expected a successful simulation quote with all eight no-claim flags false")
    card = env.get("result")
    if not isinstance(card, dict):
        raise QuoteMismatch("missing special-waste card")
    if isinstance(card.get("plan"), dict) and "read_pin" in card["plan"]:
        return portable_card(env, annual_cy)
    return env


def compare_quote(raw, p, worst, best, prices, best_nonnegative):
    """Check the prices against caller-supplied corners, including the independent sweep oracle."""
    env = read_quote(raw)
    card = env["result"]
    inputs = {k: decimal(p[k]) for k in AMOUNTS if k != "displaced_contribution_per_cy"}
    inputs.update(years=p["years"], life_years=p["life_years"],
                  auf_st_per_cy={k: decimal(v) for k, v in p["auf_st_per_cy"].items()})
    lam = card.get("lambda")
    if (card.get("card") != "special_waste_acceptance" or card.get("profile") != p["id"]
            or card.get("inputs") != inputs or card.get("basis") != "ContributionPerCy"
            or card.get("criterion") != "UniformlyDominant" or not isinstance(lam, dict)
            or lam.get("certified") is not False or lam.get("per_cy") != decimal(p["displaced_contribution_per_cy"])):
        raise QuoteMismatch("quote inputs, profile, contribution basis or uncertified lambda differ")
    action = "accept" if worst > 0 else "reject" if best < 0 else None
    kind = "robust" if action else "indeterminate"
    verdict = f"robust_{action}" if action else kind
    actions = env.get("next_actions")
    if (card.get("kind") != kind or card.get("verdict") != verdict or "action" not in card
            or card["action"] != action or not isinstance(actions, list)
            or len(actions) != {None: 2, "accept": 0, "reject": 1}[action]
            or any(not isinstance(a, dict) or set(a) != {"kind", "argv", "why"}
                   or a.get("kind") != "human" or a.get("argv") != []
                   or not isinstance(a.get("why"), str) or not a["why"].strip() for a in actions)):
        raise QuoteMismatch("quote verdict, action or human review boundary differs")

    def tight(value):
        lo, hi = measurement.cents(value)
        return dict(lo=money(lo), hi=money(hi))

    if card.get("net_pv") != dict(worst=tight(worst), best=tight(best)):
        raise QuoteMismatch("quote net PV differs from tight outward cents")
    strict_price = money(prices["first_strictly_positive_price_cents_per_st"])
    nonnegative = money(prices["first_nonnegative_price_cents_per_st"])
    explicit = "first_profitable_price_per_st" in card
    # Historical quotes used one field for the counter. Still hold that
    # counter to the strict test, including at exact-cent equality.
    counter_key = "first_profitable_price_per_st" if explicit else "robust_accept_price_per_st"
    if card.get(counter_key) != strict_price:
        raise QuoteMismatch("quote price differs from the first cent with strictly positive worst net PV")
    if explicit and card.get("robust_accept_price_per_st") != nonnegative:
        raise QuoteMismatch("quote price differs from the first cent with nonnegative worst net PV")
    loss_key = "never_accept_at_or_below_per_st"
    if explicit or loss_key in card:
        last_loss = money(best_nonnegative - 1) if best_nonnegative > 1 else None
        if loss_key not in card or card[loss_key] != last_loss:
            raise QuoteMismatch("quote price differs from the last positive cent with strictly negative best net PV")
    if not explicit and {"plan", "example", "quantity_claims"}.intersection(card):
        raise QuoteMismatch("expected separate break-even and profitable prices on a current card")
    return card, actions


def payoffs(q, lives, auf):
    return measurement.payoffs(lives, auf, q["rate"], q["tons_per_year"], q["years"],
                               q["price_per_st"], q["variable_cost_per_st"],
                               q["displaced_contribution_per_cy"])


def price_bounds(q, worst, pv_tons):
    # At exact-cent equality the minimum nonnegative price and the first
    # strictly positive counter differ by one cent. Compare before rounding.
    threshold = (q["price_per_st"] - worst / pv_tons) * 100
    return dict(first_nonnegative_price_cents_per_st=ceil(threshold),
                first_strictly_positive_price_cents_per_st=floor(threshold) + 1)


def observation(q, lives, low, high, pv_tons, reading, error):
    if type(reading) is not int or type(error) is not int or not 0 <= error <= 6:
        raise ValueError("supply an integer reading and a maximum error of 0 through 6 years")
    first, last = max(lives[0], reading-error), min(lives[-1], reading+error)
    if first > last:
        raise ConflictingLife(lives, reading, error)
    # The survey reveals nothing about AUF. Extreme corners still bound all
    # feasible years and the whole continuous AUF interval.
    worst, best = low[first], high[last]
    return dict(reading_years=reading, error_years=error, feasible_life_years=[first, last],
                net_pv_cents=[floor(worst*100), ceil(best*100)],
                accept_regret_cents=measurement.cents(max(0, -worst)),
                reject_regret_cents=measurement.cents(max(0, best)),
                minimax_regret_cents=measurement.cents(measurement.cell_regret(worst, best)),
                sign="positive" if worst > 0 else "negative" if best < 0 else "unresolved",
                **price_bounds(q, worst, pv_tons))


def valuation(raw, quote=None):
    """Compute the quote once. Retain exact payoff columns for downstream evidence analysis."""
    p, q, densities, lives = profile(raw)
    low, high = (payoffs(q, lives, auf) for auf in densities)
    worst, best = low[lives[0]], high[lives[-1]]
    discount = 1 / (1 + q["rate"])
    pv_tons = q["tons_per_year"] * sum(discount**k for k in range(1, q["years"] + 1))
    prices = price_bounds(q, worst, pv_tons)
    result = dict(measurement.lifetime_table(low, high), profile=p["id"], profile_sha256=sha256(raw).hexdigest(),
                  quote_sha256=sha256(quote).hexdigest() if quote is not None else None,
                  worst_cents=measurement.cents(worst), best_cents=measurement.cents(best),
                  **prices, lambda_certified=False, action=None, execution_authorized=False,
                  waste_acceptance_determination=False)
    terms = result, q, densities, lives, low, high, pv_tons
    if quote is not None:
        best_nonnegative = price_bounds(q, best, pv_tons)["first_nonnegative_price_cents_per_st"]
        card, actions = compare_quote(quote, p, worst, best, prices, best_nonnegative)
        check_plan(card, result["profile_sha256"])
        check_components(card, q, densities, pv_tons)
        if "first_profitable_price_per_st" in card and actions != quote_actions(terms):
            raise QuoteMismatch("the quoted counter or proposed measurement differs from the supported human review")
    return terms


def analyze(raw, quote=None, *, reading=None, error=None):
    result, q, _, lives, low, high, pv_tons = valuation(raw, quote)
    if reading is not None or error is not None:
        result["observation"] = observation(q, lives, low, high, pv_tons, reading, error)
    return result
