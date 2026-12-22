"""Build both capacity views together. Bind each to its parents, presentation and implementation."""

from hashlib import sha256
from hmac import compare_digest
from pathlib import Path

import atlas_studies
import capacity_data
import capacity_review
import intake
import intake_fleets
import intake_flow
import intake_shifts
from us_assets import canonical, require

NAMES = frozenset(capacity_data.NAMES)
PARENTS = frozenset({"national", "airspace"})
# These units select the population, compute distances, replay the archive and evaluate both studies.
IMPLEMENTATION = (
    "airspace",
    "california",
    "capacity_data",
    "capacity_review",
    "contradictions",
    "intake",
    "intake_book",
    "intake_fleets",
    "intake_flow",
    "intake_shifts",
    "intake_timing",
    "texas",
    "texas_review",
    "texas_source",
    "us_assets",
)


def model_pin():
    hashes = {
        name: sha256(Path(__file__).with_name(name + ".py").read_bytes()).hexdigest() for name in IMPLEMENTATION
    }
    return capacity_data.pin(
        {
            "implementation": hashes,
            "rules": intake_flow.rules(),
            "defaults": intake_flow.DEFAULT,
            "shift_rules": intake_shifts.rules(),
            "fleet_variants": intake_fleets.VARIANTS,
        }
    )


def check_inputs(views):
    if not NAMES.intersection(views):
        return
    require(
        NAMES | PARENTS | {"dispatch"} <= views.keys(), "capacity studies need both pages, parents and tab guard"
    )
    national, state = views["intake"], views["capacity"]
    require(
        national["pins"] == {k: views[k]["pin"] for k in PARENTS}
        and national["known_from"] == max(views[k]["known_from"] for k in PARENTS)
        and compare_digest(national["pin"], state["intake_pin"])
        and compare_digest(national["model"], state["model"])
        and national["known_from"] <= state["known_from"]
        and all(national[k] is v for k, v in intake.CLAIMS.items())
        and all(state[k] is v for k, v in capacity_review.CLAIMS.items()),
        "different capacity inputs, study cut, implementation or claims",
    )


def render(data, parents):
    us, state = (data[k] for k in capacity_data.NAMES)
    model = model_pin()
    views, files = {}, {}
    for name, study in data.items():
        raw = canonical(study)
        require(name in NAMES and len(raw) <= capacity_data.LIMIT, "unknown or oversized capacity study")
        files[name + ".json"] = raw
        views[name] = {
            "pin": sha256(raw).hexdigest(),
            "known_from": study["known_from"],
            "model": model,
            "template": atlas_studies.fingerprint(name),
        }
    views["intake"].update(
        pins=us["pins"],
        active=us["summary"]["status"]["active"],
        pairs=us["summary"]["pairs"],
        filings=us["summary"]["filings"],
        **intake.CLAIMS,
    )
    views["capacity"].update(
        intake_pin=state["intake_pin"],
        records=len(state["sites"]),
        conflicts=len(state["texas"]["edges"]),
        **capacity_review.CLAIMS,
    )
    linked = {**parents, **views}
    check_inputs(linked)
    capacity_data.validate(data, linked)
    require(state["sites"].keys() <= us["sites"].keys(), "unknown state reporter")
    files["intake.html"] = atlas_studies.render(
        "intake",
        dict(
            us,
            pin=views["intake"]["pin"],
            model=model,
            defaults=intake_flow.DEFAULT,
            rules=intake_flow.rules(),
            shift_rules=intake_shifts.rules(),
            fleet_variants=intake_fleets.VARIANTS,
            capacity_ids=sorted(state["sites"]),
            capacity_pin=views["capacity"]["pin"],
        ),
    )
    files["capacity.html"] = atlas_studies.render(
        "capacity", dict(state, pin=views["capacity"]["pin"], model=model)
    )
    return views, files


def verify(folder, views, hashes, page_digest):
    check_inputs(views)
    if "intake" not in views:
        return
    data = capacity_data.read(folder, views)
    rebuilt, files = render(data, views)
    for name, entry in rebuilt.items():
        page = name + ".html"
        require(
            canonical(entry) == canonical(views[name]) and compare_digest(page_digest(files[page]), hashes[page]),
            name + " page does not match the published evidence or software",
        )
