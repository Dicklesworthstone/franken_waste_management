"""Drive the external FrankenSim executable with a complete station year. Compare every hour to the offline reduction."""
import argparse
import hashlib
from hmac import compare_digest
import math
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools/decision_checks"))
import storm
import storm_case as case
from storm import assets, canonical, landfill, payload, require, src

SECONDS = 24*3600


def inputs(rain, temperature, settings, cell):
    """Normalize by the square's horizontal area. Only water rate and clock time enter the solver file."""
    multiple = 1+cell["upslope_m2"]/cell["cell_m2"]*(1-settings["divert"]/100)*case.ASSUME["runoff"]
    snow = total = 0.
    liquid = []
    for day, amount in enumerate(rain):
        if settings["thermal"]:
            t = temperature[day]
            held = amount*min(1., max(0., (2-t)/3))
            melt = min(held+snow, case.ASSUME["melt"]*max(0, t))
            snow += held-melt
            amount += melt-held
        require(amount >= -1e-9 and snow >= -1e-9, "unbalanced melting")
        liquid.append(multiple*max(0., amount))
        total += amount
    require(abs(total+snow-math.fsum(rain)) < 1e-8, "water missing from the weather input")
    return liquid, snow


def circuit(daily, share):
    device = landfill.scene(50, 55)
    device.update(duration=f"{len(daily)*SECONDS} s", sample_every="3600 s")
    for e in device["elements"]:
        if e["kind"] == "flow_source":
            fraction = share if e["id"] == "slow_input" else 1-share
            e["flow"]["held_table"] = [[f"{i*SECONDS} s", f"{-mm*fraction/(1000*SECONDS):.22f} m^3/s"]
                                       for i, mm in enumerate(daily)]
    return device


def reconcile(result, daily, share, response):
    rows = result["samples"]
    seconds = len(daily)*SECONDS
    require(result["steps"] == result["ledger_steps"] == seconds//landfill.STEP and
            len(rows) == len(daily)*24+1 and result["time_s"] == seconds and
            abs(result["totals"]["energy_residual_j"]) < 1e-8,
            "incomplete or unbalanced annual circuit")
    report = {}
    scale = max(1., max(daily))
    for name, part, (decay, gain) in zip(("surface", "slow"), (1-share, share), response, strict=True):
        tau = landfill.TAU[name]
        exact_step = math.exp(-1/tau)
        old = reduced = exact = discharged = worst = analytic = max_storage = 0.
        for i, row in enumerate(rows):
            require(row["time_s"] == i*3600, "unexpected annual solver clock")
            amount = 0 if i == 0 else daily[(i-1)//24]*part/24
            exact = exact*exact_step + amount*tau*(1-exact_step)
            reduced = reduced*decay + amount*gain
            stock = 1000*row["values"][name+".volume_m3"]
            # The reported resistance flow is for the last 300 s, not a whole-hour mean.
            release = old+amount-stock
            require(math.isfinite(stock) and stock >= 0 and release >= -1e-9 and (i or stock == 0)
                    and abs(stock-reduced) < 1e-7 and abs(stock-exact) < .00004*scale,
                    "wrong "+name+" stock at hour "+str(i))
            max_storage = max(max_storage, stock)
            worst = max(worst, abs(stock-reduced))
            analytic = max(analytic, abs(stock-exact))
            discharged += release
            old = stock
        require(abs(old+discharged-part*math.fsum(daily)) < 1e-7, "annual circuit does not close")
        report[name] = dict(peak_mm=max_storage, final_mm=old, discharged_mm=discharged,
                            max_reduced_error_mm=worst, max_continuous_error_mm=analytic)
    return report


def execute(binary, folder, scene, daily, share, response):
    folder.mkdir(mode=0o700)
    p = folder / "weather.json"
    assets.private(p, canonical(scene))

    def invoke(*args):
        try:
            process = subprocess.run([str(binary), "--json", "system", str(p.resolve()), *args],
                                     capture_output=True, timeout=300, check=False)
        except subprocess.TimeoutExpired as exc:
            raise payload.Refusal(253, 5, "annual solver timeout", "Retry on the host with the pinned solver.") from exc
        require(process.returncode == 0, "annual solver failure")
        return process.stdout

    checked = src.debris.decode_json(invoke("--validate"), "annual circuit")
    raw = invoke()
    require(raw == invoke(), "nonrepeatable annual circuit")
    data = src.debris.decode_json(raw, "annual result")
    require(checked["valid"] is True and checked["schema"] == "frankensim.system.validation.v1"
            and checked["scene_schema"] == scene["schema"] == data["scene_schema"]
            and checked["scene"] == str(p.resolve()) and checked["scene_digest"] == data["scene_digest"]
            and data["schema"] == "frankensim.system.result.v1", "wrong annual circuit")
    digest = storm.portable_result(data, p)
    values = reconcile(data, daily, share, response)
    assets.private(folder / "annual.result.json", raw)
    return dict(scene=data["scene_digest"], output_without_path=digest, steps=data["steps"],
                samples=len(data["samples"]), residual_j=data["totals"]["energy_residual_j"], stores=values)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    for k in ("study", "relief", "binary", "out"):
        ap.add_argument("--"+k, required=True, type=Path)
    ap.add_argument("--pin", required=True)
    ap.add_argument("--as-of", required=True)
    args = ap.parse_args()
    binary = args.binary.resolve()
    with binary.open("rb") as f:
        require(compare_digest(hashlib.file_digest(f, "sha256").hexdigest(), landfill.SIM), "different solver")
    study = storm.load(args.study, args.pin, args.as_of)
    base = src.debris.decode_json(payload.verified(args.relief, study["pins"]["relief"], assets.LIMIT), "relief")
    args.out.mkdir(mode=0o700)
    runs = []
    for year in ("2024", "2025"):
        for index, key in enumerate(("echo:2202787", "hh:1003937")):
            for thermal in (False, True):
                settings = case.options({"thermal": thermal})
                gauges = study["records"][key]["rain"][year]
                for order, (station, _) in enumerate(gauges):
                    _, rain, temp = case.forcing(study, key, year, station, thermal)
                    modeled = case.run(study, base, key, year, settings, station)
                    cell, ledger = modeled["cell"], modeled["operation"]
                    daily, retained = inputs(rain, temp, settings, cell)
                    fraction = case.COVER[settings["cover"]]
                    scene = circuit(daily, fraction)
                    folder = args.out / f"{year}-{index}-{order}-{int(thermal)}"
                    result = execute(binary, folder, scene, daily, fraction, study["response"]["coefficients"])
                    rapid, slow = (result["stores"][k] for k in ("surface", "slow"))
                    unit = cell["cell_m2"]/1000
                    require(abs(rapid["final_mm"]*unit-ledger["fast"]) < 1e-5
                            and abs(slow["final_mm"]*unit-ledger["slow"]) < 1e-5
                            and abs(rapid["discharged_mm"]*unit-ledger["surface"]) < 1e-5
                            and abs(slow["discharged_mm"]*unit+settings["moisture"]*len(rain)-ledger["pumped"]
                                    -ledger["sump"]-ledger["deficit"]) < 1e-5,
                            "full-year external response disagrees with service ledger")
                    runs.append(dict(year=year, id=key, gauge=station, thermal=thermal, snow_mm=retained,
                                     total_mm=math.fsum(daily), **result))
                    print("replayed", folder.name, result["steps"], file=sys.stderr, flush=True)
    require(len(runs) == 16, "two years, points, gauges and phase choices are required")
    return dict(study=args.pin, solver=landfill.SIM, cases=runs, hours=sum(r["samples"]-1 for r in runs),
                steps=sum(r["steps"] for r in runs), repetitions=2, calibrated=False, export_authorized=False)


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
