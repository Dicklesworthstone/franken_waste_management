"""Offline sensitivity of a BD-084a profile to lifetime evidence. No acceptance authority."""
from datetime import datetime
from fractions import Fraction
from hashlib import sha256
import json
from math import floor
import re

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


def document(raw):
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

    if len(raw) > LIMIT:
        raise ValueError("expected at most 64 KiB of JSON")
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


def compare_quote(raw, p, worst, best, strict_price):
    """Check only the fields consumed here. Do not authenticate the envelope or trust a stated flip."""
    try:
        env = document(raw)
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
    if card.get("robust_accept_price_per_st") != money(strict_price):
        raise QuoteMismatch("quote price differs from the first cent with strictly positive worst net PV")


def analyze(raw, quote=None):
    p, q, densities, lives = profile(raw)
    low, high = (measurement.payoffs(lives, density, q["rate"], q["tons_per_year"], q["years"],
                                     q["price_per_st"], q["variable_cost_per_st"],
                                     q["displaced_contribution_per_cy"]) for density in densities)
    worst, best = low[lives[0]], high[lives[-1]]
    # At an exact-cent break-even the quote must move one more cent to be strictly positive.
    discount = 1 / (1 + q["rate"])
    pv_tons = q["tons_per_year"] * sum(discount**k for k in range(1, q["years"] + 1))
    strict_price = floor((q["price_per_st"] - worst / pv_tons) * 100) + 1
    if quote is not None:
        compare_quote(quote, p, worst, best, strict_price)
    return dict(measurement.lifetime_table(low, high), profile=p["id"], profile_sha256=sha256(raw).hexdigest(),
                quote_sha256=sha256(quote).hexdigest() if quote is not None else None,
                worst_cents=measurement.cents(worst), best_cents=measurement.cents(best),
                first_strictly_positive_price_cents_per_st=strict_price, lambda_certified=False,
                action=None, execution_authorized=False, waste_acceptance_determination=False)
