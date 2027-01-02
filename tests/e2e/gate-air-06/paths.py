"""Independent one-year KA-WST-86 oracle for GATE-AIR-06 (Python 3.11+ and SciPy).

From the repository root, pipe ka_select --value KA-WST-86 1 into
python3 -I -B tests/e2e/gate-air-06/paths.py --check. Use --challenge
to also corrupt each reported field in turn. --reference-only exercises
the LP alone. No mode signs a run or certifies a multi-period network.
"""
import argparse
from dataclasses import dataclass
from fractions import Fraction as Q
from hashlib import sha256
import json
from math import isclose, lcm
from pathlib import Path
import sys
import tomllib


ID = "KA-WST-86"
FIXTURE = "sha256:b2d82f652e9988f7cb76bca47648185231d83b9c8c5688dc1f2169772ff4088e"
FLAGS = """
execution_authorized regulatory_compliance_claim engineering_signoff capacity_disclosure_claim
emissions_report_claim waste_acceptance_determination competition_law_clearance_claim
billing_entitlement_determination
""".split()


def require(ok, message):
    if not ok:
        raise ValueError(message)


def load_case():
    ka = Path("registries/ka.toml")
    rows = tomllib.loads(ka.read_text(encoding="utf-8"))["ka"]
    row, = [r for r in rows if r["id"] == ID]
    rev, = row["revision"]
    require(row["module"] == "fwaste-disposal::lambda" and row["milestone"] == "M1"
            and type(rev["revision"]) is int and rev["revision"] == 1,
            "expected the one-period M1 fixture at revision 1")
    lines = [s.split() for s in ka.with_suffix(".lock").read_text(encoding="utf-8").splitlines()
             if s.split()[:1] == [ID]]
    parts = {"r1": ["ruling", "text"], "r1.units": ["units"],
             "r1.fixture": ["inputs", "expected", "runner"]}
    require(len(lines) == len(parts), "unexpected KA-86 lock entries")
    for part, fields in parts.items():
        item = {"id": ID, "part": part, **{field: rev[field] for field in fields}}
        raw = json.dumps(item, ensure_ascii=False, sort_keys=True, separators=(",", ":")).encode()
        digest = "sha256:" + sha256(b"fwaste\0ka_part\0v1\0" + raw).hexdigest()
        require([ID, part, digest] in lines, f"lock mismatch for {part}")
        if part == "r1.fixture":
            require(digest == FIXTURE, "different LP fixture at revision 1")
    require(rev["units"] == "st/yr, cy, USD/cy", "unexpected basis")
    return rev


@dataclass(frozen=True)
class Solution:
    tons: tuple
    cost: Q
    low: Q
    high: Q | None
    scarcity: tuple
    dual: Q
    per_cy: Q
    upper_per_cy: Q | None


def solve(lp, costs, density, limits, demand):
    """Enter own capacity in yards. HiGHS returns its derivative in USD/cy."""
    yards, transfer, rival = limits
    cap = (yards * density, transfer, rival)
    result = lp(list(map(float, costs)),
                A_ub=[[float(1 / density), 0, 0], [0, 1, 0], [0, 0, 1]],
                b_ub=list(map(float, limits)), A_eq=[[1, 1, 1]],
                b_eq=[float(demand)], bounds=(0, None), method="highs")
    if demand > sum(cap):
        require(not result.success and result.status == 2, "expected HiGHS infeasible")
        return None
    require(result.success and result.status == 0, f"HiGHS status {result.status}")

    # At a vertex all but at most one flow sit on bounds. The balance
    # equation puts the last flow on this same exact input lattice.
    scale = lcm(*(x.denominator for x in (*cap, demand)))
    flow = tuple(Q(round(float(x) * scale), scale) for x in result.x)
    require(all(abs(float(x) - y) < 1e-7 for x, y in zip(flow, result.x, strict=True)),
            "solution outside the input lattice")
    edges = list(zip(flow, cap, costs, strict=True))
    require(sum(flow) == demand and all(0 <= x <= b for x, b, _ in edges), "infeasible flow")
    total = sum(x * c for x, _, c in edges)
    require(isclose(float(total), result.fun, rel_tol=0, abs_tol=1e-6), "objective mismatch")

    # An occupied route bounds the demand dual below. A route with
    # headroom bounds it above. Prove both ends, even when HiGHS chose
    # another point in the interval. All three capacities are positive.
    low = max(c for x, _, c in edges if x > 0)
    high = min((c for x, b, c in edges if x < b), default=None)
    require(high is None or low <= high, "empty dual interval")

    def certificate(mu):
        multipliers = tuple(max(Q(), mu - c) for c in costs)
        for (x, b, c), price in zip(edges, multipliers, strict=True):
            reduced = c + price - mu
            require(price >= 0 and reduced >= 0, "dual infeasible")
            require(price * (b - x) == x * reduced == 0, "complementary slackness")
        dual = mu * demand - sum(p * b for p, b in zip(multipliers, cap, strict=True))
        require(dual == total, "nonzero gap")
        return multipliers, dual, multipliers[0] * density

    prices, dual, lower = certificate(low)
    upper = None if high is None else certificate(high)[2]
    marginal = -float(result.ineqlin.marginals[0])
    require(marginal >= float(lower) - 0.01 and (upper is None or marginal <= float(upper) + 0.01),
            "HiGHS derivative outside exact price interval")
    return Solution(flow, total, low, high, prices, dual, lower, upper)


def reference(lp, rev):
    p = {key: Q(value) for key, value in rev["inputs"].items()}
    density, yards = p["own_st_per_cy"], p["synthetic_own_cy"]
    transfer, rival = p["transfer_limit_st"], p["synthetic_rival_limit_st"]
    costs = (p["own_cost_per_st"], p["transfer_per_st"] - p["haul_saving_per_st"],
             p["synthetic_rival_per_st"])
    threshold = density * yards + transfer
    demands = dict(slack=density * yards - 1, below=threshold - 1, kink=threshold,
                   crossing=threshold - density / 2, above=threshold + 1, exhausted=threshold + rival)
    states = {}
    for name, demand in demands.items():
        base, less, more = (solve(lp, costs, density, (yards + h, transfer, rival), demand)
                            for h in (0, -1, 1))
        require(base is not None and more is not None and (less is None) == (name == "exhausted"),
                f"unexpected feasibility for {name}")
        minus = None if less is None else less.cost - base.cost
        plus = more.cost - base.cost
        # A full yard can span two marginal regimes. Check the weighted
        # change in that case and both one-sided prices at the kink.
        require(plus == -base.per_cy, f"{name} wrong sign for added capacity")
        if name == "crossing":
            require(minus == (base.per_cy + less.per_cy) / 2 and minus > -plus,
                    "missing breakpoint inside the lost yard")
        else:
            require(minus == base.upper_per_cy, f"{name} wrong value of lost capacity")
        states[name] = (demand, base, minus, plus)

    below, above, kink = states["below"], states["above"], states["kink"]
    numbers = dict(below_per_cy=below[1].per_cy, above_per_cy=above[1].per_cy,
                   kink_plus_one_usd=kink[3], kink_minus_one_usd=kink[2],
                   below_minus_one_usd=below[2], above_plus_one_usd=above[3],
                   gap_usd=max(abs(s.cost - s.dual) for _, s, _, _ in states.values()))
    require({k: Q(v) for k, v in rev["expected"].items()} == numbers,
            "published values disagree with HiGHS and the exact certificates")
    return costs, density, yards, transfer, rival, states


def match(got, expected, path):
    """Require exact values and shape, including false vs 0 and reduced fractions."""
    if isinstance(expected, Q):
        expected = {"num": str(expected.numerator), "den": str(expected.denominator)}
    if isinstance(expected, dict):
        require(type(got) is dict and got.keys() == expected.keys(), f"{path} fields")
        for key, value in expected.items():
            match(got[key], value, f"{path}.{key}")
    elif isinstance(expected, (tuple, list)):
        require(type(got) is list and len(got) == len(expected), f"{path} length")
        for i, value in enumerate(expected):
            match(got[i], value, f"{path}[{i}]")
    else:
        require(type(got) is type(expected) and got == expected, f"{path} mismatch")


def compare(rows, rev, oracle):
    costs, density, yards, transfer, rival, states = oracle
    require(type(rows) is list and len(rows) == 1, "select just KA-WST-86 1")
    row = rows[0]
    require(type(row) is dict and "exact" in row, "no exact certificate")
    match({k: v for k, v in row.items() if k != "exact"},
          dict(id=ID, revision=1, inputs=rev["inputs"], actual=rev["expected"],
               expected=rev["expected"], synthetic=True, signed=False, matches=True,
               no_claim=dict.fromkeys(FLAGS, False)), "row")
    detail = row["exact"]
    require(type(detail) is dict and "states" in detail, "missing LP states")
    match({k: v for k, v in detail.items() if k != "states"},
          dict(paths=["own", "transfer", "rival"],
               basis="one reporting year, USD per short ton, capacity in placed cubic yards",
               scope="one continuous demand with synthetic competitor cost, own capacity and demand scenarios"),
          "exact")
    reported = detail["states"]
    require(type(reported) is dict and reported.keys() == states.keys(), "wrong demand cases")
    for name, (demand, sol, minus, plus) in states.items():
        network = dict(demand_st=demand, own_st_per_cy=density, transfer_limit_st=transfer,
                       rival_limit_st=rival, cost_per_st=costs)
        witness = dict(placed_st=sol.tons, cost_usd=sol.cost, demand_price_per_st=sol.low,
                       scarcity_per_st=sol.scarcity)
        prices = dict(witness=witness, min_per_cy=sol.per_cy, max_per_cy=sol.upper_per_cy,
                      max_demand_price_per_st=sol.high, minus_one_usd=minus, plus_one_usd=plus)
        match(reported[name], dict(network=network, own_cy=yards, prices=prices, dual_usd=sol.dual,
                                  nonunique=sol.low != sol.high), name)


def distinct(pairs):
    mapping = dict(pairs)
    require(len(mapping) == len(pairs), "duplicate JSON field")
    return mapping


def decode(raw):
    def invalid(_):
        raise ValueError("floating-point JSON")
    require(len(raw) <= 262144, "oversize answer")
    return json.loads(raw.decode("utf-8"), object_pairs_hook=distinct,
                      parse_float=invalid, parse_constant=invalid)


def challenge(rows, rev, oracle):
    """Try one change to each leaf of the already checked native answer."""
    def mutate(obj):
        for key, value in (obj.items() if isinstance(obj, dict) else enumerate(obj)):
            if type(value) in (dict, list):
                yield from mutate(value)
                continue
            obj[key] = 0 if value is None or type(value) is bool else None
            try:
                compare(rows, rev, oracle)
            except ValueError:
                yield 1
            else:
                raise ValueError("changed field accepted")
            finally:
                obj[key] = value
    count = sum(mutate(rows))
    for raw in (b'[{"matches":true,"matches":true}]', b'[] []', b'[NaN]', b'[1.0]'):
        try:
            decode(raw)
        except ValueError:
            count += 1
        else:
            raise ValueError("invalid wire input accepted")
    compare(rows, rev, oracle)
    return count


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    options = parser.add_mutually_exclusive_group(required=True)
    for flag in ("--reference-only", "--check", "--challenge"):
        options.add_argument(flag, action="store_true")
    args = parser.parse_args()
    try:
        from scipy import __version__
        from scipy.optimize import linprog
        rev = load_case()
        oracle = reference(linprog, rev)
        summary = {}
        for name, (demand, sol, minus, plus) in oracle[-1].items():
            summary[name] = dict(demand_st=str(demand), cost_usd=str(sol.cost),
                                 min_per_cy=str(sol.per_cy),
                                 max_per_cy=None if sol.upper_per_cy is None else str(sol.upper_per_cy),
                                 minus_one_usd=None if minus is None else str(minus),
                                 plus_one_usd=str(plus))
        challenged = 0
        if not args.reference_only:
            rows = decode(sys.stdin.buffer.read(262145))
            compare(rows, rev, oracle)
            if args.challenge:
                challenged = challenge(rows, rev, oracle)
        print(json.dumps(dict(id=ID, fixture=FIXTURE, scipy=__version__, method="highs",
                              native_checked=not args.reference_only, challenged=challenged,
                              signed=False, states=summary), sort_keys=True))
        return 0
    except (ImportError, ValueError, KeyError, TypeError, ArithmeticError,
            OSError, RuntimeError) as problem:
        print(json.dumps(dict(refusals=[dict(code="FWASTE-REF-531", why=str(problem))],
                              next_actions=["Check the KA-86 locks, the SciPy installation and "
                                            "the output of ka_select --value KA-WST-86 1."])))
        return 8


if __name__ == "__main__":
    sys.exit(main())
