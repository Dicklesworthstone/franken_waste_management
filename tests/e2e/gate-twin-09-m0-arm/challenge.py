"""Regression checks against the real operator transcript, before saving a step log."""
from hashlib import sha256
import json
from pathlib import Path
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import check
from admission import canonical


def challenge(stream, run):
    steps, outputs = check.check(stream, run)

    def reject(name, field, value):
        env = json.loads(outputs[name])
        target = env
        for key in field[:-1]:
            target = target[key]
        target[field[-1]] = value
        raw = canonical(env) + b"\n"
        if raw == outputs[name]:
            raise ValueError(f"empty change to {name} {field}")
        # Update the digest and copies of the action too. The reader must
        # reject a different decision even with a consistent step line.
        rows = list(steps)
        index = list(outputs).index(name)
        log = json.loads(rows[index])
        log.update(envelope_digest="sha256:" + sha256(raw).hexdigest(), next_actions=env["next_actions"])
        rows[index] = json.dumps(log)
        changed = dict(outputs, **{name: raw})
        rows.extend(f"BD003-OUTPUT {step} {body.hex()}" for step, body in changed.items())
        try:
            check.check(rows, run)
        except ValueError:
            return
        raise ValueError(f"accepted a different {name} {field}")

    reject("check_overture_places", ["result", "export_authorized"], True)
    reject("check_overture_transportation", ["result", "obligations", "attributions"], [])
    reject("check_overture_transportation", ["result", "obligations", "share_alike_odbl"], False)
    reject("refuse_eip_t1_lane", ["refusals", 0, "evidence"], [])
    reject("lint_unmatched", ["refusals", 0, "cause"], "unrelated finding")
    reject("refuse_crossed_theme", ["refusals", 0, "cause"],
           'rights reference "rights:overture.places@other" does not name source "overture.transportation"')
    reject("refuse_crossed_release", ["refusals", 0, "retry"], "never")
    reject("stage_unmatched", ["result", "prefix_digest"],
           json.loads(outputs["put_t1_snapshot"])["result"]["prefix_digest"])
    for key, value in (("cas_digest", "sha256:" + "0" * 64), ("http_status", 502),
                       ("known_from_secs", 0), ("baseline_immutable", True)):
        reject("stage_unmatched", ["result", "snapshot", key], value)


if __name__ == "__main__":
    try:
        challenge(sys.stdin, sys.argv[1])
    except (ValueError, TypeError, KeyError, AttributeError, IndexError, RecursionError) as exc:
        print(f"BD-003 regression check failed ({exc}). Inspect the original operator responses.", file=sys.stderr)
        sys.exit(8)
