"""Build the private EPA landfill gas study and inspect a subpart filing."""
import argparse
from collections import Counter, defaultdict
from datetime import datetime
from decimal import Decimal
import hashlib
from hmac import compare_digest
import math
from pathlib import Path
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import landfill
import us_assets as assets
from landfill import canonical, digest, payload, private, require, src

FORMAT = "fwaste-landfill-gas-v1"
ARCHIVE = "epa.ghgrp_hh_tt-rows"
TABLES = dict(hh_landfill_info=16444, tt_landfill_details=3082,
              hh_subpart_level_information=16484, tt_subpart_ghg_info=8821,
              hh_gas_collection_system_detls=12176, hh_cover_type_details=26341,
              hh_gas_collection_mnthly_detls=6083, tt_lf_gas_coll_details=132,
              hh_hist_yr_waste_qty_detl=557163, hh_waste_qty_details=155022,
              hh_hist_yr_waste_qty=689312, hh_ann_waste_disposal_qty=116619)
# Pairs of source columns in HH and TT order. An empty source cell stays null.
COMMON = {
    "model": ("annual_modeled_ch4_generation", "annualmodeledch4gentt1"),
    "mcf": ("annual_mcf_value", "mcf_value"),
    "fraction": ("methane_frac_deter_annual_valu", "fraction_methane_in_lf_gas"),
    "gas": ("does_lndfil_have_gas_clct", "landfill_gas_coll_system_indic"),
    "recirculation": ("leachate_recirculation_used", "leachate_recirculation_indica"),
    "passive": ("passive_vents_or_flares", "passive_vent_flare_indicator"),
}
SYSTEM = {
    "recovered": ("annual_qty_recoverd_ch4_eq_hh4", "annual_qty_recov_methane_hh4"),
    "flow": ("annual_landfill_gas_flow", "annual_vol_landfill_gas_flow"),
    "concentration": ("annl_avg_methane_concentration", "annual_average_methane_concen"),
    "efficiency": ("est_gas_collection_efficiency",)*2,
    "wells": ("number_of_wells",)*2,
    "hours": ("gcs_annual_operating_hours", "gas_coll_system_ann_oper_hrs"),
    "destruction": ("ch4_destruction_location", "on_site_destruction_indicator"),
    "wetCH4": ("ch4_conc_measured_wet_basis", "is_ch4_conc_wet_basis_indicatr"),
    "wetFlow": ("lndfil_gas_flow_mesr_wet_basis", "is_lfg_flow_wet_basis_indicatr"),
    "hh5": ("equation_hh5_result", "modeled_methane_gen_eq_hh5"),
    "hh6": ("equation_hh6_result", "methane_emission_eq_hh6"),
    "hh7": ("equation_hh7_result", "meas_methane_gen_eq_hh7"),
    "hh8": ("equation_hh8_result", "methane_emission_eq_hh8"),
}
MONTH = {
    "month": ("month_name",)*2,
    "water": ("avg_mnthly_moisture_content", "average_moisture_content"),
    "pressure": ("average_monthly_pressure", "average_pressure"),
    "temperature": ("average_monthly_temperature", "average_temperature"),
}
COMPONENT = {
    "share": ("percent_by_weight", "histyr_percent_by_weight"),
    "doc": ("degradable_organic_carbon_val", "histyr_doc_val"),
    "docf": ("fraction_of_doc_dissimilated", "histyr_fraction_of_doc_diss"),
    "k": ("decay_rate", "histyr_decay_rate"),
}
LAG = (0.75, 1., 1.25)
CONDUCTANCES = (50, 200, 600)


def rows(docs, tables=TABLES):
    """Read selected complete tables with their retained page and one-based row."""
    expected = {name: TABLES[name] for name in tables}
    totals = Counter()
    for page in src.archive(ARCHIVE):
        url = page["url"].split("/")
        name = url[4]
        if name not in expected:
            continue
        ref = name+"-"+url[6]
        start, end = map(int, url[6].split(":"))
        batch = src.debris.decode_json(page["body"], name, parse_float=str, parse_int=str)
        require(start == totals[name] and end == start+9999 and ref not in docs
                and len(batch) == min(10000, expected[name]-start), "incomplete GHGRP table "+name)
        docs[ref] = src.citation(page)
        totals[name] += len(batch)
        for n, item in enumerate(batch, 1):
            yield name, item, [ref, n]
    require(totals == expected, "incomplete GHGRP archive")


def project(item, fields, second):
    return {label: item[keys[second]] for label, keys in fields.items()}


def merge(filing, fields, ref):
    # TT repeats facility-year scalars for each cover. Repeated values contribute once.
    require(all(k not in filing or filing[k] == v for k, v in fields.items()),
            "conflicting annual landfill gas values")
    filing.update(fields)
    filing["refs"].append(ref)


def filings(docs):
    annual = defaultdict(lambda: dict(refs=[], cover=[], monthly=[]))
    parts = defaultdict(lambda: defaultdict(list))
    weights = defaultdict(lambda: defaultdict(list))
    for table, item, ref in rows(docs):
        key = table[:2]+":"+item["facility_id"]
        tt = table.startswith("tt_")
        year = int(item["reporting_year"])
        if table in ("hh_hist_yr_waste_qty", "hh_ann_waste_disposal_qty"):
            if year == 2020:
                old = table.startswith("hh_hist")
                x = item["hist_waste_disposal_year" if old else "waste_disp_reporting_year"]
                total = item["histyr_ann_wste_disposal_qty" if old else "total_waste_disposal_qty_ry"]
                require(x is not None or total is None, "undated disposal quantity")
                weights[key][int(x) if x is not None else None].append(dict(t=total, ref=ref))
            continue
        if table in ("hh_hist_yr_waste_qty_detl", "hh_waste_qty_details"):
            if year in (2020, 2023):
                old = table.startswith("hh_hist")
                x = int(item["hist_waste_disposal_year" if old else "year_waste_disposed"])
                material = item["wastecompositiontype"] or item["modifiedbulkwastetype"] or item["bulkwastetype"]
                parts[key, year][x].append(dict(project(item, COMPONENT, old), material=material, ref=ref))
            continue
        if "subpart" in table:
            if item["ghg_name"] == "METHANE":
                f = annual[key, year]
                require("emitted" not in f, "duplicate methane quantity")
                merge(f, dict(emitted=item["ghg_quantity"]), ref)
        elif table in ("hh_gas_collection_mnthly_detls", "tt_lf_gas_coll_details"):
            annual[key, year]["monthly"].append(dict(project(item, MONTH, tt), ref=ref))
        elif table == "hh_gas_collection_system_detls":
            merge(annual[key, year], project(item, SYSTEM, tt), ref)
        else:
            f = annual[key, year]
            if table != "hh_cover_type_details":
                fields = project(item, COMMON, tt)
                if table == "hh_landfill_info":
                    fields.update(open=item["is_landfill_open"], first=item["first_yr_lndfil_accepted_waste"],
                                  last=item["last_yr_lndfil_accepted_waste"], capacity=item["landfill_capacity"])
                if tt:
                    fields.update(project(item, SYSTEM, tt))
                merge(f, fields, ref)
            if tt or table == "hh_cover_type_details":
                area = item["lf_surfacearea_by_covertype" if tt else "surface_area"]
                f["cover"].append(dict(kind=item["cover_type_name"], area=area, ref=ref))
    return annual, parts, weights


def generation(cohorts, year, factor=1.):
    """Annual increment of first-order decay, starting after the year of disposal."""
    return math.fsum(p * math.exp(-factor*k*(year-x-1)) * -math.expm1(-factor*k)
                     for x, p, k in cohorts if x < year)


def kinetics(cohorts, report, first, last):
    if not all(report[k] is not None for k in ("mcf", "fraction", "model")):
        return dict(status="missing_coefficients")
    mcf, fraction = Decimal(report["mcf"]), Decimal(report["fraction"])
    if not (0 <= mcf <= 1 and 0 <= fraction <= 1):
        return dict(status="invalid_coefficients")
    decay, issues = [], []
    years = [c["year"] for c in cohorts]
    if not years or years != list(range(first, last+1)):
        return dict(status="gap")
    for c in cohorts:
        x = c["year"]
        if c["t"] is None or Decimal(c["t"]) < 0:
            return dict(status="missing_or_invalid_disposal", year=x)
        tonnes = Decimal(c["t"])
        if not tonnes:
            continue
        if not c["parts"] or any(p[k] is None for p in c["parts"] for k in COMPONENT):
            return dict(status="missing_components", year=x)
        weight = sum(Decimal(p["share"]) for p in c["parts"])
        if weight != 1:
            issues.append(dict(year=x, share=str(weight)))
        for p in c["parts"]:
            share, doc, docf, k = (Decimal(p[key]) for key in ("share", "doc", "docf", "k"))
            if min(share, doc, docf, k) < 0 or max(share, doc, docf) > 1:
                return dict(status="invalid_component", year=x)
            potential = tonnes*share*doc*docf*mcf*fraction*16/12
            decay.append((x, float(potential), float(k)))
    if issues:
        return dict(status="component_weights", discrepancies=issues)
    return dict(decay=decay)


def replay(history, cohorts, report):
    if report is None:
        return dict(status="no_2023_filing")
    if history not in ("negative_remainder", "nonnegative_remainder"):
        return dict(status=history or "missing_history")
    terms = kinetics(cohorts, report, cohorts[0]["year"] if cohorts else 2023, 2023)
    if "decay" not in terms:
        return terms
    decay = terms["decay"]
    value = generation(decay, 2023)
    model = float(report["model"])
    result = dict(rebuilt=value, delta=value-model)
    if abs(value-model) > 0.01*model:
        return dict(result, status="generation_discrepancy")
    if history == "negative_remainder":
        return dict(result, status="negative_remainder")
    return dict(result, status="sensitivity",
                paths=[[generation(decay, t, f) for t in range(2024, 2054)] for f in LAG])


def closed_trial(report, weights, parts):
    """The 2020 submission alone decides eligibility, parameters and predictions."""
    require(report["year"] == 2020 and report["open"] == "N", "wrong closure vintage")
    cohorts = []
    for x in sorted((weights.keys() | parts.keys()) - {None}):
        entries = weights.get(x, [])
        totals = {None if e["t"] is None else Decimal(e["t"]) for e in entries}
        t = next(iter(totals)) if len(totals) == 1 else None
        cohorts.append(dict(year=x, t=str(t) if t is not None else None, citations=[e["ref"] for e in entries],
                            parts=parts.get(x, [])))
    result = dict(cohorts=cohorts, blank_rows=[e["ref"] for e in weights.get(None, [])])
    if report["first"] is None or report["last"] is None:
        return dict(result, status="missing_operating_years")
    first, last = int(report["first"]), int(report["last"])
    if not 1800 <= first <= last <= 2020 or any(
            not first <= c["year"] <= last and (c["t"] is None or Decimal(c["t"]) != 0) for c in cohorts):
        return dict(result, status="inconsistent_operating_years")
    active = [c for c in cohorts if first <= c["year"] <= last]
    terms = kinetics(active, report, first, last)
    if "decay" not in terms:
        return dict(result, **terms)
    result["rebuilt"] = generation(terms["decay"], 2020)
    model = float(report["model"])
    if abs(result["rebuilt"]-model) > 0.01*model:
        return dict(result, status="generation_discrepancy")
    if report["capacity"] is None or sum(Decimal(c["t"]) for c in active) > Decimal(report["capacity"]):
        return dict(result, status="capacity_check")
    path = [generation(terms["decay"], y) for y in (2021, 2022, 2023)]
    return dict(result, status="held_out", predicted=path, baseline=model)


def compare(trial, reports):
    observed = {r["year"]: float(r["model"]) for r in reports if r["model"] is not None}
    errors = []
    for year, predicted in enumerate(trial["predicted"], 2021):
        if year not in observed:
            return None
        errors.append((abs(predicted-observed[year]), abs(trial["baseline"]-observed[year])))
    return [math.fsum(series)/3 for series in zip(*errors)]


def validation(records):
    trials = [r["trial"] for r in records.values() if "trial" in r]
    scores = [t["mae"] for t in trials if t.get("mae") is not None]
    return dict(eligible=len(trials), outcomes=Counter(t["status"] for t in trials),
                scored=len(scores), improved=sum(a < b for a, b in scores),
                tied=sum(a == b for a, b in scores),
                mean_absolute_t=[math.fsum(v)/len(scores) for v in zip(*scores)])


def header(conductance):
    def vessel(name, volume, pressure, tracer):
        return dict(id=name, kind="gas_volume", gas_constant="287 J/kg/K", heat_capacity_ratio=1.4,
                    volume=f"{volume} m^3", pressure=f"{pressure} Pa", temperature="293.15 K", carried=[tracer])
    return dict(schema="frankensim.system.v1", duration="120 s", step="0.25 s", sample_every="1 s",
                elements=[vessel("outside", 20, 101325, 1.), vessel("header", 1, 99325, 0.),
                          dict(id="leak", kind="restriction", carried=1, conductance=f"{conductance} g/s/MPa")],
                connections=[dict(join=["outside.stream", "leak.a"]), dict(join=["header.stream", "leak.b"]),
                             dict(prescribe="outside.heat", heat_rate="0 W"), dict(prescribe="header.heat", heat_rate="0 W")])


def validate_run(result, conductance):
    totals = result["totals"]
    require(result["schema"] == "frankensim.system.result.v1" and result["scene_schema"] == "frankensim.system.v1"
            and result["steps"] == 480 and len(result["samples"]) == 121
            and abs(totals["energy_residual_j"]) < 1e-6 and abs(totals["mass_residual_kg"]) < 1e-10
            and abs(totals["carried_residual_kg"][0]) < 1e-10, "gas conservation failure")
    p0, p1, rt = 101325, 99325, 287*293.15
    last = None
    for t, sample in enumerate(result["samples"]):
        v = sample["values"]
        a, b = (v[k+".pressure_pa"] for k in ("outside", "header"))
        m, n = (v[k+".mass_kg"] for k in ("outside", "header"))
        tracer = v["header.carried0"]
        require(sample["time_s"] == t and 0 <= tracer < 1 and m > 0 and n > 0 and a > b > 0
                and abs(20*a+b-(20*p0+p1)) < 1e-5
                and abs(m+n-(20*p0+p1)/rt) < 1e-9 and abs(n*(1-tracer)-p1/rt) < 1e-9
                and abs(20*a-287*m*v["outside.temperature_k"]) < 1e-5
                and abs(b-287*n*v["header.temperature_k"]) < 1e-5, "invalid gas sample")
        if last is None:
            require((a, b, tracer) == (p0, p1, 0), "wrong initial gas state")
        else:
            gap, mass = last
            # Over one second of falling differential the mass gain lies between the
            # two endpoint flow rates integrated for one second.
            c = conductance*1e-9
            require(a-b < gap and c*(a-b)-1e-12 <= n-mass <= c*gap+1e-12, "gas flow outside endpoint bounds")
        last = a-b, n


def simulate(binary, folder):
    with binary.open("rb") as stream:
        require(compare_digest(hashlib.file_digest(stream, "sha256").hexdigest(), landfill.SIM),
                "unexpected FrankenSim executable")
    folder.mkdir(mode=0o700)
    runs = []
    for c in CONDUCTANCES:
        path = folder/f"header-{c}.json"
        private(path, canonical(header(c)))

        def run(*flags):
            try:
                proc = subprocess.run([str(binary.resolve()), "--json", "system", path.name, *flags],
                                      cwd=folder, capture_output=True, timeout=45)
            except subprocess.TimeoutExpired as exc:
                raise payload.Refusal(253, 5, "solver timeout", "Retry the pinned solver.") from exc
            require(proc.returncode == 0, "FrankenSim failed on "+path.name)
            return proc.stdout

        valid = src.debris.decode_json(run("--validate"), "header validation")
        raw = run()
        require(raw == run(), "nonrepeatable solver output")
        result = src.debris.decode_json(raw, "gas header")
        require(valid["valid"] is True and valid["schema"] == "frankensim.system.validation.v1"
                and valid["scene_schema"] == result["scene_schema"]
                and compare_digest(valid["scene_digest"], result["scene_digest"]), "invalid gas solver receipt")
        validate_run(result, c)
        private(folder/f"header-{c}.result.json", raw)
        runs.append(result)
    return runs


# Canonical solver results from the three pinned scenes. Publication rechecks the
# trajectory and conservation even on machines where the solver cannot execute.
RESULTS = ("f14464df87fc689bf5150948f899686c1a8ca9797ddb6ae7f2f2a0ccf4c73ff0",
           "be14badd69c93682b0f835aa635684becaf8259128b780a7c9f8e1f309dba7dc",
           "d1f323b70d2eaa981b51859075a2b12945ad5c11f950fa82bcc49d200d17123e")


def study(inventory, national_pin, runs):
    require(inventory["scope"] == "rcra" and not inventory["isolated"]
            and compare_digest(payload.archive(ARCHIVE)[1], src.ghgrp.DIGEST), "unexpected national or gas source")
    experiments = []
    for c, result, expected in zip(CONDUCTANCES, runs, RESULTS, strict=True):
        validate_run(result, c)
        require(compare_digest(digest(canonical(result)), expected), "different gas solver run")
        experiments.append(dict(conductance=c, input_sha256=digest(canonical(header(c))), result=result))
    docs, records = {}, {}
    annual, parts, weights = filings(docs)
    for r in inventory["records"]:
        if r["source"] not in ("hh", "tt"):
            continue
        key = r["id"]
        require(key == r["source"]+":"+r["reporter"] and key not in records, "invalid national gas identity")
        reports = []
        for event in r["history"]:
            year = event["year"]
            f = annual.pop((key, year))
            require(f["gas"] == event["gas"] and "model" in f and "emitted" in f,
                    "gas history disagrees with national record")
            reports.append(dict(f, year=year))
        history = r["details"].get("History check")
        components = parts.pop((key, 2023), {})
        cohorts = []
        for row in r.get("disposal_ry2023", []):
            cohorts.append(dict(row, parts=components.pop(row["year"], [])))
            for ref, _ in row["citations"]:
                require(docs[ref] == inventory["sources"][ref], "disposal page mismatch")
        require(not components, "unmatched disposal components")
        model = (replay(history, cohorts, next((f for f in reports if f["year"] == 2023), None))
                 if r["source"] == "hh" else dict(status="industrial"))
        records[key] = dict(name=r["name"], state=r["state"], city=r["city"], reports=reports, history=history,
                            revisions=r["details"].get("Years differing from 2023 submission", []),
                            balance_t=r["details"].get("Design minus disposal (t)"),
                            cohorts=cohorts, replay=model)
        closed = next((f for f in reports if f["year"] == 2020 and f.get("open") == "N"), None)
        earlier = parts.pop((key, 2020), {})
        if closed:
            trial = closed_trial(closed, weights.get(key, {}), earlier)
            if "predicted" in trial:
                trial["mae"] = compare(trial, reports)
            records[key]["trial"] = trial
    require(not annual and not parts and len(records) == 1528 and
            all(d["captured_at"] <= inventory["known_from"] for d in docs.values()), "incomplete gas release")
    return dict(format=FORMAT, national_pin=national_pin, known_from=inventory["known_from"],
                ghgrp_warc_sha256=src.ghgrp.DIGEST, sources=docs, records=records, validation=validation(records),
                solver=landfill.SIM, experiments=experiments, factors=list(LAG),
                calibrated=False, decision_grade=False, export_authorized=False, complete_census=False)


def summary(data, pin):
    records = data["records"]
    return dict(pin=pin, known_from=data["known_from"], national_pin=data["national_pin"], solver=landfill.SIM,
                template=digest(Path(__file__).with_name("methane.html").read_bytes()),
                records=len(records), reporters=len({key.split(":")[1] for key in records}),
                filings=sum(len(r["reports"]) for r in records.values()),
                components=sum(len(c["parts"]) for r in records.values() for c in r["cohorts"]),
                status=Counter(r["replay"]["status"] for r in records.values()), validation=data["validation"],
                reconstructed=sum("rebuilt" in r["replay"] for r in records.values()),
                export_authorized=False, decision_grade=False)


def available(data, cut):
    for date in (data["known_from"], cut):
        require(datetime.strptime(date, "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z" == date, "invalid UTC date")
    if cut < data["known_from"]:
        raise payload.Refusal(253, 5, "gas release unavailable", "Retry at "+data["known_from"]+" or later.")
    require(data["format"] == FORMAT and compare_digest(data["ghgrp_warc_sha256"], src.ghgrp.DIGEST)
            and compare_digest(data["solver"], landfill.SIM) and all(data[k] is False for k in
            ("calibrated", "decision_grade", "export_authorized", "complete_census")), "invalid methane claims")


def metadata(data, inventory, national_pin, pin, cut):
    available(data, cut)
    require(compare_digest(data["national_pin"], national_pin), "wrong national gas inventory")
    rebuilt = study(inventory, national_pin, [e["result"] for e in data["experiments"]])
    require(canonical(data) == canonical(rebuilt), "methane projection differs from the source replay")
    return summary(data, pin)


def render(data, pin, *, plumes=False):
    template = Path(__file__).with_name("methane.html").read_bytes()
    require(template.count(b"__METHANE__") == 1, "invalid gas template")
    view = dict(data, pin=pin, plumes=plumes)
    return template.replace(b"__METHANE__", canonical(view).replace(b"<", b"\\u003c"))


def originals(key, year, refs, docs):
    """Resolve page-local row numbers against the pinned WARC without a network request."""
    wanted = defaultdict(set)
    for page, n in refs:
        require(type(n) is int and n > 0, "invalid source row")
        wanted[page].add(n)
    found = []
    for page in src.archive(ARCHIVE):
        url = page["url"].split("/")
        ref = url[4]+"-"+url[6]
        if ref not in wanted:
            continue
        require(src.citation(page) == docs[ref] and url[4].startswith(key[:2]+"_"), "wrong gas source page")
        batch = src.debris.decode_json(page["body"], ref, parse_float=str, parse_int=str)
        for n in sorted(wanted.pop(ref)):
            row = batch[n-1]
            require(row["facility_id"] == key.split(":")[1] and int(row["reporting_year"]) == year,
                    "source row belongs to another filing")
            found.append(dict(ref=[ref, n], row=row))
    require(not wanted and found, "missing original gas rows")
    return found


def inspect(data, key, year, cut, original_rows=False):
    available(data, cut)
    r = data["records"].get(key)
    report = next((f for f in r["reports"] if f["year"] == year), None) if r else None
    if report is None:
        raise payload.Refusal(253, 5, "no such subpart filing", "Select a reported year and an hh: or tt: ID.")
    refs = report["refs"] + [x["ref"] for k in ("monthly", "cover") for x in report[k]]
    result = dict(id=key, name=r["name"], state=r["state"], filing=report, known_from=data["known_from"],
                  ghgrp_warc_sha256=data["ghgrp_warc_sha256"], national_pin=data["national_pin"],
                  calibrated=False, decision_grade=False, export_authorized=False)
    if year == 2023 and key.startswith("hh:"):
        result.update({k: r[k] for k in ("cohorts", "history", "replay", "balance_t", "revisions")})
        result["factors"] = data["factors"]
    if year == 2020 and "trial" in r:
        result["trial"] = r["trial"]
        refs.extend(r["trial"]["blank_rows"])
    for c in result.get("cohorts", result.get("trial", {}).get("cohorts", [])):
        refs.extend(c["citations"]+[p["ref"] for p in c["parts"]])
    if original_rows:
        result["original_rows"] = originals(key, year, refs, data["sources"])
    return dict(result, sources={ref: data["sources"][ref] for ref, _ in refs})


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    build = commands.add_parser("build")
    query = commands.add_parser("inspect")
    for command in (build, query):
        command.add_argument("--as-of", required=True)
    for name in ("national", "scenes", "binary", "out"):
        build.add_argument("--"+name, type=Path, required=True)
    build.add_argument("--national-pin", required=True)
    query.add_argument("--study", type=Path, required=True)
    query.add_argument("--pin", required=True)
    query.add_argument("--id", required=True)
    query.add_argument("--year", type=int, required=True)
    query.add_argument("--original-rows", action="store_true", help="include local EPA rows behind the filing")
    args = parser.parse_args()
    if args.command == "inspect":
        raw = payload.verified(args.study, args.pin, assets.LIMIT)
        data = src.debris.decode_json(raw, "methane")
        return dict(inspect(data, args.id, args.year, args.as_of, args.original_rows), pin=args.pin)
    inventory = assets.load(args.national, args.national_pin, args.as_of)
    data = study(inventory, args.national_pin, simulate(args.binary, args.scenes))
    raw = canonical(data)
    require(len(raw) <= assets.LIMIT, "oversized gas release")
    receipt = summary(data, digest(raw))
    private(args.out, raw)
    return receipt


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
