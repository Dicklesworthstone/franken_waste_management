"""Run the installed mirror through the synthetic BD-227 permutations and boundary cases."""

import json
import shutil
import sys
import time
from copy import deepcopy
from hashlib import sha256
from itertools import combinations
from pathlib import Path
from random import Random

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
sys.path.insert(0, str(HERE.parents[2] / "tools/decision_checks"))
import f3
import harness


# Every permutation is meant to have the same answer. Bind the ordered
# requests too, so repeating the original roster cannot pass the replay.
INPUT_SHA256 = "cb43070af559cad36235b20086e0fb35d1a9c2c1a09490733f005507ff7bf997"


def verify_inputs(requests):
    digest = sha256()
    for name, pin in requests:
        digest.update(name.encode("ascii") + b"\0" + pin)
    if digest.hexdigest() != INPUT_SHA256:
        raise ValueError("changed F3 request sequence, check the original roster and orderings")


def invoke(binary, payload, *, usage=False):
    code, raw, err, expired = harness.run(
        [binary, "twin-f3-eval", "--markets", "/dev/stdin"], 15, input_bytes=payload
    )
    if expired or code != (2 if usage else 0):
        raise ValueError(f"unexpected mirror exit {code}, {err[-300:]!r}")
    if usage:
        env = f3.wire.parse(raw)
        if (
            env["ok"] is not False
            or env["exit"] != 2
            or env["verb"] != "mirror.twin-f3-eval"
            or env["as_of"] != f3.wire.MIRROR_DATE + "T00:00:00Z"
            or env["result"]["kind"] != "report"
            or not env["result"]["error"]
            or not env["next_actions"]
            or not all(harness.action_ok(a) for a in env["next_actions"])
        ):
            raise ValueError("missing usage error or recovery action")
    return raw


def reorderings(rows):
    for k in range(20):
        yield rows[k:] + rows[:k]
    for i, j in combinations(range(20), 2):
        swapped = rows.copy()
        swapped[i], swapped[j] = swapped[j], swapped[i]
        yield swapped
    rng = Random(227)
    for _ in range(16):
        yield rng.sample(rows, len(rows))


def boundaries(source):
    rows = deepcopy(source)
    for i, row in enumerate(rows):
        row["twin_life"] = dict(row["twin_life"], lo=str(4 + 3 * i), hi=str(6 + 3 * i))
    yield "perfect", rows
    star = deepcopy(rows)
    for i, row in enumerate(star[:5]):
        row["twin_life"] = rows[(i - 1) % 5]["twin_life"]
    yield "star", star
    grouped = deepcopy(rows)
    for i, row in enumerate(grouped):
        row["twin_life"] = rows[10 * (i // 10)]["twin_life"]
        if 5 <= i < 15:
            row["holdout_scarcity_rank"] += 5 if i < 10 else -5
    yield "tied_margin", grouped
    changed = deepcopy(grouped)
    for i, row in enumerate(changed):
        row["holdout_scarcity_rank"] = i + 1
    yield "changed_labels", changed
    yield (
        "equal_ranks",
        [dict(r, holdout_scarcity_rank=1 if 3 <= i <= 11 else i + 1) for i, r in enumerate(source)],
    )
    yield "five_missing", [dict(r, twin_life=None) if 1 <= i <= 5 else r for i, r in enumerate(source)]
    yield "empty", [dict(r, twin_life=None) for r in rows]
    touch = deepcopy(source)
    touch[0]["twin_life"]["lo"] = "6"
    yield "touch", touch
    yield "no_baseline", [dict(r, ghgrp_only_life=dict(r["ghgrp_only_life"], lo="0", hi="200")) for r in rows]
    yield "non_ascii", [dict(r, market_id="é") if i == 0 else r for i, r in enumerate(source)]


def invalid(source):
    for first, second in (("01", "01"), ("e\u0301", "02"), ("e\u0301", "e\u0301"), (" ", "02")):
        yield [dict(source[0], market_id=first), dict(source[1], market_id=second), *source[2:]]
    yield [dict(r, is_holdout_state=False) for r in source]
    yield [dict(source[0], is_publishing_state=False), *source[1:]]
    yield [dict(source[0], twin_life=dict(source[0]["twin_life"], unit="st")), *source[1:]]


def run(mirror, *, observe=None):
    binary = shutil.which(mirror)
    if not binary:
        raise ValueError("Set FWASTE_MIRROR to the installed fwaste-mirror")

    requests = []

    def measure(name, case, *, usage=False):
        start = time.monotonic_ns()
        payload = json.dumps(case, ensure_ascii=False).encode()
        try:
            raw = invoke(binary, payload, usage=usage)
        except (ValueError, OSError) as error:
            raise ValueError(f"{name}: {error}") from error
        requests.append((name, sha256(payload).digest()))
        if observe is not None:
            observe(name, raw, (time.monotonic_ns() - start) // 1_000_000)
        return raw

    rows = f3.wire.parse((HERE / "markets.json").read_bytes())
    archived = (HERE / "mirror.json").read_bytes()
    f3.check((HERE / "markets.json").read_bytes(), archived)
    # Keep every recorded domain field fixed across the wire migration.
    original = f3.canonical(f3.wire.success("twin-f3-eval", f3.wire.parse(archived)["result"])) + b"\n"
    before = sha256(Path(binary).read_bytes()).hexdigest()
    count = 0
    for count, order in enumerate(reorderings(rows), 1):
        if measure(f"order-{count:03}", order) != original:
            raise ValueError(f"native answer changed at permutation {count}")
    checked = {}
    for name, case in boundaries(rows):
        native = measure(name, case)
        reverse = list(reversed(case))
        if measure(name + "-reverse", reverse) != native:
            raise ValueError(f"native answer changed after reversing {name}")
        result = f3.check(json.dumps(reverse).encode(), native)
        checked[name] = [result["determinate_pairs"], len(result["wrong_pairs"]), result["wrong_robust_ub95"]]
    rejected = 0
    for bad in invalid(rows):
        measure(f"invalid-{rejected + 1}", bad, usage=True)
        rejected += 1
    if (count, len(checked), rejected) != (226, 10, 7):
        raise ValueError("incomplete F3 controls")
    if measure("restore-roster", rows) != original or sha256(Path(binary).read_bytes()).hexdigest() != before:
        raise ValueError("lost the original verdict or the mirror changed during replay")
    verify_inputs(requests)
    return {
        "diagnostic_only": True,
        "mirror_sha256": before,
        "permutations": count,
        "boundaries_in_both_orders": checked,
        "usage_errors": rejected,
        "recovered_sha256": sha256(original).hexdigest(),
    }


if __name__ == "__main__":
    try:
        print(json.dumps(run(sys.argv[1]), sort_keys=True))
    except (ValueError, OSError, KeyError, TypeError) as exc:
        print(f"F3 native replay failed. {exc}", file=sys.stderr)
        sys.exit(8)
