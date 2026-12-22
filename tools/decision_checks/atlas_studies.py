"""Build self-contained study pages from replayed atlas inputs."""
import base64
import hashlib
from html import escape
from hmac import compare_digest
from pathlib import Path
import struct
import sys
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parent))
import dispatch
import dispatch_continuity
import dispatch_fleet
import dispatch_timing
import facilities
import hourly
import hourly_model
import hourly_timing
import landfill
import storm
import storm_case
import storm_drainage
from us_assets import canonical, require, src


def template(name):
    """Hash exactly the assembled page shell, including browser code and the style sheet."""
    require(name in {"facilities", "georgia", "storm", "dispatch", "hourly", "intake", "capacity"},
            "unknown atlas study")
    page = Path(__file__).with_name(name + ".html").read_bytes()
    scripts = ["study.js", name + ".js"] if name != "storm" else [
        "study.js", "storm_model.js", "storm_scene.js", "storm_pairs.js", "storm_drainage.js",
        "storm_section.js", "storm_layer.js", "storm.js"]
    if name == "georgia":
        scripts[1:1] = ["georgia_followup.js", "georgia_history.js"]
    if name == "dispatch":
        scripts[1:1] = ["storm_model.js", "dispatch_model.js", "dispatch_board.js", "dispatch_regions.js",
                        "dispatch_timing.js", "dispatch_continuity.js", "dispatch_newyear.js"]
    if name == "hourly":
        scripts[1:1] = ["storm_model.js", "dispatch_model.js", "hourly_model.js", "hourly_chart.js",
                        "hourly_stress.js", "hourly_timing.js"]
    styles = ["study.css"]
    if name in {"capacity", "intake"}:
        styles.append("capacity.css")
        scripts[1:1] = ["capacity_view.js"] + (
            ["capacity_grid.js", "capacity_records.js"] if name == "capacity" else
            ["intake_model.js", "intake_scene.js", "intake_history.js", "intake_survey.js",
             "intake_evidence.js", "intake_shift_model.js", "intake_fleet_model.js",
             "intake_calendar.js", "intake_fleet_view.js", "intake_shift_limits.js",
             "intake_timing.js", "intake_timing_view.js", "intake_board.js"])
    if name == "intake":
        styles.append("intake_shifts.css")
    for tag, files in [(b"__CSS__", styles), (b"__JS__", scripts)]:
        require(page.count(tag) == 1, "invalid study template")
        page = page.replace(tag, b"\n".join(Path(__file__).with_name(k).read_bytes() for k in files))
    require(page.count(b"__DATA__") == 1, "missing or ambiguous study data slot")
    return page


def fingerprint(name):
    return hashlib.sha256(template(name)).hexdigest()


def render(name, data):
    return template(name).replace(b"__DATA__", canonical(data).replace(b"<", b"\\u003c"))


def facility_data(data, inventory, pin, simulation):
    linked = {c["to"] for r in data["records"].values() for c in r["links"]}
    fields = ("name", "state", "city", "source", "point", "frs", "reporter", "kinds")
    original = {r["id"]: {k: r.get(k) for k in fields} for r in inventory["records"] if r["id"] in linked}
    require(original.keys() == linked, "missing program record")
    return dict(data, pin=pin, original=original, codes=facilities.CODES, states=sorted(src.STATES),
                shapes=inventory["shapes"], counties=inventory["counties"], storm=simulation)


def georgia_view(data, pin):
    # The EPA parent already binds the national pin. Verify both against the study at replay.
    keys = ("known_from", "receipt", "facilities_pin", "isolated", "export_authorized", "decision_grade")
    return dict(pin=pin, template=fingerprint("georgia"), records=data["summary"]["total"],
                **{k: data[k] for k in keys})


def dispatch_page(data, pin, rain=None, support=None):
    view = dict(pin=pin, template=fingerprint("dispatch"), model=dispatch_fleet.model_pin(),
                known_from=data["known_from"], storm_pin=data["storm_pin"], relief_pin=data["relief_pin"],
                **data["summary"], **dispatch.CLAIMS)
    display = dict(data, pin=pin, model=view["model"], rules=dispatch_fleet.rules(), timing=dispatch_timing.method(),
                   continuity=dispatch_continuity.method())
    if rain:
        eligible = {y: sorted(k for k, status in support[y].items() if status == "complete") for y in dispatch.YEARS}
        require({y: len(ids) for y, ids in eligible.items()} == rain["coverage"], "changed hourly link coverage")
        display["hourly"] = dict(eligible=eligible, **{k: rain[k] for k in ("pin", "model", "timing")})
    return view, render("dispatch", display)


def hourly_page(data, pin):
    view = dict(pin=pin, template=fingerprint("hourly"), model=hourly_model.pin(), timing=hourly_timing.method(),
                dispatch_pin=data["dispatch_pin"], known_from=data["known_from"], receipt=data["receipt"],
                coverage={y: data["summary"][y]["groups"] for y in dispatch.YEARS}, **hourly.CLAIMS)
    display = dict(data, pin=pin, model=view["model"], timing=view["timing"], rules=dispatch_fleet.rules(),
                   dispatch_model=dispatch_fleet.model_pin())
    return view, render("hourly", display)


def compressed(grids):
    for grid in grids:
        plot = grid.copy()
        raw = base64.b64decode(plot.pop("heights"), validate=True)
        require(len(raw) == 2 * storm.relief.N**2, "wrong terrain size")
        yield dict(plot, z=base64.b64encode(zlib.compress(raw, 1)).decode())


def model():
    return dict(defaults=storm_case.DEFAULT, limits=storm_case.LIMITS, outages=storm_case.OUTAGES,
                cover=storm_case.COVER, assumptions=storm_case.ASSUME, drainage=storm_drainage.controls())


def model_pin():
    code = {name: hashlib.sha256(Path(__file__).with_name(name).read_bytes()).hexdigest()
            for name in ("storm_case.py", "storm_pairs.py", "storm_drainage.py")}
    return hashlib.sha256(canonical(dict(parameters=model(), implementation=code))).hexdigest()


def landscape(study):
    """Oblique engraved profiles of the actual opening window, drawn from north to south."""
    if study is None:
        return ""
    key = "echo:2202787"
    record = study["records"].get(key)
    if not record or not record["full"]:
        return ""
    grid = study["patches"][record["grid"]]
    heights = struct.unpack("<4225h", base64.b64decode(grid["heights"], validate=True))
    require(0 <= min(heights) <= max(heights), "missing lead terrain")
    scale = 108 / max(1, max(heights))

    def xy(i, j):
        return 291 + (i - j)*4.35, 106 + (i + j)*1.34 - scale*heights[65*j+i]

    def point(i, j):
        x, y = xy(i, j)
        return f"{x:.1f},{y:.1f}"

    ribbon = []
    for j in range(64):
        top = " ".join(point(i, j) for i in range(65))
        bottom = " ".join(point(i, j+1) for i in reversed(range(65)))
        ribbon.append(f'<path fill="url(#slope)" d="M{top} L{bottom}Z"/><path d="M{top}" '
                      f'stroke="#a4ddc1" stroke-width="{1 if j%4 == 0 else .45}" fill="none"/>')
    x, y = xy(32, 32)
    place = escape(", ".join(v.title() if len(v) > 2 else v for v in [record["city"], record["state"]]))
    return f"""<figure>
<svg viewBox="0 0 582 285" role="img" aria-label="USGS terrain around the reported point in {place}">
<defs><linearGradient id="slope" gradientUnits="userSpaceOnUse" x1="0" y1="55" x2="0" y2="240">
<stop stop-color="#398f76"/><stop offset=".48" stop-color="#125c51"/><stop offset="1" stop-color="#083a35"/>
</linearGradient></defs>
{''.join(ribbon)}
<g stroke="#ffca65" stroke-width="1.8" fill="none" transform="translate({x:.1f},{y:.1f})">
<path d="M0,0 v-51"/><circle r="7"/><circle r="5.5" cy="-51" fill="#ffca65"/></g>
</svg><figcaption>{place} · USGS profiles every 25 m · height exaggerated</figcaption></figure>"""


def storm_data(data, grid, fac, pin, renderer, pairs, pair_pin):
    # Keep both terrain namespaces and every source link. Never select a single canonical coordinate.
    parameters = model()
    physics = dict(coefficients=data["response"]["coefficients"], cover=parameters.pop("cover"),
                   assumptions=parameters.pop("assumptions"), drainage=parameters.pop("drainage"))
    links = {k: {p["to"]: p for p in fac["records"][k]["links"]} for k, r in data["records"].items()
             if r["source"] == "echo"}
    return dict(data, pin=pin, **parameters, physics=physics, links=links, runtime=landfill.runtime_bytes(renderer),
                base=list(compressed(grid["patches"])), patches=list(compressed(data["patches"])),
                base_sources=grid["sources"], model_pin=model_pin(), pairs=pairs, pair_pin=pair_pin)


def check_inputs(views):
    if "facilities" in views:
        f = views["facilities"]
        require(compare_digest(f["national_pin"], views["national"]["pin"])
                and f["known_from"] >= views["national"]["known_from"]
                and all(f[k] is v for k, v in facilities.CLAIMS.items()), "mismatched facility sources or claims")
    if "georgia" in views:
        g = views["georgia"]
        require("facilities" in views and compare_digest(g["facilities_pin"], views["facilities"]["pin"])
                and g["known_from"] >= views["facilities"]["known_from"]
                and g["isolated"] is True and g["export_authorized"] is False and g["decision_grade"] is False,
                "mismatched Georgia sources or claims")
    if "storm" in views:
        w = views["storm"]
        require(set(storm.PARENTS) <= views.keys() and "terrain" in views
                and w["pins"] == {k: views[k]["pin"] for k in storm.PARENTS}
                and w["known_from"] >= max(views[k]["known_from"] for k in storm.PARENTS)
                and w["solver"] == views["terrain"]["solver"] == views["weather"]["solver"]
                and all(w[k] is v for k, v in storm.CLAIMS.items()), "mismatched storm sources or claims")
    if "dispatch" in views:
        d = views["dispatch"]
        require("storm" in views and d["storm_pin"] == views["storm"]["pin"]
                and d["relief_pin"] == views["relief"]["pin"]
                and d["known_from"] == views["storm"]["known_from"]
                and d["groups"] + d["missing_terrain"] + d["missing_rain"] + d["no_pair"] == d["anchors"]
                and 0 < d["distinct_sets"] <= d["groups"] <= d["members"] <= d["anchors"]
                and all(d[k] is v for k, v in dispatch.CLAIMS.items()), "mismatched dispatch sources or claims")
    if "hourly" in views:
        h = views["hourly"]
        require("dispatch" in views and h["dispatch_pin"] == views["dispatch"]["pin"]
                and h["known_from"] >= views["dispatch"]["known_from"]
                and set(h["coverage"]) == set(dispatch.YEARS)
                and all(type(n) is int and 0 <= n <= views["dispatch"]["groups"] for n in h["coverage"].values())
                and all(h[k] is v for k, v in hourly.CLAIMS.items()), "mismatched hourly sources or claims")


def check_software(views):
    for name in {"facilities", "georgia", "storm", "dispatch", "hourly"} & views.keys():
        require(compare_digest(views[name]["template"], fingerprint(name)), name + " software changed")
    if "storm" in views:
        require(compare_digest(views["storm"]["model"], model_pin()), "storm assumptions changed")
    if "dispatch" in views:
        require(compare_digest(views["dispatch"]["model"], dispatch_fleet.model_pin()), "dispatch model changed")
    if "hourly" in views:
        require(compare_digest(views["hourly"]["model"], hourly_model.pin()), "hourly model changed")
        require(compare_digest(views["hourly"]["timing"], hourly_timing.method()), "hourly calendar changed")
