"""Synthetic BD-228 inputs. This generator has no access to the rank file or review code."""
from hashlib import sha256
import json
import sys


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False).encode()


def pin(data):
    return "sha256:" + sha256(data).hexdigest()


def token(name):
    return pin(("synthetic/" + name).encode())


def cell(source, key):
    return dict(source=source, vintage="synthetic-2025", snapshot=token(source + "/snapshot"),
                lineage=token(source + "/root"), locator=key,
                valid_from="2025-01-01T00:00:00Z", known_from="2025-12-01T00:00:00Z",
                fresh_until="2026-01-31T00:00:00Z")


def life(position, basis):
    return dict(lo=str(3*position + 1), hi=str(3*position + 3), basis=basis, unit="yr")


def predictions(holdout):
    source = {"MI": "mi.rswl", "NC": "nc.swar"}[holdout]
    selection = dict(state=holdout, source=source, vintage="synthetic-fy25", period_end="2025-09-30")
    eligible = [dict(market_id=f"{i:02}", disposal_st=str(100 - min(i, 20))) for i in range(1, 22)]
    markets = []
    for i in range(1, 21):
        key = f"{i:02}"
        state = "TX" if i <= 10 else "PA" if i < 15 else holdout
        position = i
        if holdout == "NC" and i <= 8:
            position += 1 if i % 2 else -1
        empty = holdout == "MI" and i == 10
        markets.append(dict(
            market_id=key, state=state, is_publishing_state=state != "PA", is_holdout_state=state == holdout,
            members=[key + "-a", key + "-b"], unknowns=[key + "-b"], unmatched_sites_retained=1,
            catchment_digest=token("network/" + key), geometry_digest=token("geometry/" + key),
            twin_life=None if empty else life(position, "regional_life"),
            empty_reason="contradiction" if empty else None,
            ghgrp_only_life=life(21 - i, "ghgrp_c_minus_w"),
            cells={name: cell(name, key) for name in ("twin", "baseline", "catchment")}))
    return dict(format="fwaste.f3_predictions.v1", scope="synthetic", cut="2026-01-01T00:00:00Z",
                holdout=selection, eligibility_cell=cell("tons", "enrolled"), eligible=eligible,
                methods={name: token(name + "/method") for name in ("eligibility", "catchment", "predictor", "baseline")},
                markets=markets)


if __name__ == "__main__":
    if sys.argv[1:] not in (["MI"], ["NC"]):
        sys.exit("choose MI or NC")
    sys.stdout.buffer.write(encode(predictions(sys.argv[1])) + b"\n")
