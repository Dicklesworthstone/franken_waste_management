"""Publish the private offline atlas with its optional studies or verify the current edition."""
import argparse
from collections import Counter
from datetime import datetime
import fcntl
import hashlib
from hmac import compare_digest
import os
from pathlib import Path
import re
import sys
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parent))
import us_assets as assets
import airspace
import landfill
import lidar
import methane
import plumes
import relief
import weather
from us_assets import canonical, payload, require

FORMAT = "fwaste-atlas-release-v1"
VIEWS = {"national": "rcra", "massachusetts": "massdep"}
SOURCES = {"national": {"hh", "tt", "ddrt", "efom", "lmop", "rimom", "eia", "rcra"},
           "massachusetts": {"ma", "magis", "mrf"}}
HEX = r"[a-f0-9]{64}"


def digest(raw):
    return hashlib.sha256(raw).hexdigest()


def describe(name, data, pin):
    isolated = name == "massachusetts"
    stats = data["summary"]["us"]
    domestic = [r for r in data["records"] if r["state"] in assets.src.STATES]
    require(data.get("scope") == VIEWS[name] and data["isolated"] is isolated
            and {r["source"] for r in data["records"]} == SOURCES[name]
            and Counter(r["source"] for r in domestic) == stats["sources"]
            and sum(bool(r["point"]) for r in domestic) == stats["located"]
            and len(domestic) == stats["records"] and len({r["id"] for r in data["records"]}) == len(data["records"])
            and re.fullmatch(HEX, data["base_pin"]) and re.fullmatch(HEX, data["capture_pin"])
            and all(s["captured_at"] <= data["known_from"] for s in data["sources"].values())
            and all(assets.citations(r) <= data["sources"].keys() for r in data["records"]),
            "incomplete or mixed atlas view")
    if isolated:
        require(all(r["state"] == "MA" for r in data["records"]) and set(data["sources"]) == {
            "states", "counties", "ma-master", "ma-shapes", "ma-mrf"}, "state sources not isolated")
    else:
        require(set(data["summary"]["receiving"]) == set(map(str, assets.operations.BR_YEARS))
                and set(data["summary"]["power"]) == set(map(str, assets.operations.YEARS))
                and not any(k.startswith("ma-") for k in data["sources"]), "missing or mixed national sources")
    return dict(pin=pin, known_from=data["known_from"], records=stats["records"], located=stats["located"],
                capture_pin=data["capture_pin"], sources=stats["sources"])


def landing(views):
    national, state = views["national"], views["massachusetts"]
    terrain = ""
    if "terrain" in views:
        t = views["terrain"]
        terrain = f"""<a href="terrain.html"><small>FrankenThreeD · FrankenSim</small><h2>3D terrain ↗</h2>
<b>{t['polygons']:,} mapped disposal areas</b><p>Explore Massachusetts relief and compare storm scenarios.
{t['scaled']:,} areas support volume scaling. The scenarios are uncalibrated.</p>
<code>{t['known_from']} · {t['pin'][:12]}</code></a>"""
    if "weather" in views:
        w = views["weather"]
        terrain += f"""<a href="weather.html"><small>NOAA · 2024 and 2025</small><h2>Precipitation ↗</h2>
<b>{w['stations']:,} nearby gauges</b><p>Replay a year of precipitation, compare a second gauge
and test storage during a pump outage. Gaps stay visible.</p>
<code>{w['known_from']} · {w['pin'][:12]}</code></a>"""
    if "methane" in views:
        g = views["methane"]
        terrain += f"""<a href="methane.html"><small>EPA · 2010 to 2023</small><h2>Landfill gas ↗</h2>
<b>{g['filings']:,} municipal and industrial filings</b><p>Trace methane generation, recovery and emissions.
Replay {g['reconstructed']:,} models and test gas collection assumptions.</p>
<code>{g['known_from']} · {g['pin'][:12]}</code></a>"""
    if "relief" in views:
        r = views["relief"]
        terrain += f"""<a href="relief.html"><small>USGS · FrankenThreeD · FrankenSim</small><h2>US terrain ↗</h2>
<b>{r['complete']:,} records with complete terrain</b><p>Explore the ground around a reported point.
Trace downhill paths, inspect a cross section and test storm routing.</p>
<code>{r['known_from']} · {r['pin'][:12]}</code></a>"""
    if "airspace" in views:
        a = views["airspace"]
        terrain += f"""<a href="airspace.html"><small>EPA · FrankenThreeD · FrankenSim</small><h2>Airspace history ↗</h2>
<b>{a['filings']:,} municipal filings</b><p>Separate new waste from revised history. Explore annual layers
and see how density, cover and settlement change a volume scenario.</p>
<code>{a['known_from']} · {a['pin'][:12]}</code></a>"""
    if "lidar" in views:
        changes = views["lidar"]
        terrain += f"""<a href="lidar.html"><small>USGS · Repeat lidar</small><h2>Surface change ↗</h2>
<b>{changes['cohorts']['all']['repeat']:,} records with repeat coverage</b><p>Compare {changes['compared']} paired terrain
windows. See where the choice of location or boundary reverses the result.</p>
<code>{changes['known_from']} · {changes['pin'][:12]}</code></a>"""
    if "plumes" in views:
        p = views["plumes"]
        nearby = p["sensitivity"]["1000"]
        terrain += f"""<a href="plumes.html"><small>NASA EMIT · V002</small><h2>Methane from orbit ↗</h2>
<b>{nearby['complexes']:,} plume outlines within 1 km</b><p>Inspect overpasses, scene conditions and competing
locations for {p['records']:,} landfill records. Compare the snapshots with EPA filings.</p>
<code>{p['known_from']} · {p['pin'][:12]}</code></a>"""
    return f"""<!doctype html>
<html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; base-uri 'none'">
<title>Waste asset atlas · FrankenWaste</title>
<style>
*{{box-sizing:border-box}}body{{margin:auto;padding:6vh 5vw;max-width:1120px;background:#f6f6f0;color:#133d38;font:16px/1.55 system-ui}}
header,footer{{font-size:13px;border-bottom:1px solid #bfd1c9;padding:14px 0}}header{{font-weight:650;letter-spacing:.06em}}
h1,h2{{font:normal clamp(38px,6vw,70px)/1.08 Georgia,serif;margin:36px 0 12px}}h2{{font-size:32px;margin:12px 0}}
section{{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,{'390px' if 'weather' in views else '300px'}),1fr));gap:18px;margin:34px 0}}
a{{display:flex;flex-direction:column;border-radius:12px;padding:26px;background:#12473e;color:white;text-decoration:none}}
a:last-child{{background:#e0eae4;color:#133d38}}a:hover,a:focus{{outline:3px solid #b57d29;outline-offset:3px}}
a p{{flex:1}}small{{opacity:.85}}code{{font-size:12px;overflow-wrap:anywhere}}footer{{border-top:1px solid #bfd1c9;border-bottom:0}}
</style>
<header>FRANKENWASTE &nbsp; / &nbsp; OFFLINE RESEARCH &nbsp; / &nbsp; <span id="edition">SNAPSHOT</span></header>
<script>if(location.pathname.endsWith("/current/index.html"))document.getElementById("edition").textContent="CURRENT"</script>
<h1>Waste asset atlas</h1>
<p>Inspect a filing, follow a receipt back to the source, or review gaps in the map.</p>
<section><a href="national.html"><small>50 states · DC · 5 territories</small><h2>United States ↗</h2>
<b>{national['records']:,} program records</b><p>Landfills, recycling, organics, power plants and hazardous waste receivers.
Use Landfill receipts for reported H132 quantities.</p>
<code>{national['known_from']} · {national['pin'][:12]}</code></a>
<a href="massachusetts.html"><small>Separate state register</small><h2>Massachusetts ↗</h2>
<b>{state['records']:,} local records</b><p>Inspect master accounts, historical disposal areas and recycling reports.
The state view stays separate from the national totals.</p>
<code>{state['known_from']} · {state['pin'][:12]}</code></a>{terrain}</section>
<footer>Each view shows its capture cutoff and index digest prefix. Bookmark data/atlas/current/index.html.
Site records can overlap. Coverage is incomplete. Keep the files local.</footer></html>""".encode()


def package(inputs, cut, renderer=None):
    files, views = {}, {}
    inventories = {}
    history = "weather" in inputs
    require(not history or "terrain" in inputs, "weather needs its terrain release")
    require("relief" not in inputs or "terrain" in inputs, "relief needs pinned storm traces")
    require("lidar" not in inputs or "airspace" in inputs, "lidar needs pinned settlement traces")
    require("plumes" not in inputs or "methane" in inputs, "plumes need the pinned gas history")
    base = None
    for name in VIEWS:
        path, pin = inputs[name]
        data = assets.load(path, pin, cut)
        inventories[name] = data
        views[name] = describe(name, data, pin)
        if base is None:
            base = data["base_pin"]
        require(data["base_pin"] == base, "different base inventories")
        files[name + ".json"] = canonical(data)
        require(compare_digest(digest(files[name + ".json"]), pin), "noncanonical inventory bytes")
        terrain = name == "massachusetts" and "terrain" in inputs
        if terrain:
            path_3d, pin_3d = inputs["terrain"]
            raw = payload.verified(path_3d, pin_3d, assets.LIMIT)
            study = assets.src.debris.decode_json(raw, "terrain")
            require(canonical(study) == raw, "noncanonical terrain study")
            views["terrain"] = landfill.metadata(study, data, pin, pin_3d, cut)
            files["terrain.json"] = raw
        layers = dict(data, terrain=terrain, weather=history, methane=name == "national" and "methane" in inputs,
                      relief=name == "national" and "relief" in inputs,
                      airspace=name == "national" and "airspace" in inputs,
                      plumes=name == "national" and "plumes" in inputs,
                      lidar=name == "national" and "lidar" in inputs)
        files[name + ".html"] = assets.render(layers, pin, released=True)
    if history:
        path, pin = inputs["weather"]
        raw = payload.verified(path, pin, assets.LIMIT)
        data = assets.src.debris.decode_json(raw, "weather")
        require(canonical(data) == raw, "noncanonical weather study")
        pins = {name: value["pin"] for name, value in views.items()}
        views["weather"] = weather.metadata(data, inventories, study, pins, pin, cut)
        files["weather.json"] = raw
        files["weather.html"] = weather.render(data, pin, views["weather"])
    if "terrain" in inputs:
        series = weather.terrain_input(data, pin) if history else None
        files["terrain.html"] = landfill.render(dict(study, weather=series), pin_3d, renderer)
    if "methane" in inputs:
        path, pin = inputs["methane"]
        raw = payload.verified(path, pin, assets.LIMIT)
        gas = assets.src.debris.decode_json(raw, "methane")
        require(canonical(gas) == raw, "noncanonical methane study")
        views["methane"] = methane.metadata(gas, inventories["national"], views["national"]["pin"], pin, cut)
        files["methane.json"] = raw
        files["methane.html"] = methane.render(gas, pin, plumes="plumes" in inputs)
    if "relief" in inputs:
        path, pin = inputs["relief"]
        raw = payload.verified(path, pin, assets.LIMIT)
        grid = assets.src.debris.decode_json(raw, "US terrain")
        require(canonical(grid) == raw, "noncanonical relief study")
        info = relief.metadata(grid, inventories["national"], views["national"]["pin"], pin, cut)
        info.update(terrain_pin=pin_3d, runtime=landfill.RUNTIME, solver=landfill.SIM,
                    template=digest(Path(__file__).with_name("relief.html").read_bytes()))
        views["relief"] = info
        files["relief.json"] = raw
        files["relief.html"] = relief.render(grid, info, study["scenarios"], renderer, history, "methane" in inputs)
    if "airspace" in inputs:
        path, pin = inputs["airspace"]
        raw = payload.verified(path, pin, assets.LIMIT)
        history_data = assets.src.debris.decode_json(raw, "airspace")
        require(canonical(history_data) == raw, "noncanonical airspace study")
        views["airspace"] = airspace.metadata(history_data, inventories["national"], views["national"]["pin"], pin, cut)
        files["airspace.json"] = raw
        files["airspace.html"] = airspace.render(history_data, pin, renderer, views)
    if "lidar" in inputs:
        path, pin, directory, receipt = inputs["lidar"]
        raw = payload.verified(path, pin, assets.LIMIT)
        terrain_data = assets.src.debris.decode_json(raw, "lidar")
        require(canonical(terrain_data) == raw, "noncanonical lidar study")
        views["lidar"] = lidar.metadata(terrain_data, pin, (inventories["national"], views["national"]["pin"]),
                                        (history_data, views["airspace"]["pin"]), (directory, receipt), cut)
        files["lidar.json"] = raw
        files["lidar.html"] = lidar.render(terrain_data, pin, renderer, views)
    if "plumes" in inputs:
        path, pin, directory, receipt = inputs["plumes"]
        raw = payload.verified(path, pin, assets.LIMIT)
        observed = assets.src.debris.decode_json(raw, "EMIT study")
        require(canonical(observed) == raw, "noncanonical EMIT study")
        info = plumes.metadata(observed, pin, (inventories["national"], views["national"]["pin"]),
                               (gas, views["methane"]["pin"]), (directory, receipt), cut)
        info["relief_pin"] = views.get("relief", {}).get("pin")
        views["plumes"] = info
        files["plumes.json"] = raw
        files["plumes.html"] = plumes.render(observed, pin, views, grid if "relief" in inputs else None)
    files["index.html"] = landing(views)
    manifest = dict(format=FORMAT, base_pin=base, views=views, export_authorized=False,
                    template=digest(Path(__file__).with_name("atlas.html").read_bytes()),
                    files={k: digest(v) for k, v in files.items()})
    return files, canonical(manifest)


def inspect(root, release):
    folder = root / "releases" / release
    require(re.fullmatch(HEX, release) and not folder.parent.is_symlink() and not folder.is_symlink()
            and folder.is_dir(), "invalid release directory")
    manifest = folder / "manifest.json"
    require(manifest.is_file() and not manifest.is_symlink(), "missing or linked release manifest")
    raw = payload.verified(manifest, release, 16384)
    m = assets.src.debris.decode_json(raw, "atlas manifest")
    views = set(m["views"])
    require(views - {"methane", "relief", "airspace", "lidar", "plumes"} in
            (set(VIEWS), set(VIEWS) | {"terrain"}, set(VIEWS) | {"terrain", "weather"}),
            "unknown atlas views")
    if "relief" in views:
        r = m["views"]["relief"]
        require("terrain" in views and r["national_pin"] == m["views"]["national"]["pin"]
                and r["terrain_pin"] == m["views"]["terrain"]["pin"], "mismatched relief inputs")
    if "lidar" in views:
        r = m["views"]["lidar"]
        require("airspace" in views and compare_digest(r["airspace_pin"], m["views"]["airspace"]["pin"])
                and all(r[k] is False for k in lidar.CLAIMS), "mismatched lidar inputs or claims")
    if "plumes" in views:
        r = m["views"]["plumes"]
        require("methane" in views and compare_digest(r["methane_pin"], m["views"]["methane"]["pin"])
                and r["relief_pin"] == m["views"].get("relief", {}).get("pin")
                and all(r[k] is False for k in plumes.CLAIMS), "mismatched plume sources or claims")
    for name in views & {"methane", "airspace", "lidar", "plumes"}:
        require(m["views"][name]["national_pin"] == m["views"]["national"]["pin"],
                "mismatched " + name + " inventory")
    if "weather" in views:
        require(m["views"]["weather"]["pins"] ==
                {k: m["views"][k]["pin"] for k in views - {"weather", "methane", "relief", "airspace", "lidar", "plumes"}},
                "mismatched weather inputs")
    if "terrain" in views:
        require(m["views"]["terrain"]["state_pin"] == m["views"]["massachusetts"]["pin"],
                "mismatched terrain boundaries")
    names = {"index.html"} | {name + ext for name in views for ext in (".json", ".html")}
    require({p.name for p in folder.iterdir()} == names | {"manifest.json"}
            and all(p.is_file() and not p.is_symlink() for p in folder.iterdir()), "incomplete or linked release")
    require(m["format"] == FORMAT and m["export_authorized"] is False
            and set(m["files"]) == names and canonical(m) == raw, "unexpected atlas manifest")
    for name in names:
        payload.verified(folder / name, m["files"][name], assets.LIMIT * 2)
    for name, view in m["views"].items():
        require(view["pin"] == m["files"][name + ".json"] and
                datetime.strptime(view["known_from"], "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z" == view["known_from"],
                "wrong index digest or date in manifest")
    return m


def current(root):
    link = root / "current"
    require(not root.is_symlink() and link.is_symlink(), "missing or unexpected current pointer")
    path = os.readlink(link)
    require(re.fullmatch("releases/" + HEX, path), "unexpected current pointer")
    return path.split("/")[1]


def verify(root, expected=None):
    release = current(root)
    if expected is not None and release != expected:
        raise payload.Refusal(530, 8, "unexpected release", "Compare the release with the saved promotion receipt.")
    m = inspect(root, release)
    require(compare_digest(m["template"], digest(Path(__file__).with_name("atlas.html").read_bytes())),
            "atlas template changed since publication")
    for name in ("airspace", "relief", "lidar"):
        if name in m["views"]:
            r = m["views"][name]
            require(compare_digest(r["template"], digest(Path(__file__).with_name(name+".html").read_bytes()))
                    and r["runtime"] == landfill.RUNTIME and r["solver"] == landfill.SIM, name+" software changed")
    if "terrain" in m["views"]:
        t = m["views"]["terrain"]
        require(compare_digest(t["template"], digest(Path(__file__).with_name("terrain.html").read_bytes()))
                and t["runtime"] == landfill.RUNTIME and t["solver"] == landfill.SIM, "terrain software changed")
    if "weather" in m["views"]:
        w = m["views"]["weather"]
        require(compare_digest(w["template"], digest(Path(__file__).with_name("weather.html").read_bytes()))
                and w["solver"] == landfill.SIM, "weather software changed")
    if "methane" in m["views"]:
        g = m["views"]["methane"]
        require(compare_digest(g["template"], digest(Path(__file__).with_name("methane.html").read_bytes()))
                and g["solver"] == landfill.SIM, "methane software changed")
    if "plumes" in m["views"]:
        require(compare_digest(m["views"]["plumes"]["template"], digest(Path(__file__).with_name("plumes.html").read_bytes())),
                "EMIT software changed")
    require(current(root) == release, "edition changed during verification")
    return dict(release=release, views=m["views"], entry=str(root / "current/index.html"), export_authorized=False)


def publish(root, inputs, cut, renderer=None):
    files, manifest = package(inputs, cut, renderer)
    target = digest(manifest)
    releases = root / "releases"
    require(not root.is_symlink() and not releases.is_symlink(), "linked release store")
    releases.mkdir(mode=0o700, parents=True, exist_ok=True)
    # Serialize the comparison and switch. A failed preparation never moves current.
    with (root / ".publish.lock").open("ab") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        pointer = root / "current"
        if pointer.is_symlink() or pointer.exists():
            old = current(root)
            previous = inspect(root, old)
            if compare_digest(old, target):
                return verify(root, target)
            new = assets.src.debris.decode_json(manifest, "atlas manifest")
            require(previous["views"].keys() <= new["views"].keys(), "cannot drop a published view")
            for name, before in previous["views"].items():
                after = new["views"][name]
                require(after["known_from"] > before["known_from"] or
                        (after["known_from"] == before["known_from"] and after["pin"] == before["pin"]),
                        "older or conflicting " + name + " inventory")
        folder = releases / target
        if not folder.exists():
            stage = root / (".preparing-" + uuid.uuid4().hex)
            stage.mkdir(mode=0o700)
            for name, content in files.items():
                assets.private(stage / name, content)
            assets.private(stage / "manifest.json", manifest)
            stage.rename(folder)
        inspect(root, target)
        pending = root / (".current-" + uuid.uuid4().hex)
        pending.symlink_to(Path("releases") / target)
        os.replace(pending, pointer)
        return verify(root, target)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    build = sub.add_parser("publish")
    check = sub.add_parser("verify")
    for command in (build, check):
        command.add_argument("--root", type=Path, default=Path("data/atlas"))
    for name in VIEWS:
        build.add_argument("--" + name, type=Path, required=True)
        build.add_argument("--" + name + "-pin", required=True)
    build.add_argument("--as-of", required=True)
    build.add_argument("--terrain", type=Path)
    build.add_argument("--terrain-pin")
    build.add_argument("--weather", type=Path)
    build.add_argument("--weather-pin")
    build.add_argument("--methane", type=Path)
    build.add_argument("--methane-pin")
    build.add_argument("--relief", type=Path)
    build.add_argument("--relief-pin")
    build.add_argument("--airspace", type=Path)
    build.add_argument("--airspace-pin")
    build.add_argument("--lidar", type=Path)
    build.add_argument("--lidar-pin")
    build.add_argument("--lidar-archive", type=Path)
    build.add_argument("--lidar-receipt")
    build.add_argument("--plumes", type=Path)
    build.add_argument("--plumes-pin")
    build.add_argument("--plumes-archive", type=Path)
    build.add_argument("--plumes-receipt")
    build.add_argument("--renderer", type=Path, default=Path.home() / "projects/franken_threed")
    check.add_argument("--expect", help="trusted release SHA-256 from the promotion receipt")
    opts = parser.parse_args()
    if opts.action == "verify":
        return verify(opts.root, opts.expect)
    inputs = {k: (getattr(opts, k), getattr(opts, k + "_pin")) for k in VIEWS}
    require(bool(opts.terrain) == bool(opts.terrain_pin), "terrain study needs its pin")
    if opts.terrain:
        inputs["terrain"] = opts.terrain, opts.terrain_pin
    require(bool(opts.weather) == bool(opts.weather_pin), "weather study needs its pin")
    if opts.weather:
        inputs["weather"] = opts.weather, opts.weather_pin
    require(bool(opts.methane) == bool(opts.methane_pin), "methane study needs its pin")
    if opts.methane:
        inputs["methane"] = opts.methane, opts.methane_pin
    require(bool(opts.relief) == bool(opts.relief_pin), "relief study needs its pin")
    if opts.relief:
        inputs["relief"] = opts.relief, opts.relief_pin
    require(bool(opts.airspace) == bool(opts.airspace_pin), "airspace study needs its pin")
    if opts.airspace:
        inputs["airspace"] = opts.airspace, opts.airspace_pin
    pair_inputs = opts.lidar, opts.lidar_pin, opts.lidar_archive, opts.lidar_receipt
    require(not any(pair_inputs) or all(pair_inputs), "lidar requires study and archive with both pins")
    if opts.lidar:
        inputs["lidar"] = pair_inputs
    space_inputs = opts.plumes, opts.plumes_pin, opts.plumes_archive, opts.plumes_receipt
    require(not any(space_inputs) or all(space_inputs), "plumes require study and archive with both pins")
    if opts.plumes:
        inputs["plumes"] = space_inputs
    return publish(opts.root, inputs, opts.as_of, opts.renderer)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: assets.src.debris.checked(main)))
