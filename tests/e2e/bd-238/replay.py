"""Compare the real special-waste card with rational corner values on both sides of each cent cut."""
from fractions import Fraction
from hashlib import sha256
import json
from math import ceil, floor
import os
from pathlib import Path
import shlex
import sys
from time import monotonic_ns
import uuid

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
# Both directories have a test_replay module. Keep discovery local after loading the reference.
_search_path = sys.path.copy()
sys.path[:0] = [str(HERE.parent), str(ROOT / "tools/decision_checks")]
try:
    import e124
    import harness
    from step_log import capture_steps, parse_step, step_candidate, worker_outputs
finally:
    sys.path[:] = _search_path

CUT = "2026-12-19T00:00:00Z"
INPUT = "python3 -I -B tests/e2e/bd-238/replay.py --input"
CLI = ["fwaste", "quote", "special", "--profile", "/dev/stdin", "--as-of", CUT, "--json"]
WASM = ["bun", "tests/e2e/bd-238/wasm.ts"]
REVIEW = dict(kind="human", argv=[], why=(
    "Ask the authorized waste acceptance reviewer for a determination on this profile. "
    "Only if approved, enter the approval reference in determination and request a new quote. "
    "A quote cannot approve waste."
))


def canonical(obj):
    return json.dumps(obj, sort_keys=True, ensure_ascii=False, separators=(",", ":")).encode()


def cases():
    base = json.loads((HERE.parent / "gate-decide-01-m0-arm/e124.json").read_bytes())
    yield "e124", base, 0
    # Change the horizon, density set, cost and discount independently.
    for label, n, lo, hi, rate, high, cost, value in (
            ("flat", 5, 8, 20, "0", "0.40", "5", "32"),
            ("density", 5, 8, 20, "0", "0.80", "5", "32"),
            ("normal", 5, 8, 20, "0.07", "0.40", "5", "32"),
            ("common", 1, 1, 1, "0.07", "0.40", "5", "32"),
            ("today", 1, 0, 10, "0.07", "0.40", "5", "32"),
            ("term", 200, 0, 200, "0", "0.40", "5", "32"),
            ("tail", 200, 0, 200, "0.25", "0.40", "5", "32"),
            ("tiny", 5, 8, 20, "0", "0.40", "0", "0.001"),
            ("wide", 3, 3, 12, "0.03", "0.85", "9.25", "17.5")):
        p = dict(base, rate=rate, years=str(n), life_years=dict(lo=str(lo), hi=str(hi)),
                 auf_st_per_cy=dict(lo="0.40", hi=high), variable_cost_per_st=cost,
                 displaced_contribution_per_cy=value)
        # Compute roots without rounded money, independently of the interval implementation.
        def root(t, d):
            b = 1 + Fraction(rate)
            annuity_at_t = sum(b ** (t - k) for k in range(1, n + 1))
            return 100 * (Fraction(cost) + n * Fraction(value) / (Fraction(d) * annuity_at_t))

        worst, best = root(lo, "0.40"), root(hi, high)
        cuts = ceil(worst), floor(worst) + 1, ceil(best)
        probes = {price for cut in cuts for price in (cut-1, cut) if price > 0}
        if label == "density":
            probes.add(7000)
        for price in sorted(probes):
            yield f"{label}-{price}", dict(p, price_per_st=e124.money(price)), 0
    yield "zero-value", dict(base, displaced_contribution_per_cy="0"), 2
    yield "unapproved", {k: v for k, v in base.items() if k != "determination"}, 3
    yield "restored", base, 0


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


def advice(profile, status):
    """The proposed actions come from the rational reference before either engine runs."""
    def human(why):
        return dict(kind="human", argv=[], why=why)

    if status == 2:
        return [human('"displaced_contribution_per_cy" is positive')]
    if status == 3:
        return [REVIEW]
    prices, q, densities, lives, low, high, pv_tons = e124.valuation(canonical(profile))
    worst, best = low[lives[0]], high[lives[-1]]
    if worst > 0:
        return []
    price = e124.money(prices["first_strictly_positive_price_cents_per_st"])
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


def planned(kind, name, profile, status):
    command = CLI if kind == "cli" else WASM
    row = dict(bead="BD-238", step=f"{kind}-{name}", verb="quote.special",
               command=f"{INPUT} {name} | {shlex.join(command)}", exit_code=status,
               refusal_codes=["FWASTE-REF-808"] if status == 3 else [], next_actions=advice(profile, status))
    if status == 2:
        row["usage_error"] = True
    return row


def registration():
    return dict(id="e2e:bd-238", gate="GATE-DECIDE-01", milestone="M0", rung="KA",
                **{"class": "exit"}, timeout_secs=4800, argv=["bash", "tests/e2e/bd-238/run.sh"],
                inputs=["tests/e2e/gate-decide-01-m0-arm/e124.json", "tests/e2e/bd-238/replay.py",
                        "tests/e2e/bd-238/wasm.ts", "tests/e2e/harness.py", "tests/e2e/step_log.py",
                        "tools/decision_checks/e124.py", "web/src/engines.ts", "web/src/wasm.ts",
                        "web/src/wasi.ts", "registries/refusals.toml"],
                steps=[planned(kind, *case) for kind in ("cli", "wasm") for case in cases()])


def check(name, profile, status, raw):
    env, _ = harness.envelope_of(raw)
    if raw not in (canonical(env), canonical(env) + b"\n"):
        raise ValueError(f"{name} expected a single canonical envelope")
    if (not env or type(env.get("exit")) is not int or env["exit"] != status
            or env.get("ok") is not (status == 0) or env.get("verb") != "quote.special"
            or set(env.get("no_claim", {})) != e124.FLAGS
            or any(v is not False for v in env["no_claim"].values())):
        raise ValueError(f"{name} invalid envelope")
    codes, actions = harness.evidence(env)
    if actions != advice(profile, status):
        raise ValueError(f"{name} recovery differs from the unrounded reference")
    if status:
        if (env.get("result") is not None or not actions or
                codes != (["FWASTE-REF-808"] if status == 3 else [])):
            raise ValueError(f"{name} missing refusal, wrong code or no remedy")
        if status == 3:
            check_review(env)
        return env
    e124.analyze(canonical(profile), raw)
    c = env["result"]
    why = " ".join(action["why"] for action in actions)
    price = c["first_profitable_price_per_st"]
    if "cheapest" in why.lower() or (actions and f"${price}/st" not in actions[-1]["why"]):
        raise ValueError(f"{name} unsupported ranking or wrong counter")
    if Fraction(profile["rate"]) == 0 and c["flips"]:
        raise ValueError(f"{name} a change of life cannot cross zero at a zero rate")
    # The first action names a measurement. The counter's guarantee covers both axes.
    if name == "density-7000" and ("density" not in actions[0]["why"] or "life" in actions[0]["why"]):
        raise ValueError("the density-only offer needs a density check")
    return env


def record(kind, name, run_id, status, raw, env, ms):
    command = CLI if kind == "cli" else WASM
    codes, actions = harness.evidence(env)
    return dict(log="ADR-VER-04", bead="BD-238", gate="GATE-DECIDE-01", run_id=run_id,
                step=f"{kind}-{name}", command=f"{INPUT} {name} | {shlex.join(command)}",
                exit_code=status, envelope_digest="sha256:" + sha256(raw).hexdigest(),
                duration_ms=ms, refusal_codes=codes, next_actions=actions)


def match_native(lines, expected):
    rows = [line.strip() for line in lines if step_candidate(line)]
    if not expected or len(rows) != len(expected):
        raise ValueError(f"{len(rows)} CLI steps, expected {len(expected)}")
    for line, goal in zip(rows, expected):
        step = goal["step"]
        if parse_step(line, step) != {k: v for k, v in goal.items() if k != "duration_ms"}:
            raise ValueError(f"{step} native command, envelope, exit or remedy differs from the site")
    return rows


def check_review(env):
    if (env.get("next_actions") != [REVIEW] or len(env.get("refusals", [])) != 1
            or env["refusals"][0].get("next") != REVIEW
            or env.get("receipts") != [] or env.get("plan_digest") is not None):
        raise ValueError("wrong unapproved profile remedy")


def native_expectation(env):
    # The CLI stamps an explicit cut. Both surfaces must give the identical review step.
    if env["exit"] == 3:
        check_review(env)
    return dict(env, as_of=CUT)


def exercise(kind, run_id):
    if not run_id.strip():
        raise ValueError("empty runner ID")
    rows, expected, originals = [], [], {}
    for name, profile, status in cases():
        started = monotonic_ns()
        rc, raw, err, expired = harness.run(CLI if kind == "cli" else WASM, 60, input_bytes=canonical(profile))
        ms = (monotonic_ns() - started) // 1_000_000
        try:
            if expired or rc != status:
                raise ValueError(f"expected exit {status}, got {rc}")
            env = check(name, profile, status, raw)
        except (ValueError, KeyError, TypeError) as e:
            print(f"{name} last envelope {raw.decode(errors='replace')}", file=sys.stderr)
            print(err.decode(errors="replace")[-1024:], file=sys.stderr)
            raise ValueError(f"{name} {e}") from e
        rows.append(canonical(record(kind, name, run_id, rc, raw, env, ms)).decode())
        originals[f"{kind}-{name}"] = raw
        # Compare the native digest to the exact expected CLI bytes.
        # Keep the unmodified WASI bytes and digest in their own row.
        if kind == "wasm":
            native = native_expectation(env)
            expected.append(record("cli", name, run_id, rc, canonical(native) + b"\n", native, 0))
    return rows, expected, originals


def both(stream, rows, expected, originals):
    names = [row["step"] for row in expected]
    lines, native = worker_outputs(stream, "BD238-OUTPUT", names)
    # First compare every native command, remedy and response hash to its checked
    # WASI counterpart. Only the actual worker bytes can populate the private capture.
    combined = match_native(lines, expected) + rows
    capture_steps(combined, {**native, **originals})
    return combined


def main(args):
    if args == ["--registration"]:
        print(json.dumps(registration(), indent=2))
        return
    if len(args) == 2 and args[0] == "--input":
        profiles = {key: p for key, p, _ in cases()}
        sys.stdout.buffer.write(canonical(profiles[args[1]]))
        return
    if args not in (["--cli"], ["--cli-packet"], ["--wasm"], ["--both"]):
        raise ValueError("use run.sh, or pass --cli or --wasm for one diagnostic")
    run_id = os.environ.get("FWASTE_E2E_RUN_ID", f"bd238-{uuid.uuid4().hex}")
    kind = "cli" if args in (["--cli"], ["--cli-packet"]) else "wasm"
    rows, expected, originals = exercise(kind, run_id)
    if args == ["--cli-packet"]:
        # Private transport to the Rust test. A UTF-8 round trip preserves even
        # the final newline. Never reserialize a parsed envelope as a capture.
        print(json.dumps(dict(lines=rows, outputs=[raw.decode() for raw in originals.values()],
                              steps=[planned("cli", *case) for case in cases()])))
        return
    if args == ["--both"]:
        rows = both(sys.stdin, rows, expected, originals)
    print(*rows, sep="\n")


if __name__ == "__main__":
    try:
        main(sys.argv[1:])
    except (ValueError, OSError, KeyError, TypeError) as error:
        print(json.dumps({"exit": 8, "refusals": [{"code": "FWASTE-REF-531", "cause": str(error)}],
                          "next_actions": [{"kind": "human", "argv": [],
                                            "why": "Check the first divergent profile and rebuild both consumers."}]}))
        sys.exit(8)
