"""BD-203's two valuations. Only the public offer and the ticket's point density coincide."""
from fractions import Fraction
from hashlib import sha256
import json
from pathlib import Path
import sys
import tomllib

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path[:0] = [str(HERE.parent / "bd-238"), str(HERE.parent / "bd-027")]
import check_trace
import replay as prices
from replay import canonical, e124

PROFILE = ROOT / "tests/e2e/gate-decide-01-m0-arm/e124.json"
# Exercise both sides of each endpoint, a flat tie and a density-only flip.
CASES = ("flat-8499", "flat-8500", "flat-8501", "density-7000", "normal-3021",
         "normal-3022", "normal-6177", "normal-6178", "common-8500", "tiny-1")
ACTIVE = {"01": 2, "02": 1, "03": 1, "60": 2, "61": 2, "61b": 1, "61c": 1, "62": 2, "66": 1}


def require(ok, message):
    if not ok:
        raise ValueError(message)


def digest(raw):
    return "sha256:" + sha256(raw).hexdigest()


def known_answers(register, lock):
    """Pin text, units and executable inputs to their respective ADR-VER-06 lock parts."""
    pins = {}
    for line in lock.splitlines():
        if line.strip() and not line.lstrip().startswith("#"):
            name, key, value = line.split()
            require((name, key) not in pins, "repeated KA lock part")
            pins[name, key] = value
    selected = {}
    for row in tomllib.loads(register)["ka"]:
        name = row["id"]
        suffix = name.removeprefix("KA-WST-")
        if suffix not in ACTIVE:
            continue
        revision = ACTIVE[suffix]
        r = row["revision"][-1]
        require(name == "KA-WST-" + suffix and suffix not in selected
                and type(r["revision"]) is int and r["revision"] == revision,
                f"{name} must select revision {revision}")
        for ending, fields in (("", "ruling text"), (".units", "units"), (".fixture", "inputs expected runner")):
            part = f"r{revision}{ending}"
            payload = dict(id=name, part=part, **{k: r[k] for k in fields.split()})
            require(pins[name, part] == digest(b"fwaste\0ka_part\0v1\0" + canonical(payload)),
                    f"{name} {part} differs from the KA lock")
        selected[suffix] = r
    require(selected.keys() == ACTIVE.keys(), "missing active units or E124 known answer")
    return selected


def check_fixtures(raw, ticket, ka):
    """Reprice the offer without using the ticket's gross margin as a discounted cash flow."""
    p = json.loads(raw)
    common = {k: p[k] for k in ("tons_per_year", "years", "price_per_st", "variable_cost_per_st",
                                "displaced_contribution_per_cy", "rate")}
    common["auf_st_per_cy"] = p["auf_st_per_cy"]["lo"]
    for case in ("60", "61", "61b", "61c", "62"):
        inputs = ka[case]["inputs"]
        expected = common if case != "60" else dict(common, rate="0")
        require(all(inputs[key] == value for key, value in expected.items()),
                f"the E124 example disagrees with KA-WST-{case}")
    lives = p["life_years"]
    cuts = ka["61b"]["inputs"]
    require(lives == dict(lo=cuts["life_a"], hi=cuts["life_c"])
            and p["auf_st_per_cy"]["hi"] == common["auf_st_per_cy"], "changed life or density range")
    offer, auf = ticket["offer"], ticket["auf"]
    tons = int(p["tons_per_year"]) * int(p["years"])
    point = Fraction(auf["point_st_per_cy"])
    require(offer == dict(st=str(tons), years=p["years"], price_usd_per_st=p["price_per_st"])
            and point == Fraction(common["auf_st_per_cy"])
            and str(tons / point) == ka["60"]["expected"]["airspace_cy"]
            and ticket["lambda"]["hi_usd_per_cy"] == p["displaced_contribution_per_cy"],
            "different ticket mass, price, years, point density or displacement bound")
    # Each debit is mass / density. The larger density gives the smaller debit.
    lo = Fraction(tons, 1) / Fraction(auf["hi_st_per_cy"])
    hi = Fraction(tons, 1) / Fraction(auf["lo_st_per_cy"])
    require(ticket["e124_point"] == dict(airspace_cy=e124.money(int(tons / point * 100)),
                                        revenue_usd_per_cy=e124.money(int(point * int(offer["price_usd_per_st"]) * 100)))
            and ticket["revenue_usd"] == e124.money(tons * int(offer["price_usd_per_st"]) * 100),
            "ticket point or gross revenue differs from the common offer")
    require(lo < tons / point < hi and ticket["airspace_cy"] == dict(
        lo=e124.money(int(lo * 100)), hi=e124.money(-(-hi * 100 // 1))),
        "the ticket must round the range outwards")
    require(ticket["lambda"]["certified"] is False and ticket["result"]["kind"] == "indeterminate",
            "the ticket cannot certify a point decision")
    _, q, _, life, low, _, pv_tons = e124.valuation(raw)
    flat = e124.valuation(canonical(dict(p, rate="0")))
    require(flat[4][life[0]] == flat[4][life[-1]] == int(ka["60"]["expected"]["net"]),
            "the zero-rate quote differs from the reviewed contribution")
    require(low[life[0]] < 0 < low[life[-1]]
            and e124.rounded_life(q, point, life[-1], pv_tons) == ka["61"]["expected"]["t_star_years"]
            and round(low[life[0]]) == int(ka["61b"]["expected"]["net_life_a"])
            and round(low[life[-1]]) == int(ka["61b"]["expected"]["net_life_c"]),
            "the quoted endpoints do not straddle the reviewed break-even life")
    for case, field, value in (("61c", "rate", "t_star_rate"), ("62", "auf", "price_auf")):
        for key in ("a", "b", "c") if case == "62" else ("a", "b"):
            inp = ka[case]["inputs"][f"{field}_{key}"]
            d = Fraction(inp) if case == "62" else point
            modified = dict(p, auf_st_per_cy=dict(lo=inp, hi=inp)) if case == "62" else dict(p, rate=inp)
            result, q, _, _, _, _, pv_tons = e124.valuation(canonical(modified))
            answer = (e124.money(result["first_strictly_positive_price_cents_per_st"])
                      if case == "62" else e124.rounded_life(q, d, 40, pv_tons))
            require(answer == ka[case]["expected"][f"{value}_{key}"], f"KA-WST-{case} {key} differs")


def offers():
    raw = PROFILE.read_bytes()
    ka = known_answers((ROOT / "registries/ka.toml").read_text(), (ROOT / "registries/ka.lock").read_text())
    check_fixtures(raw, json.loads((ROOT / check_trace.PATH).read_bytes()), ka)
    by_name = {name: canonical(p) for name, p, _ in prices.cases()}
    return {"example": raw, "unapproved": by_name["unapproved"], "approved": raw, "offer": raw,
            **{name: by_name[name] for name in CASES}}
