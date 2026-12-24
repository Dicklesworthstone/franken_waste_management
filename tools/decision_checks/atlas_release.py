"""Publish the private offline atlas with its optional studies or verify the current edition."""
import argparse
import base64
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
import atlas_studies as studies
import atlas_watch
import capacity_data
import capacity_pages
import capacity_publish
import dispatch
import hourly
import facilities
import georgia
import landfill
import lidar
import methane
import plumes
import relief
import storm
import storm_pairs
import weather
from us_assets import canonical, payload, require

FORMAT = "fwaste-atlas-release-v1"
VIEWS = {"national": "rcra", "massachusetts": "massdep"}
SOURCES = {"national": {"hh", "tt", "ddrt", "efom", "lmop", "rimom", "eia", "rcra"},
           "massachusetts": {"ma", "magis", "mrf"}}
HEX = r"[a-f0-9]{64}"
STUDIES = {"facilities", "georgia", "storm", "dispatch", "hourly"} | capacity_pages.NAMES
MANIFEST_LIMIT = 16384
# The additional view binds two parents, a model, a template, coverage and the shared tab marker.
DISPATCH_LIMIT = MANIFEST_LIMIT + 2048
# Only an edition with the two extra files, NOAA receipt and hourly model has this allowance.
HOURLY_LIMIT = DISPATCH_LIMIT + 1024
# Four files and two linked study records, only for a complete capacity extension.
CAPACITY_EXTRA = 2048


def manifest_limit(views):
    limit = HOURLY_LIMIT if "hourly" in views else DISPATCH_LIMIT if "dispatch" in views else MANIFEST_LIMIT
    return limit + (CAPACITY_EXTRA if capacity_pages.NAMES.issubset(views) and "dispatch" in views else 0)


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


def landing(views, water=None):
    national, state = views["national"], views["massachusetts"]
    field = ""
    focus = ""
    if "facilities" in views:
        f = views["facilities"]
        field = f"""<a href="facilities.html"><small>EPA · ECHO and ICIS</small><h2>EPA facilities ↗</h2>
<b>{f['records']:,} selected records · {f['permits']:,} water keys</b>
<p>Check which identifiers agree, locate water features and read dated permit versions and inspections separately.</p>
<code>{f['known_from']} · {f['pin'][:12]}</code></a>"""
    if "georgia" in views:
        ga = views["georgia"]
        field += f"""<a href="georgia.html"><small>Georgia EPD · isolated state records</small><h2>Georgia ↗</h2>
<b>{ga['records']:,} register and report rows</b>
<p>Test years remaining against later reports. Compare shared points and see how a sheet can balance while its rows disagree.</p>
<code>{ga['known_from']} · {ga['pin'][:12]}</code></a>"""
    if "hourly" in views:
        h = views["hourly"]
        field = f"""<a href="hourly.html"><small>Operations · NOAA station clocks</small><h2>Hourly rain ↗</h2>
<b>{h['coverage']['2024']} groups in 2024 · {h['coverage']['2025']} in 2025</b>
<p>Keep the day's rain fixed. See which hours fill the tanks, change a pickup or exhaust storage.</p>
<code>{h['known_from']} · {h['pin'][:12]}</code></a>""" + field
    if "dispatch" in views:
        d = views["dispatch"]
        field = f"""<a href="dispatch.html"><small>Operations · Shared fleet</small><h2>Shared haulage ↗</h2>
<b>{d['groups']:,} groups · two weather years</b>
<p>Follow a tanker through one shift or follow the water through 731 days. See when a second truck leaves more water waiting.</p>
<code>{d['known_from']} · {d['pin'][:12]}</code></a>""" + field
    if "intake" in views:
        i, c = views["intake"], views["capacity"]
        field = f"""<a href="intake.html"><small>EPA · Competing demand</small><h2>Intake interruptions ↗</h2>
<b>{i['active']:,} origins · {i['pairs']:,} nearby pairs</b>
<p>Close two gates at once. Trace the shared space, test truck shifts and compare the assumptions with earlier filings.</p>
<code>{i['known_from']} · {i['pin'][:12]}</code></a>
<a href="capacity.html"><small>Texas and California · Source records</small><h2>Capacity review ↗</h2>
<b>{c['records']:,} reporters · {c['conflicts']:,} opposite orders in Texas</b>
<p>Choose three files to check. Trace a unit, compare the dates and see which disagreements survive wider ranges.</p>
<code>{c['known_from']} · {c['pin'][:12]}</code></a>""" + field
    if "storm" in views:
        w = views["storm"]
        focus = f"""<a href="storm.html"><div><small>USGS &nbsp; / &nbsp; NOAA &nbsp; / &nbsp; FrankenThreeD &amp; FrankenSim</small>
<h2>Storm operations ↗</h2>
<b>{w['all']['records']:,} program records · {w['all']['full']:,} complete terrain windows</b>
<p>Move a hypothetical cell over a 3D landscape. Hold the weather fixed and see how two reported points
change drainage, tank levels and truck demand.</p>
<code>{w['known_from']} · {w['pin'][:12]}</code></div>{studies.landscape(water)}</a>"""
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
*{{box-sizing:border-box}}body{{margin:auto;padding:1.6vh 4vw 4vh;max-width:1390px;background:#f6f5ed;color:#0b3836;font:16px/1.5 system-ui}}
header,footer{{font-size:13px;border-bottom:1px solid #b4c8bf;padding:14px 0}}header{{display:flex;align-items:center;gap:10px;font:600 12px/1.5 ui-monospace,monospace;letter-spacing:.08em}}
header svg{{width:34px}}#edition{{margin-left:auto;color:#8a4107}}#edition.live{{color:#036c57}}
h1,h2{{font:normal clamp(42px,5.3vw,72px)/1.08 Georgia,serif;letter-spacing:-.035em;margin:30px 0 10px}}h2{{font-size:clamp(27px,2.3vw,33px);margin:11px 0}}
article,section{{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,340px),1fr));gap:16px;margin:16px 0}}
section{{grid-template-columns:repeat(auto-fit,minmax(min(100%,380px),1fr))}}
a{{display:flex;flex-direction:column;min-width:0;border-radius:14px;padding:25px;background:#fffef9;border:1px solid #cedad1;color:inherit;text-decoration:none}}
article a{{background:#e2eee4;border-color:#bdcfbe}}article a:first-child{{background:#dceceb}}
aside a{{display:grid;grid-template-columns:minmax(0,1fr) minmax(0,1.1fr);align-items:center;background:#093f3a;color:white;padding:20px 3%;border:0;gap:15px}}
aside h2{{font-size:clamp(33px,3.6vw,52px);margin-bottom:16px}}aside small,aside code{{color:#a5dcbd}}aside b{{color:#ffda8f}}
figure{{margin:0}}figure svg{{display:block;width:100%}}figcaption{{text-align:center;font-size:12px;color:#c8eade}}
a:hover,a:focus-visible{{outline:3px solid #ae5808;outline-offset:2px}}a p{{flex:1;font-size:15px}}
small,code{{font:12px/1.55 ui-monospace,monospace;color:#376256;overflow-wrap:anywhere}}small{{text-transform:uppercase;letter-spacing:.05em}}
footer{{border-top:1px solid #bfd1c9;border-bottom:0}}.intro{{display:flex;gap:20px;align-items:baseline;justify-content:space-between;flex-wrap:wrap;margin-bottom:18px}}
.intro p{{margin:0}}#archive{{background:#ffebbd;padding:16px}}#archive a{{display:inline;padding:0;background:none;border:0;text-decoration:underline}}
@media(max-width:760px){{aside a{{grid-template-columns:1fr;padding:23px}}.intro{{gap:5px}}header{{font-size:11px}}header span:nth-child(2){{display:none}}a{{padding:20px}}}}
</style>
<header><svg viewBox="0 0 38 36" aria-hidden="true"><path fill="#11685c" d="M19 1 37 10 19 19 1 10Z"/>
<path fill="none" stroke="#11685c" stroke-width="3" d="M1 17 19 26 37 17M1 24 19 33 37 24"/></svg>
FRANKENWASTE <span>/ &nbsp; OFFLINE RESEARCH</span><span id="edition">SNAPSHOT</span></header>
<div id="archive">Saved snapshot. For the latest edition, reopen <code>data/atlas/current/index.html</code>.</div>
<script>if(location.pathname.endsWith("/data/atlas/current/index.html")){{
const e=document.getElementById("edition");e.textContent="CURRENT";e.className="live";document.getElementById("archive").hidden=true;
}}else if(location.pathname.endsWith("/current/index.html")){{
document.getElementById("edition").textContent="CANDIDATE";
document.getElementById("archive").textContent="Staged copy. Use data/atlas/current/index.html for the installed edition.";
}}</script>
<h1>Waste asset atlas</h1>
<div class="intro"><p>Trace a reported site, check the evidence and test what changes with location.</p>
<small>{len(views)} views · latest input {max(v['known_from'] for v in views.values())[:10]}</small></div>
<aside>{focus}</aside><article><a href="national.html"><small>50 states · DC · 5 territories</small><h2>United States ↗</h2>
<b>{national['records']:,} program records</b><p>Landfills, recycling, organics, power plants and hazardous waste receivers.
Use Landfill receipts for reported H132 quantities.</p>
<code>{national['known_from']} · {national['pin'][:12]}</code></a>{field}
<a href="massachusetts.html"><small>Separate state register</small><h2>Massachusetts ↗</h2>
<b>{state['records']:,} local records</b><p>Inspect master accounts, historical disposal areas and recycling reports.
The state view stays separate from the national totals.</p>
<code>{state['known_from']} · {state['pin'][:12]}</code></a></article><section>{terrain}</section>
<footer>Each view shows its capture cutoff and index digest prefix. Bookmark data/atlas/current/index.html.
Site records can overlap. Coverage is incomplete. Keep the files local.</footer></html>""".encode()


def package(inputs, cut, renderer=None, *, with_capacity=False):
    files, views = {}, {}
    inventories = {}
    history = "weather" in inputs
    require(not history or "terrain" in inputs, "weather needs its terrain release")
    require("relief" not in inputs or "terrain" in inputs, "relief needs pinned storm traces")
    require("lidar" not in inputs or "airspace" in inputs, "lidar needs pinned settlement traces")
    require("plumes" not in inputs or "methane" in inputs, "plumes need the pinned gas history")
    require("storm" not in inputs or set(storm.PARENTS) <= inputs.keys(),
            "storm operations needs facilities, relief and weather")
    require("georgia" not in inputs or "facilities" in inputs, "Georgia needs the EPA comparison")
    require("hourly" not in inputs or "storm" in inputs, "hourly rain requires the shared-haulage study")
    require(not with_capacity or {"storm", "airspace"} <= inputs.keys(),
            "capacity studies require both guarded storm operations and airspace")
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
                      facilities=name == "national" and "facilities" in inputs,
                      storm=name == "national" and "storm" in inputs,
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
        weather_data = data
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
    if "facilities" in inputs:
        path, pin, archive = inputs["facilities"]
        epa = facilities.load(path, pin, cut)
        facilities.replay(epa, inventories["national"], views["national"]["pin"], archive, cut)
        summary = facilities.summary(epa, pin)
        keys = ("pin", "national_pin", "known_from", "records", "landfill", "permits", "features",
                "inspections", "new_counties", "candidates")
        views["facilities"] = dict({k: summary[k] for k in keys}, **facilities.CLAIMS,
                                   template=studies.fingerprint("facilities"))
        files["facilities.json"] = canonical(epa)
        files["facilities.html"] = studies.render("facilities", studies.facility_data(
            epa, inventories["national"], pin, "storm" in inputs))
    if "georgia" in inputs:
        path, pin, archive, receipt = inputs["georgia"]
        ga = georgia.load(path, pin, cut)
        georgia.replay(ga, inventories["national"], views["national"]["pin"], epa, views["facilities"]["pin"],
                       archive, receipt, cut)
        views["georgia"] = studies.georgia_view(ga, pin)
        files["georgia.json"] = canonical(ga)
        files["georgia.html"] = studies.render("georgia", georgia.display(ga, pin))
    if "storm" in inputs:
        path, pin, *sources = inputs["storm"]
        water = storm.load(path, pin, cut)
        parents = dict(facilities=epa, relief=grid, weather=weather_data)
        pins = {k: views[k]["pin"] for k in storm.PARENTS}
        info = storm.metadata(water, pin, parents, pins, sources, cut)
        pairs = storm_pairs.build(water, grid, pin)
        pair_pin = digest(canonical(pairs))
        views["storm"] = dict(info, template=studies.fingerprint("storm"), model=studies.model_pin(),
                              pairs=pair_pin)
        files["storm.json"] = canonical(water)
        files["storm.html"] = studies.render(
            "storm", studies.storm_data(water, grid, epa, pin, renderer, pairs, pair_pin))
        fleet = dispatch.project(water, grid, pin)
        files["dispatch.json"] = canonical(fleet)
        require(len(files["dispatch.json"]) <= assets.LIMIT, "oversized dispatch study")
        fleet_pin = digest(files["dispatch.json"])
        if "hourly" in inputs:
            path, rain_pin, folder, receipt = inputs["hourly"]
            raw = payload.verified(path, rain_pin, assets.LIMIT)
            rain = hourly.build(fleet, fleet_pin, folder, receipt, cut)
            require(canonical(rain) == raw, "hourly study differs from dispatch or the NOAA archive")
            files["hourly.json"] = raw
            views["hourly"], files["hourly.html"] = studies.hourly_page(rain, rain_pin)
        views["dispatch"], files["dispatch.html"] = studies.dispatch_page(
            fleet, fleet_pin, views.get("hourly"), rain["support"] if "hourly" in views else None)
    if with_capacity:
        parents = {k: views[k]["pin"] for k in capacity_pages.PARENTS}
        extra = capacity_data.build(inventories["national"], history_data, parents, cut)
        newer, pages = capacity_pages.render(extra, views)
        views.update(newer)
        files.update(pages)
    studies.check_inputs(views)
    capacity_pages.check_inputs(views)
    files["index.html"] = landing(views, water if "storm" in views else None)
    selection = atlas_watch.bind(files) if "dispatch" in views else None
    manifest = dict(format=FORMAT, base_pin=base, views=views, export_authorized=False,
                    template=digest(Path(__file__).with_name("atlas.html").read_bytes()),
                    files={k: digest(v) for k, v in files.items()})
    if selection:
        manifest["selection"] = selection
    raw = canonical(manifest)
    require(len(raw) <= manifest_limit(views)
            and all(len(v) <= 2 * assets.LIMIT for v in files.values()),
            "edition exceeds the offline read limit")
    return files, raw


def inspect(root, release):
    folder = root / "releases" / release
    require(re.fullmatch(HEX, release) and not folder.parent.is_symlink() and not folder.is_symlink()
            and folder.is_dir(), "invalid release directory")
    manifest = folder / "manifest.json"
    require(manifest.is_file() and not manifest.is_symlink(), "missing or linked release manifest")
    raw = payload.verified(manifest, release, HOURLY_LIMIT + CAPACITY_EXTRA)
    m = assets.src.debris.decode_json(raw, "atlas manifest")
    views = set(m["views"])
    require(len(raw) <= manifest_limit(views), "oversized edition manifest")
    require(views - STUDIES - {"methane", "relief", "airspace", "lidar", "plumes"} in
            (set(VIEWS), set(VIEWS) | {"terrain"}, set(VIEWS) | {"terrain", "weather"}),
            "unknown atlas views")
    studies.check_inputs(m["views"])
    capacity_pages.check_inputs(m["views"])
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
                {k: m["views"][k]["pin"] for k in (*VIEWS, "terrain")},
                "mismatched weather inputs")
    if "terrain" in views:
        require(m["views"]["terrain"]["state_pin"] == m["views"]["massachusetts"]["pin"],
                "mismatched terrain boundaries")
    names = {"index.html"} | {name + ext for name in views for ext in (".json", ".html")}
    if "dispatch" in views:
        names.add("edition.css")
        require(compare_digest(digest(atlas_watch.marker(m.get("selection"))), m["files"].get("edition.css", "")),
                "different edition marker")
    else:
        require(len(raw) <= MANIFEST_LIMIT and "selection" not in m, "oversized or mixed legacy manifest")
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


def snapshot_state(root, release):
    """Track replacements during a read. Only inspect() can establish the file hashes."""
    folder = root / "releases" / release
    require(re.fullmatch(HEX, release) and not root.is_symlink() and not folder.parent.is_symlink()
            and not folder.is_symlink() and folder.is_dir(), "missing or linked atlas snapshot")
    # The study directory is flat. Never follow a new entry while recording its identity.
    def state(path):
        s = path.lstat()
        return s.st_dev, s.st_ino, s.st_mode, s.st_size, s.st_mtime_ns, s.st_ctime_ns
    return state(folder), {p.name: state(p) for p in folder.iterdir()}


def unchanged(root, release, before):
    if snapshot_state(root, release) != before:
        raise payload.Refusal(530, 8, "atlas files changed during verification",
                              "Keep the saved pins. Verify the original snapshot again before opening it.")


def verify_software(m, folder):
    studies.check_software(m["views"])
    def page_digest(page):
        return digest(atlas_watch.insert(page, m.get("selection")))

    capacity_pages.verify(folder, m["views"], m["files"], page_digest)
    rain = None
    if "hourly" in m["views"]:
        view = m["views"]["hourly"]
        rain = hourly.load(folder / "hourly.json", view["pin"], view["known_from"])
    if "dispatch" in m["views"]:
        view = m["views"]["dispatch"]
        data = dispatch.load(folder / "dispatch.json", view["pin"], view["known_from"])
        rebuilt, page = studies.dispatch_page(data, view["pin"], m["views"].get("hourly"),
                                              rain["support"] if rain else None)
        require(rebuilt == view and compare_digest(page_digest(page), m["files"]["dispatch.html"]),
                "dispatch page does not match its study")
    if rain:
        view = m["views"]["hourly"]
        rebuilt, page = studies.hourly_page(rain, view["pin"])
        require(rebuilt == view and compare_digest(page_digest(page), m["files"]["hourly.html"])
                and rain["groups"] == data["groups"] and rain["response"] == data["response"]
                and all(all(value == data["records"][k][field] for field, value in row.items())
                        for k, row in rain["records"].items()), "hourly page does not match its study or parent")
    if "georgia" in m["views"]:
        view = m["views"]["georgia"]
        ga = georgia.load(folder / "georgia.json", view["pin"], view["known_from"])
        require(compare_digest(ga["national_pin"], m["views"]["national"]["pin"])
                and view == studies.georgia_view(ga, view["pin"])
                and compare_digest(page_digest(studies.render("georgia", georgia.display(ga, view["pin"]))),
                                   m["files"]["georgia.html"]),
                "Georgia page does not match the published study")
    water = None
    if "storm" in m["views"]:
        raw = payload.verified(folder / "storm.json", m["views"]["storm"]["pin"], assets.LIMIT)
        water = assets.src.debris.decode_json(raw, "storm study")
    require(compare_digest(m["files"]["index.html"], page_digest(landing(m["views"], water))),
            "atlas landing page changed since publication")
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


def edition_label(entry):
    """Match the visible URL, before following the pointer to an immutable digest directory."""
    folder = Path(entry).absolute().parent
    if folder.parts[-3:] == ("data", "atlas", "current"):
        return "CURRENT"
    return "CANDIDATE" if folder.name == "current" else "SNAPSHOT"


def verify(root, expected=None):
    release = current(root)
    if expected is not None and release != expected:
        raise payload.Refusal(530, 8, "unexpected release", "Compare the release with the saved promotion receipt.")
    before = snapshot_state(root, release)
    m = inspect(root, release)
    verify_software(m, root / "releases" / release)
    unchanged(root, release, before)
    require(current(root) == release, "edition changed during verification")
    entry = root / "current/index.html"
    return dict(release=release, views=m["views"], entry=str(entry), edition=edition_label(entry), export_authorized=False)


def read_receipt(root, receipt):
    remedy = "Use --receipt with the separately saved CURRENT receipt from publishing this checkout."
    if not receipt.exists():
        raise payload.Refusal(253, 5, "missing atlas promotion receipt", remedy)
    if receipt.is_symlink() or not receipt.is_file() or receipt.resolve().is_relative_to(root.resolve() / "releases"):
        raise payload.Refusal(531, 8, "expected a separate atlas receipt file", remedy)
    limit = 64 << 10
    with receipt.open("rb") as stream:
        raw = stream.read(limit+1)
    if len(raw) > limit:
        raise payload.Refusal(531, 8, "oversized atlas receipt", remedy)
    try:
        saved = assets.src.debris.decode_json(raw, "atlas receipt")
    except ValueError as exc:
        raise payload.Refusal(531, 8, "malformed or ambiguous atlas receipt", remedy) from exc
    if (not isinstance(saved, dict) or not isinstance(saved.get("release"), str)
            or not re.fullmatch(HEX, saved["release"])):
        raise payload.Refusal(531, 8, "missing or invalid release digest", remedy)
    return saved, raw


def match_receipt(workspace, saved, selected):
    """Check every field, allowing either the repository-relative entry or this checkout's absolute path."""
    entry = Path(selected["entry"])
    # Preserve the current link in the bookmark. Resolving it would pin the browser to a snapshot.
    recorded = Path(saved["entry"]) if isinstance(saved.get("entry"), str) else None
    relative = Path("data/atlas/current/index.html")
    same_project = (recorded and recorded.is_absolute() and recorded.parts[-4:] == relative.parts
                    and recorded.parents[3].resolve() == workspace.resolve())
    if ((recorded != relative and not same_project)
            or canonical(dict(saved, entry=str(entry))) != canonical(selected)):
        raise payload.Refusal(531, 8, "receipt does not describe this installation",
                              "Find the unmodified CURRENT receipt for this checkout.")
    return dict(entry=str(relative), url=entry.as_uri(), release=selected["release"],
                edition=selected["edition"], views=sorted(selected["views"]), export_authorized=False)


def bookmark(workspace, receipt=None):
    """Return only the installed URL for this checkout, never a staging path or a digest directory."""
    root = workspace.resolve() / "data/atlas"
    path = receipt if receipt is not None else root / "installed.receipt"
    saved, raw = read_receipt(root, path)
    result = match_receipt(workspace, saved, verify(root, saved["release"]))
    if read_receipt(root, path)[1] != raw or current(root) != saved["release"]:
        raise payload.Refusal(530, 8, "receipt or selection changed during verification",
                              "Check the current selection and the confirmed receipt again.")
    return result


def check_saved_snapshot(workspace, root, saved):
    """Check a CURRENT receipt against its own snapshot, without following the live pointer."""
    manifest = inspect(root, saved["release"])
    match_receipt(workspace, saved, {
        "edition": "CURRENT",
        "entry": str(root / "current/index.html"),
        "release": saved["release"],
        "views": manifest["views"],
        "export_authorized": False,
    })
    return manifest


def select_release(root, target):
    """Switch only the managed pointer. The caller holds the publisher lock and verified the target."""
    pending = root / (".current-" + uuid.uuid4().hex)
    pending.symlink_to(Path("releases") / target)
    os.replace(pending, root / "current")


def restore_default(workspace, receipt, expected):
    """Undo an unconfirmed switch without changing any release or either receipt."""
    root = workspace.resolve() / "data/atlas"
    default = root / "installed.receipt"
    remedy = "Check the failed installation receipt and the last confirmed digest before restoring."
    if (not root.is_dir() or root.is_symlink() or root.parent.is_symlink()
            or (root / ".publish.lock").is_symlink() or default.is_symlink()):
        raise payload.Refusal(531, 8, "missing or linked installation or receipt store", remedy)
    with (root / ".publish.lock").open("ab") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        saved, original = read_receipt(root, default)
        attempt, raw = read_receipt(root, receipt)
        if saved["release"] != expected or attempt["release"] == expected or current(root) != attempt["release"]:
            raise payload.Refusal(530, 8, "expected a different unconfirmed installation over this default", remedy)
        # The attempted software may already have been corrected. Only the edition
        # we intend to serve must agree with the running publisher's templates.
        before_attempt = snapshot_state(root, attempt["release"])
        before_default = snapshot_state(root, expected)
        check_saved_snapshot(workspace, root, attempt)
        confirmed = check_saved_snapshot(workspace, root, saved)
        verify_software(confirmed, root / "releases" / expected)
        unchanged(root, attempt["release"], before_attempt)
        unchanged(root, expected, before_default)
        if (read_receipt(root, default)[1] != original or read_receipt(root, receipt)[1] != raw
                or current(root) != attempt["release"]):
            raise payload.Refusal(530, 8, "receipt or selection changed before restoration", remedy)
        select_release(root, expected)
        return bookmark(workspace)


def confirm(workspace, receipt, expected, replace=None):
    """Record a separately verified installation after its tests. Serialize with publication."""
    root = workspace.resolve() / "data/atlas"
    default = root / "installed.receipt"
    history = root / "receipts"
    remedy = "Check the promotion receipts and the previous default before confirming this installation."
    if (not root.is_dir() or root.is_symlink() or root.parent.is_symlink() or history.is_symlink()
            or (root / ".publish.lock").is_symlink() or default.is_symlink()):
        raise payload.Refusal(531, 8, "missing or linked installation or receipt store", remedy)
    with (root / ".publish.lock").open("ab") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        saved, raw = read_receipt(root, receipt)
        if saved["release"] != expected:
            raise payload.Refusal(530, 8, "receipt differs from the tested release", remedy)
        if default.exists() and default.samefile(receipt):
            raise payload.Refusal(531, 8, "expected a separate promotion receipt", remedy)
        before = snapshot_state(root, expected)
        selected = verify(root, expected)
        result = match_receipt(workspace, saved, selected)
        if read_receipt(root, receipt)[1] != raw:
            raise payload.Refusal(530, 8, "promotion receipt changed during verification", remedy)
        if default.exists():
            old, original = read_receipt(root, default)
            prior = old["release"]
            if prior == expected and replace in (None, prior):
                return match_receipt(workspace, old, selected)
            if prior != replace:
                raise payload.Refusal(530, 8, "previous default differs from --replace", remedy)
            # Historical software may differ. Check the old receipt against its intact, pinned snapshot.
            check_saved_snapshot(workspace, root, old)
            history.mkdir(mode=0o700, exist_ok=True)
            archive = history / (prior + ".receipt")
            if archive.exists() or archive.is_symlink():
                if read_receipt(root, archive)[1] != original:
                    raise payload.Refusal(531, 8, "conflicting prior receipt in archive", remedy)
            else:
                assets.private(archive, original)
            if read_receipt(root, default)[1] != original:
                raise payload.Refusal(530, 8, "default changed while preserving the previous receipt", remedy)
        elif replace is not None:
            raise payload.Refusal(530, 8, "no previous default for --replace", remedy)
        unchanged(root, expected, before)
        if current(root) != expected or read_receipt(root, receipt)[1] != raw:
            raise payload.Refusal(530, 8, "selection or receipt changed before confirmation", remedy)
        pending = root / (".confirming-" + uuid.uuid4().hex)
        assets.private(pending, raw)
        os.replace(pending, default)
        return result


def editions(root, expected=None):
    """Hash every retained release. Only the selected entry must match today's software."""
    chosen = verify(root, expected)
    views = chosen["views"]
    snapshots = []
    for folder in sorted((root / "releases").iterdir()):
        require(re.fullmatch(HEX, folder.name) and folder.is_dir() and not folder.is_symlink(),
                "unexpected entry in atlas releases")
        if folder.name == chosen["release"]:
            continue
        m = inspect(root, folder.name)
        prior = m["views"]
        paired = views.keys() & prior.keys()
        snapshots.append(dict(edition="SNAPSHOT", release=folder.name, views=len(prior), files=len(m["files"]),
                              only_in_selected=sorted(views.keys()-prior.keys()),
                              only_in_snapshot=sorted(prior.keys()-views.keys()),
                              selection_marker="selection" in m,
                              changed_models=sorted(k for k in paired if prior[k].get("model") != views[k].get("model")),
                              changed_templates=sorted(k for k in paired
                                                       if prior[k].get("template") != views[k].get("template")),
                              changed_inputs=sorted(k for k in paired
                                                    if not compare_digest(views[k]["pin"], prior[k]["pin"]))))
    require(current(root) == chosen["release"], "edition changed during archive inspection")
    return dict(entry=chosen["entry"], edition=chosen["edition"], release=chosen["release"],
                views=sorted(views), snapshots=snapshots, export_authorized=False)


def publish(root, inputs, cut, renderer=None, *, expect_current=None, expect_release=None, with_capacity=False):
    files, manifest = package(inputs, cut, renderer, with_capacity=with_capacity)

    def write(stage):
        for name, content in files.items():
            assets.private(stage / name, content)

    return install(root, manifest, write, expect_current=expect_current, expect_release=expect_release)


def extend_capacity(root, base_root, base, *, expect_current=None, expect_release=None):
    """Replay the new studies while keeping every input in the pinned parent unchanged."""
    require(not base_root.is_symlink(), "linked base store")
    target = root.resolve()
    require(not target.is_relative_to((base_root / "releases").resolve()), "a snapshot cannot be a test root")
    if target == base_root.resolve() or (root / "current").is_symlink() or (root / "current").exists():
        require(expect_current == base and expect_release is not None,
                "select a tested capacity edition with --expect-current and --expect-release")
    require(re.fullmatch(HEX, base), "invalid base release")
    folder = base_root / "releases" / base
    prior = inspect(base_root, base)
    views = prior["views"].copy()
    require({"dispatch", "airspace"} <= views.keys() and not capacity_pages.NAMES.intersection(views),
            "expected a guarded base with airspace and without capacity studies")
    verify_software(prior, folder)
    data = capacity_data.replay(folder, views, max(v["known_from"] for v in views.values()))
    additional, pages = capacity_pages.render(data, views)
    views.update(additional)
    studies.check_inputs(views)
    water = payload.verified(folder / "storm.json", views["storm"]["pin"], assets.LIMIT)
    pages["index.html"] = landing(views, assets.src.debris.decode_json(water, "storm study"))
    manifest, write = capacity_publish.bind(folder, prior, views, pages)
    require(len(manifest) <= manifest_limit(views), "oversized capacity edition")
    return install(root, manifest, write, expect_current=expect_current, expect_release=expect_release)


def install(root, manifest, write, *, expect_current, expect_release):
    target = digest(manifest)
    require(expect_release is None or compare_digest(expect_release, target), "different candidate edition")
    releases = root / "releases"
    require(not root.is_symlink() and not releases.is_symlink() and not (root / ".publish.lock").is_symlink(),
            "linked release store or lock")
    releases.mkdir(mode=0o700, parents=True, exist_ok=True)
    # Serialize the comparison and switch. A failed preparation never moves current.
    with (root / ".publish.lock").open("ab") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        pointer = root / "current"
        old = current(root) if pointer.is_symlink() or pointer.exists() else None
        if expect_current is not None:
            require(old == expect_current, "current edition changed before promotion")
        if old is not None:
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
            write(stage)
            assets.private(stage / "manifest.json", manifest)
            stage.rename(folder)
        before = snapshot_state(root, target)
        verify_software(inspect(root, target), folder)
        unchanged(root, target, before)
        now = current(root) if pointer.is_symlink() or pointer.exists() else None
        require(now == old, "current edition changed during preparation")
        select_release(root, target)
        return verify(root, target)


def renderer_files(page):
    """Read only the six allowlisted runtime files. Never execute an archived script."""
    tag = b'<script type="application/json" id="study">'
    require(page.count(tag) == 1, "missing terrain payload")
    raw, end, _ = page.split(tag, 1)[1].partition(b"</script>")
    require(end and raw, "truncated terrain payload")
    runtime = assets.src.debris.decode_json(raw, "terrain payload")["runtime"]
    require(runtime.keys() == {Path(k).name for k in landfill.RUNTIME}, "unexpected renderer files")
    data = {}
    for path, expected in landfill.RUNTIME.items():
        item = base64.b64decode(runtime[Path(path).name], validate=True)
        require(len(item) <= 8 << 20 and compare_digest(digest(item), expected), "changed renderer bytes")
        data[path] = item
    return data


def recover_renderer(root, release, output):
    require(not root.is_symlink() and not output.exists() and not output.is_symlink()
            and not output.resolve().is_relative_to(root.resolve()), "choose a fresh directory outside the atlas")
    manifest = inspect(root, release)
    require(manifest["views"].get("terrain", {}).get("runtime") == landfill.RUNTIME,
            "that release does not contain this renderer")
    page = root / "releases" / release / "terrain.html"
    data = renderer_files(payload.verified(page, manifest["files"]["terrain.html"], 2 * assets.LIMIT))
    output.mkdir(mode=0o700)
    for name, content in data.items():
        path = output / name
        path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        assets.private(path, content)
    landfill.runtime_bytes(output)
    return dict(release=release, runtime=landfill.RUNTIME, export_authorized=False)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    build = sub.add_parser("publish")
    build.add_argument("--with-capacity", action="store_true", help="also replay both local capacity studies")
    extend = sub.add_parser("capacity", help="add the capacity studies from a verified prior edition")
    extend.add_argument("--base-root", type=Path, default=Path("data/atlas"))
    extend.add_argument("--base", required=True, help="SHA-256 of the retained base release")
    extend.add_argument("--root", type=Path, required=True, help="fresh rehearsal root or guarded installation")
    extend.add_argument("--expect-current", help="only promote over this installed release")
    extend.add_argument("--expect-release", help="only promote this tested candidate")
    check = sub.add_parser("verify")
    locate = sub.add_parser("bookmark", help="verify this checkout against its saved receipt and return one local URL")
    locate.add_argument("--receipt", type=Path, help="separately saved installation receipt (default data/atlas/installed.receipt)")
    reopen = sub.add_parser("reopen", help="verify a retained snapshot with an independently selected local Git reader")
    reopen.add_argument("--reader", required=True, help="full trusted reader commit from the installation record")
    reopen.add_argument("--expect", required=True, help="independently recorded release SHA-256")
    reopen.add_argument("--receipt", type=Path, help="saved CURRENT receipt for that edition (default installed.receipt)")
    approve = sub.add_parser("confirm", help="make a tested installation receipt the default for bookmark")
    approve.add_argument("--receipt", type=Path, required=True, help="separate CURRENT receipt from publication")
    approve.add_argument("--expect", required=True, help="SHA-256 of the tested candidate")
    approve.add_argument("--replace", help="on upgrade, the release SHA-256 of the old default receipt")
    restore = sub.add_parser("restore-default", help="undo an unconfirmed switch and keep both snapshots")
    restore.add_argument("--receipt", type=Path, required=True, help="CURRENT receipt for the failed installation")
    restore.add_argument("--expect", required=True, help="trusted SHA-256 of the last confirmed release")
    inventory = sub.add_parser("editions", help="verify the selected edition and check all retained snapshots")
    recover = sub.add_parser("recover-renderer", help="restore the pinned renderer from an intact snapshot")
    recover.add_argument("--expect", required=True, help="SHA-256 from the saved promotion receipt")
    recover.add_argument("--out", type=Path, required=True, help="new directory outside the release store")
    for command in (build, check, inventory, recover):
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
    build.add_argument("--facilities", type=Path)
    build.add_argument("--facilities-pin")
    build.add_argument("--georgia", type=Path)
    build.add_argument("--georgia-pin")
    build.add_argument("--georgia-archive", type=Path)
    build.add_argument("--georgia-receipt")
    build.add_argument("--echo-warc", type=Path)
    build.add_argument("--storm", type=Path)
    build.add_argument("--storm-pin")
    build.add_argument("--storm-tiles", type=Path)
    build.add_argument("--storm-receipt")
    build.add_argument("--storm-noaa", type=Path)
    build.add_argument("--storm-binary", type=Path)
    build.add_argument("--storm-scene", type=Path)
    build.add_argument("--hourly", type=Path)
    build.add_argument("--hourly-pin")
    build.add_argument("--hourly-archive", type=Path)
    build.add_argument("--hourly-receipt")
    build.add_argument("--expect-current", help="only promote over this installed release")
    build.add_argument("--expect-release", help="only promote this tested candidate")
    build.add_argument("--renderer", type=Path, default=Path.home() / "projects/franken_threed")
    check.add_argument("--expect", help="trusted release SHA-256 from the promotion receipt")
    inventory.add_argument("--expect", required=True, help="trusted release SHA-256 from the promotion receipt")
    opts = parser.parse_args()
    if opts.action == "bookmark":
        return bookmark(Path(__file__).resolve().parents[2], opts.receipt)
    if opts.action == "reopen":
        import atlas_reader
        return atlas_reader.reopen(Path(__file__).resolve().parents[2], opts.reader, opts.expect, opts.receipt)
    if opts.action == "confirm":
        return confirm(Path(__file__).resolve().parents[2], opts.receipt, opts.expect, opts.replace)
    if opts.action == "restore-default":
        return restore_default(Path(__file__).resolve().parents[2], opts.receipt, opts.expect)
    if opts.action == "verify":
        return verify(opts.root, opts.expect)
    if opts.action == "editions":
        return editions(opts.root, opts.expect)
    if opts.action == "recover-renderer":
        return recover_renderer(opts.root, opts.expect, opts.out)
    if opts.action == "capacity":
        return extend_capacity(opts.root, opts.base_root, opts.base, expect_current=opts.expect_current,
                               expect_release=opts.expect_release)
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
    require(bool(opts.facilities) == bool(opts.facilities_pin) and (not opts.echo_warc or opts.facilities),
            "facility comparison needs its pin")
    if opts.facilities:
        inputs["facilities"] = opts.facilities, opts.facilities_pin, opts.echo_warc or facilities.epa.frs.WARC
    ga = opts.georgia, opts.georgia_pin, opts.georgia_archive, opts.georgia_receipt
    require(not any(ga) or all(ga), "Georgia requires an isolated study and archive with both pins")
    if opts.georgia:
        inputs["georgia"] = ga
    water = (opts.storm, opts.storm_pin, opts.storm_tiles, opts.storm_receipt, opts.storm_noaa,
             opts.storm_binary, opts.storm_scene)
    require(not any(water) or all(water), "storm needs its pin, terrain archive and receipt, NOAA, solver and scene")
    if opts.storm:
        inputs["storm"] = water
    rain = opts.hourly, opts.hourly_pin, opts.hourly_archive, opts.hourly_receipt
    require(not any(rain) or all(rain), "hourly rain requires a study, archive and both pins")
    if opts.hourly:
        inputs["hourly"] = rain
    return publish(opts.root, inputs, opts.as_of, opts.renderer,
                   expect_current=opts.expect_current, expect_release=opts.expect_release, with_capacity=opts.with_capacity)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: assets.src.debris.checked(main)))
