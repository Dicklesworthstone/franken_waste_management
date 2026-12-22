"""Run the two original JavaScript engines offline and check every HPD drainage report field."""
import argparse
from collections import Counter
from itertools import product
from pathlib import Path
import sys

TOOLS = Path(__file__).resolve().parents[3]/"tools/decision_checks"
sys.path.insert(0, str(TOOLS))
sys.path.insert(1, str(Path(__file__).resolve().parent))
import hourly_drainage as study
from hourly_drainage import assets, canonical, drain, hourly, payload, require, src
from hourly_review import read
import storm_sections

# Translate the actual square on the north-up grid, not just the label on the list of stored offsets.
DIRECTIONS = {"center": [0, 0], "west": [-100, 0], "east": [100, 0], "north": [0, 100], "south": [0, -100]}
LAND = """
({heights,moves}) => {
  const bytes = Uint8Array.from(atob(heights), c => c.charCodeAt(0));
  const view = new DataView(bytes.buffer);
  const grid = Int32Array.from({length:65*65}, (_, i) => view.getInt16(2*i,true));
  if (bytes.length!==2*65*65 || grid.some(h=>h<0)) throw Error("incomplete terrain");
  const field = Storm.slopes(grid);
  return Object.fromEntries(Object.entries(moves).map(([label,[east,north]]) => {
    const c = Storm.catchment(field, {half:4,east:east/25,north:north/25});
    return [label,{cell_m2:c.cell_m2,upslope_m2:c.upslope_m2}];
  }));
}
"""

# The two engine scripts are also in storm.html, in that order. Exercise them without the display code.
RUN = """
({year, series, cell, physics, cases, trace, defaults}) => {
  const samples = new Array(24*(year === "2024" ? 366 : 365)).fill(0);
  for (const [hour, value] of series) samples[hour] = value;
  const sum = values => values.reduce((n, v) => n+v, 0);
  const amounts = [];
  for (let i=0; i<samples.length; i+=24) amounts.push(sum(samples.slice(i, i+24)));
  const windows = amounts.slice(2).map((v, i) => amounts[i]+amounts[i+1]+v);
  const wet = windows.indexOf(Math.max(...windows)), start = Math.min(wet, amounts.length-4);
  const rain = amounts.map(n => n*0.254), total = sum(samples)*0.254;
  const run = (k, outage, measured) => {
    const p = {...defaults, start, outage, thermal:false, days:4, trucks:2};
    const climate = {rain, total, wet};
    if (measured) climate.hourly = samples.map(n => n*0.254);
    if (trace) climate.hourLog = [];
    const result = Drainage.simulate(climate,cell,p,physics,physics.drainage.defaults,k,"selected",trace);
    return trace ? {...result,service_hours:climate.hourLog} : {layer:result.layer,service:result.service};
  };
  return {start,wettest:wet,scenarios:cases.map(([k,outage]) =>
    ({k,outage,uniform:run(k,outage,false),measured:run(k,outage,true)}))};
}
"""


def summarize(entries):
    result = Counter()
    for a, b in entries:
        result["pairs"] += 1
        result["trips_changed"] += a["service"]["trips"] != b["service"]["trips"]
        x, y = a["layer"], b["layer"]
        for key, field in (("marked", "first_mark"), ("excess", "first_excess")):
            position = int(x[field] is not None) + 2*int(y[field] is not None)
            result[key+"_"+("neither", "first_only", "second_only", "both")[position]] += 1
        delta = y["hours_at_mark"]-x["hours_at_mark"]
        result["shorter" if delta < 0 else "longer" if delta else "equal_duration"] += 1
    return {k: result[k] for k in ("pairs", "trips_changed", "shorter", "longer", "equal_duration",
            *(a+"_"+b for a in ("marked", "excess") for b in ("first_only", "second_only", "both", "neither")))}


def check_totals(rows, counts):
    pairs = {(row["inputs"]["id"], row["inputs"]["year"], c["k"], c["outage"]): c
             for row in rows for c in row["scenarios"]}
    timing, interruptions = {}, {}
    for k, outage in product(drain.CONDUCTIVITY, study.OUTAGES):
        tag = f"{k:g}-{outage}"
        cases = {(i, y): v for (i, y, speed, cause), v in pairs.items() if k == speed and outage == cause}
        timing[tag] = summarize((v["uniform"], v["measured"]) for v in cases.values())
        if outage != "none":
            for mode in study.TIMING:
                interruptions[tag+"-"+mode] = summarize((pairs[i, y, k, "none"][mode], v[mode])
                                                       for (i, y), v in cases.items())
    require(canonical(counts) == canonical(dict(timing=timing, interruptions=interruptions)),
            "different drainage comparison totals")


def coverage(data):
    result = {}
    for year in ("2024", "2025"):
        matched = {key: choices[year]["eligible"][0][0] for key, choices in data["links"].items()
                   if choices[year]["eligible"]}
        covered = set()
        for group in data["groups"].values():
            if all(k in matched for k in group["members"]) and len({
                    data["catalog"][matched[k]]["offset"] for k in group["members"]}) == 1:
                covered.update(group["members"])
        result[year] = dict(points=len(matched), gauges=len(set(matched.values())), complete_group_points=sorted(covered))
    return result


def audit(page, data, report, parent, relief):
    trace = report["action"] == "point"
    expected = {(i, y, pos) for i, item in data["links"].items() for y in ("2024", "2025")
                if item[y]["eligible"] for pos in DIRECTIONS}
    if trace:
        rows = [dict(inputs=report["inputs"], scenarios=[{k: report[k] for k in ("k", "outage", *study.TIMING)}])]
        key = tuple(report["inputs"][k] for k in ("id", "year", "position"))
        require(key in expected
                and report["k"] in drain.CONDUCTIVITY and report["outage"] in study.OUTAGES,
                "unsupported point replay")
        expected = {key}
        selections = [(report["k"], report["outage"])]
    else:
        rows = report["rows"]
        selections = list(product(drain.CONDUCTIVITY, study.OUTAGES))
    params = dict(coefficients=data["response"]["coefficients"], cover=drain.case.COVER,
                  assumptions=drain.case.ASSUME, drainage=drain.controls())
    totals, fields, years = Counter(), {}, set()
    for item in rows:
        saved = item["inputs"]
        point, year, pos = saved["id"], saved["year"], saved["position"]
        require(item.keys() == {"inputs", "scenarios"} and (point, year, pos) in expected,
                "unknown or duplicate drainage placement")
        expected.remove((point, year, pos))
        gauge, distance = data["links"][point][year]["eligible"][0]
        if point not in fields:
            source, grid, row = data["records"][point], relief["records"][point], parent["records"][point]
            require(grid["point"] == row["point"] == source["point"] and row["grid"] == grid["grid"]
                    and canonical(source["cell"]) == canonical(row["cell"]), "changed point projection")
            raw = relief["patches"][grid["grid"]]["heights"]
            fields[point] = page.evaluate(LAND, dict(heights=raw, moves=DIRECTIONS))
            require(source["cell"]["offsets_m2"] == [fields[point][p]["upslope_m2"] for p in DIRECTIONS],
                    "shifted catchments disagree with terrain")
        site = fields[point][pos]
        station = data["catalog"][gauge]
        obs = station["years"][year]
        actual = page.evaluate(RUN, dict(year=year, series=obs["wet"], cell=site, physics=params, cases=selections,
                                         trace=trace, defaults=drain.case.DEFAULT))
        inputs = dict(id=point, year=year, position=pos, station=gauge, gauge_m=distance, cell=site, offset=station["offset"],
                      hundredths=sum(v for _, v in obs["wet"]), wettest=actual["wettest"], start=actual["start"])
        require(canonical(inputs) == canonical(saved), "different point, gauge or interruption")
        try:
            storm_sections.check(actual["scenarios"], item["scenarios"], totals)
        except ValueError as exc:
            raise ValueError(f"{point} {year} {pos} {exc}") from exc
        years.add((point, year))
        totals["placements"] += 1
        totals["annual_runs"] += 2*len(selections)
        totals["cell_hours"] += 2*len(selections)*24*obs["rows"]
    require(not expected and totals["annual_runs"] > 0, "missing drainage comparisons")
    totals.update(point_years=len(years), terrain_points=len(fields), catchments=len(fields)*len(DIRECTIONS))
    if not trace:
        require(report["counts"].keys() == DIRECTIONS.keys(), "missing placement summary")
        for pos in DIRECTIONS:
            check_totals([row for row in rows if row["inputs"]["position"] == pos], report["counts"][pos])
    return totals


def main():
    from playwright.sync_api import Error, sync_playwright
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--study", type=Path, required=True)
    parser.add_argument("--pin", required=True)
    parser.add_argument("--as-of", required=True)
    parser.add_argument("--dispatch", type=Path, required=True)
    parser.add_argument("--relief", type=Path, required=True)
    parser.add_argument("--report", type=Path, required=True)
    parser.add_argument("--report-pin", required=True)
    parser.add_argument("--out", type=Path, required=True)
    args = parser.parse_args()
    data = hourly.load(args.study, args.pin, args.as_of)
    parent = hourly.dispatch.load(args.dispatch, data["dispatch_pin"], args.as_of)
    relief = read(args.relief, parent["relief_pin"])
    require(canonical(parent["response"]) == canonical(data["response"]), "different response coefficients")
    report = read(args.report, args.report_pin)
    before = study.method()
    trace = report["action"] == "point"
    fields = {"inputs", "outage", "k", *study.TIMING} if trace else {"rows", "counts"}
    meta = dict(format=study.FORMAT, study=args.pin, method=before, receipt=data["receipt"], known_from=data["known_from"],
                geometry=drain.GEOMETRY, mark_m=.30, local_defaults=drain.case.DEFAULT, coverage=coverage(data),
                east_north_m=DIRECTIONS,
                action="point" if trace else "population", **study.CLAIMS)
    require(report.keys() == meta.keys() | fields
            and canonical(meta) == canonical({k: report[k] for k in meta}), "wrong drainage scope, method or coverage")
    errors = []
    try:
        with sync_playwright() as pw:
            with pw.chromium.launch(channel="chrome", headless=True,
                                    args=["--disable-background-networking", "--mute-audio"]) as browser:
                page = browser.new_page(offline=True)
                page.on("pageerror", lambda error: errors.append(error))
                page.on("request", lambda request: errors.append(request))
                for name in ("storm_model.js", "storm_drainage.js"):
                    page.add_script_tag(content=(TOOLS/name).read_text(encoding="utf-8"))
                totals = audit(page, data, report, parent, relief)
    except Error as exc:
        raise ValueError("offline point replay failed "+str(exc)[:240]) from exc
    require(not errors and before == study.method(), "network request, script error or changed model")
    receipt = dict(study=args.pin, dispatch=data["dispatch_pin"], relief=parent["relief_pin"],
                   report=args.report_pin, method=before, checks=totals, **study.CLAIMS)
    assets.private(args.out, canonical(receipt))
    return receipt


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
