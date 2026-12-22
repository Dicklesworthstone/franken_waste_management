"""Rebuild the two private capacity studies from the selected inventory and its retained sources."""

from hashlib import sha256
from hmac import compare_digest

import airspace
import capacity_review
import intake
import us_assets as assets
from us_assets import canonical, payload, require, src

NAMES = ("intake", "capacity")
LIMIT = 12 << 20


def pin(data):
    return sha256(canonical(data)).hexdigest()


def build(inventory, filings, parents, cut, *, seconds=0.1):
    airspace.available(filings, cut)
    national = intake.study(inventory, filings, parents)
    try:
        review = capacity_review.study(national, pin(national), seconds=seconds)
    except TimeoutError as exc:
        raise payload.Refusal(
            531,
            8,
            "Texas review search exceeded its bound. No new comparison is available.",
            "Keep the existing queue and retry the same cut when resources permit.",
        ) from exc
    if review["known_from"] > cut:
        raise payload.Refusal(
            253, 5, "state records newer than requested cutoff", "Retry at " + review["known_from"] + " or later."
        )
    return {"intake": national, "capacity": review}


def replay(folder, views, cut):
    require({"airspace", "national"} <= views.keys(), "national inventory and airspace history required")
    pins = {name: views[name]["pin"] for name in ("national", "airspace")}
    inventory = assets.load(folder / "national.json", pins["national"], cut)
    raw = payload.verified(folder / "airspace.json", pins["airspace"], assets.LIMIT)
    filings = src.debris.decode_json(raw, "airspace")
    require(compare_digest(raw, canonical(filings)), "noncanonical airspace data")
    airspace.metadata(filings, inventory, pins["national"], pins["airspace"], cut)
    return build(inventory, filings, pins, cut)


def validate(data, views):
    us, state = (data[name] for name in NAMES)
    require(
        set(NAMES) <= views.keys()
        and us["format"] == intake.FORMAT
        and state["format"] == capacity_review.FORMAT
        and us["pins"] == {k: views[k]["pin"] for k in ("airspace", "national")}
        and compare_digest(state["intake_pin"], views["intake"]["pin"])
        and all(us[k] is v for k, v in intake.CLAIMS.items())
        and all(state[k] is v for k, v in capacity_review.CLAIMS.items()),
        "different capacity sources or claims",
    )
    for name in NAMES:
        require(
            views[name]["known_from"] == data[name]["known_from"]
            and compare_digest(views[name]["pin"], pin(data[name])),
            "different " + name + " study",
        )


def read(folder, views):
    require(set(NAMES) <= views.keys(), "capacity studies missing from this edition")
    data = {
        name: src.debris.decode_json(payload.verified(folder / (name + ".json"), views[name]["pin"], LIMIT), name)
        for name in NAMES
    }
    validate(data, views)
    return data
