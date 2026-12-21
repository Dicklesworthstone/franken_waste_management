"""Build or inspect the US storm scenarios from independently pinned observations."""
import argparse
import base64
import hashlib
from hmac import compare_digest
import math
from pathlib import Path
import subprocess
import sys
import zlib

sys.path.insert(0, str(Path(__file__).resolve().parent))
import facilities
import landfill
import relief
from relief import assets, canonical, payload, require, rt, src
import storm_weather as climate
import weather

FORMAT = "fwaste-storm-observations-v1"
PARENTS = ("facilities", "relief", "weather")
CLAIMS = dict(calibrated=False, measured_flow=False, disposal_boundary=False, hydraulic_connection=False,
              compliance_determination=False, decision_grade=False, export_authorized=False)


def locations(fac):
    require(fac["format"] == facilities.FORMAT and all(fac[k] is v for k, v in facilities.CLAIMS.items()),
            "different EPA scope")
    rows = {key: r for key, r in fac["records"].items()
            if r["state"] in src.STATES and "562212" in r["focus"]}
    coords = {k: r["point"] for k, r in rows.items() if r["point"]}
    points = sorted(set(map(tuple, coords.values())))
    require(points, "no US landfill-coded coordinates")
    pin = rt.digest(canonical(dict(exporter=fac["sources"]["exporter"]["sha256"], records=coords)))
    return pin, rows, points


def profiles(fac, folder, receipt, cut):
    pin, rows, points = locations(fac)
    wins = rt.windows(points)
    require(not folder.is_symlink() and not (folder/"manifest.json").is_symlink(), "linked tile archive")
    raw = payload.verified(folder/"manifest.json", receipt, 1 << 20)
    meta = src.debris.decode_json(raw, "elevation manifest")
    relief.check_time(meta["known_from"], cut)
    require(meta["format"] == rt.FORMAT and meta["national_pin"] == pin and meta["export_authorized"] is False
            and canonical(meta) == raw and set(meta["tiles"]) == set(wins)
            and fac["known_from"] <= meta["known_from"], "different elevation coverage or observation")
    grids = relief.grids(folder, meta, wins, points)
    index = {p: n for n, p in enumerate(points)}
    records = {}
    for key, r in rows.items():
        n = index[tuple(r["point"])] if r["point"] else None
        markers = [dict(f, permit=name) for name in r["ids"]["NPDES"] if name not in r["water_review"]
                   for f in fac["water"][name]["features"]]
        records[key] = dict(source="echo", grid=n, name=r["name"], city=r["city"], state=r["state"],
                            point=r["point"], accuracy_m=r["accuracy_m"], method=r["method"],
                            reference=r["reference"], markers=markers, withheld=r["water_review"],
                            links=[c["to"] for c in r["links"]])
    return records, grids, meta


def portable_result(result, path):
    """Check the local launch path, then bind every result field other than that path."""
    require(result["scene"] == str(path.resolve()), "solver echoed a different scene path")
    return rt.digest(canonical({k: v for k, v in result.items() if k != "scene"}))


def hydraulic_response(binary, path):
    """Measure the two hourly transition coefficients from the pinned external solver's step response."""
    binary = binary.resolve()
    with binary.open("rb") as f:
        require(compare_digest(hashlib.file_digest(f, "sha256").hexdigest(), landfill.SIM), "unexpected external solver")
    # Solve the same two stores used in the original terrain study. The first hour starts empty.
    scene = canonical(landfill.scene(50, 55))
    require(not path.is_symlink() and payload.verified(path, rt.digest(scene), len(scene)) == scene,
            "unexpected hydraulic scene")

    def execute(*args):
        try:
            process = subprocess.run([str(binary), "--json", "system", str(path.resolve()), *args],
                                     capture_output=True, timeout=35, check=False)
        except subprocess.TimeoutExpired as exc:
            raise payload.Refusal(253, 5, "solver timeout", "Restore and retry the pinned executable.") from exc
        require(process.returncode == 0, "external flow calculation failed")
        return process.stdout
    validation = src.debris.decode_json(execute("--validate"), "validation")
    raw = execute()
    require(raw == execute(), "nonrepeatable hydraulic result")
    result = src.debris.decode_json(raw, "flow trace")
    require(validation["schema"] == "frankensim.system.validation.v1" and validation["valid"] is True
            and result["schema"] == "frankensim.system.result.v1"
            and validation["scene_schema"] == result["scene_schema"] == "frankensim.system.v1"
            and validation["scene_digest"] == result["scene_digest"]
            and validation["scene"] == str(path.resolve()), "wrong hydraulic scene")
    trace = landfill.verify_trace(result, 50, 55)
    coeff = []
    for name, fraction, (a, b) in zip(landfill.TAU, (.55, .45), weather.COEFF, strict=True):
        hourly = [p["values"][name+".volume_m3"]*1000 for p in result["samples"][::3600//landfill.STEP]]
        rate = 50*fraction/landfill.STORM
        decay, gain = hourly[2]/hourly[1]-1, hourly[1]/rate
        require(abs(decay-a) < 1e-9 and abs(gain-b) < 1e-9 and all(
            abs(decay*x + (gain*rate if i < landfill.STORM else 0) - y) < 1e-8
            for i, (x, y) in enumerate(zip(hourly[:-1], hourly[1:], strict=True))), "inconsistent hourly response")
        coeff.append([decay, gain])
    return dict(solver=landfill.SIM, scene=trace["scene"], input=rt.digest(scene),
                output_without_path=portable_result(result, path),
                steps=result["steps"], residual_j=result["totals"]["energy_residual_j"],
                worst_mm=trace["max_error_mm"], coefficients=coeff)


def study(parents, pins, tiles, receipt, noaa, binary, scene, cut):
    fac, base, wet = (parents[k] for k in PARENTS)
    require(base["format"] == relief.FORMAT and wet["format"] == weather.FORMAT
            and base["national_pin"] == fac["national_pin"] == wet["pins"]["national"]
            and base["grid"] == relief.N and base["step_m"] == relief.STEP and wet["solver"] == landfill.SIM
            and all(d["decision_grade"] is d["export_authorized"] is False for d in parents.values()),
            "different national cohorts or scene")
    for src_data in parents.values():
        facilities.available(src_data["known_from"], cut)
    response = hydraulic_response(binary, scene)
    echo, patches, meta = profiles(fac, tiles, receipt, cut)
    require(not base["records"].keys() & echo.keys(), "colliding source keys")
    rows = {k: dict(v, links=[]) for k, v in base["records"].items()}
    for key, row in echo.items():
        for national in row["links"]:
            if national in rows:
                rows[national]["links"].append(key)
    for row in rows.values():
        row["links"].sort()
    rows.update(echo)
    catalog, rain, temperature, census = climate.collect(noaa, wet["capture_pin"], cut)
    stations = climate.attach(rows, wet, catalog, rain, temperature)
    for row in rows.values():
        grid = row["grid"]
        data = patches if row["source"] == "echo" else base["patches"]
        row["full"] = grid is not None and data[grid]["valid"] == relief.N**2
    known = max(meta["known_from"], *(item["known_from"] for item in parents.values()))
    return dict(format=FORMAT, known_from=known, pins=pins, receipt=receipt, noaa=wet["capture_pin"],
                location_pin=meta["national_pin"], sources=meta["tiles"], patches=patches,
                records=rows, stations=stations, census=census, response=response, **CLAIMS)


def counts(rows):
    return dict(records=len(rows), full=sum(r["full"] for r in rows), missing=sum(r["grid"] is None for r in rows),
                years={y: dict(rain=sum(y in r["rain"] for r in rows), paired=sum(y in r["temp"] for r in rows),
                               runnable=sum(r["full"] and y in r["rain"] for r in rows),
                               thermal=sum(r["full"] and y in r["temp"] for r in rows),
                               two=sum(r["full"] and len(r["rain"].get(y, [])) > 1 for r in rows))
                       for y in map(str, climate.YEARS)})


def summary(data, pin):
    rows = list(data["records"].values())
    echo = [r for r in rows if r["source"] == "echo"]
    return dict(pin=pin, known_from=data["known_from"], pins=data["pins"], tiles=len(data["sources"]),
                receipt=data["receipt"], stations=len(data["stations"]), echo=counts(echo),
                all=counts(rows), solver=data["response"]["solver"], **CLAIMS)


def load(path, pin, cut):
    raw = payload.verified(path, pin, assets.LIMIT)
    data = src.debris.decode_json(raw, "storm study")
    require(canonical(data) == raw and data["format"] == FORMAT and data["response"]["solver"] == landfill.SIM
            and all(data[k] is value for k, value in CLAIMS.items()), "wrong storm format, solver or claims")
    facilities.available(data["known_from"], cut)
    return data


def metadata(data, pin, parents, pins, inputs, cut):
    require(data["pins"] == pins and data["receipt"] == inputs[1], "wrong parent or terrain receipt")
    rebuilt = study(parents, pins, *inputs, cut)
    require(canonical(data) == canonical(rebuilt), "different climate, surface or hydraulic response")
    return summary(data, pin)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="action", required=True)
    for name in ("capture", "build", "audit"):
        cmd = sub.add_parser(name)
        for key in (("facilities",) if name == "capture" else PARENTS):
            cmd.add_argument("--"+key, type=Path, required=True)
            cmd.add_argument("--"+key+"-pin", required=True)
        cmd.add_argument("--as-of", required=True)
        cmd.add_argument("--tiles", type=Path, required=True)
        if name == "capture":
            cmd.add_argument("--jobs", type=int, default=4)
            continue
        cmd.add_argument("--receipt", required=True)
        cmd.add_argument("--noaa", type=Path, required=True)
        cmd.add_argument("--binary", type=Path, required=True)
        cmd.add_argument("--scene", type=Path, required=True)
        if name == "build":
            cmd.add_argument("--out", type=Path, required=True)
        else:
            cmd.add_argument("--study", type=Path, required=True)
            cmd.add_argument("--pin", required=True)
    opts = parser.parse_args()
    fac = facilities.load(opts.facilities, opts.facilities_pin, opts.as_of)
    if opts.action == "capture":
        pin, _, points = locations(fac)
        return rt.seal(opts.tiles, rt.windows(points), pin, opts.jobs)
    inputs = opts.tiles, opts.receipt, opts.noaa, opts.binary, opts.scene
    pins = {k: getattr(opts, k+"_pin") for k in PARENTS}
    parents = dict(facilities=fac)
    for key in ("weather", "relief"):
        raw = payload.verified(getattr(opts, key), pins[key], assets.LIMIT)
        parents[key] = src.debris.decode_json(raw, key)
        require(canonical(parents[key]) == raw, "noncanonical " + key + " study")
    if opts.action == "audit":
        data = load(opts.study, opts.pin, opts.as_of)
        return metadata(data, opts.pin, parents, pins, inputs, opts.as_of)
    data = study(parents, pins, *inputs, opts.as_of)
    raw = canonical(data)
    require(len(raw) <= assets.LIMIT, "oversized storm study")
    assets.private(opts.out, raw)
    return summary(data, rt.digest(raw))


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
