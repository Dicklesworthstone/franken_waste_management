"""Reconstruct municipal disposal vintages and test illustrative volume scenarios offline."""
import argparse
from collections import Counter, defaultdict
from datetime import datetime
from decimal import Decimal, localcontext
import hashlib
from hmac import compare_digest
import math
from pathlib import Path
from statistics import median
import subprocess
import sys

sys.path.insert(0, str(Path(__file__).resolve().parent))
import landfill
import methane
import us_assets as assets
from landfill import canonical, digest, payload, private, require, src

FORMAT = "fwaste-hh-airspace-v1"
INFO, COVER = "hh_landfill_info", "hh_cover_type_details"
HIST, ANNUAL = "hh_hist_yr_waste_qty", "hh_ann_waste_disposal_qty"
TAUS = (2, 8, 30)
HORIZON = 150
CLAIMS = dict(calibrated=False, physical_capacity_claim=False, complete_census=False,
              export_authorized=False, decision_grade=False)


def number(raw):
    return Decimal(src.ghgrp.decimal(raw)) if raw is not None else None


def fixed(value):
    return None if value is None else format(value, "f")


def citation(index):
    """Signed one-based table offset. Negative selects historical, positive selects annual."""
    require(type(index) is int and 0 < abs(index) <= methane.TABLES[HIST if index < 0 else ANNUAL],
            "invalid disposal citation")
    start, n = divmod(abs(index)-1, 10000)
    return [f"{HIST if index < 0 else ANNUAL}-{start*10000}:{start*10000+9999}", n+1]


def ledger(year, capacity, opened, rows):
    """Consolidate repeated total columns, quarantining missing, contradictory or future years."""
    totals = defaultdict(list)
    blank = []
    for placed, raw, index in rows:
        if placed is None:
            require(raw is None, "disposal mass without a placement year")
            blank.append(index)
        else:
            totals[int(placed)].append((number(raw), index))
    start = min(totals, default=year)
    require(1800 <= start <= 2200 and 2010 <= year <= 2023, "unexpected HH year")
    flags = defaultdict(list)
    cohorts = []
    used = Decimal(0)
    for y in sorted(totals.keys() | set(range(start, year+1)) | {year}):
        entries = totals[y]
        values = {mass for mass, _ in entries}
        amount = next(iter(values)) if len(values) == 1 else None
        if not entries:
            flags["gap"].append(y)
        elif len(values) > 1:
            flags["conflict"].append(y)
        elif amount is None:
            flags["blank"].append(y)
        if y > year:
            flags["future"].append(y)
        if y == year and not any(n > 0 for _, n in entries):
            flags["no_annual"].append(y)
        if amount is not None:
            used += amount
        cohorts.append([y, fixed(amount), [n for _, n in entries]])
    design = number(capacity)
    supported = not flags
    return dict(year=year, start=start, first_accepted=opened, design=fixed(design),
                cohorts=cohorts, undated=blank, issues=dict(flags),
                submitted_t=fixed(used) if supported else None,
                balance_t=fixed(design-used) if supported and design is not None else None)


def compare(previous, now):
    """Exact same-span bridge from the last signed balance to this one."""
    if previous is None or previous["year"]+1 != now["year"]:
        return dict(status="no adjacent filing")
    if any(item["balance_t"] is None for item in (previous, now)):
        return dict(status="incomplete inputs")
    if previous["start"] != now["start"]:
        return dict(status="different first year")
    before = {y: Decimal(t) for y, t, _ in previous["cohorts"]}
    after = {y: Decimal(t) for y, t, _ in now["cohorts"]}
    new = after.pop(now["year"])
    require(before.keys() == after.keys(), "placement years changed")
    changes = {y: after[y]-v for y, v in before.items() if v != after[y]}
    revised = sum(changes.values(), Decimal(0))
    design = Decimal(now["design"])-Decimal(previous["design"])
    old = Decimal(previous["balance_t"])
    result = Decimal(now["balance_t"])
    require(old+design-new-revised == result, "disposal bridge does not close")
    return dict(status="comparable", prior_t=fixed(old), design_delta_t=fixed(design),
                placed_t=fixed(new), revision_t=fixed(revised), revised_years=len(changes),
                change_t=fixed(result-old), crossed_zero=(old < 0) != (result < 0),
                carry_t=fixed(old-before[previous["year"]]), error_t=fixed(old-before[previous["year"]]-result))


def compare_listing(listing, reports):
    """Compare the two dated LMOP quantities at their own years, without resolving identity."""
    details = listing["details"]
    match = dict(id=listing["id"], name=listing["name"], state=listing["state"], row=listing["row"],
                 depth_ft=details.get("Reported depth (ft)"), area_ac=details.get("Current area (acres)"))
    for field, amount, period in (("stock", "Waste in place (LMOP tons)", "Waste in place year"),
                                  ("intake", "Acceptance (LMOP tons/yr)", "Acceptance year")):
        year, raw = details.get(period), details.get(amount)
        filing = next((f for f in reports if str(f["year"]) == year), None)
        quantity = None
        if filing:
            if field == "stock":
                quantity = filing["submitted_t"]
            else:
                quantity = filing["annual_t"]
        mass = number(raw)*Decimal(".90718474") if raw is not None else None
        diff = mass-number(quantity) if mass is not None and quantity is not None else None
        # Post-hoc diagnostic on this release only. Never use the observed multiplier as a unit.
        pattern = (abs(number(raw)-number(quantity)*Decimal("1.1025")) <= Decimal(".5")
                   if diff is not None and number(quantity) > 0 else None)
        match[field] = dict(year=year, short_tons=raw, metric_t=fixed(mass), hh_t=quantity, rounded_pattern=pattern,
                            gap_t=fixed(diff), first=filing["start"] if filing and field == "stock" else None)
    return match


def records(inventory, docs):
    require(inventory["scope"] == "rcra" and inventory["isolated"] is False, "expected national inventory")
    info, covers, quantities = {}, defaultdict(list), defaultdict(list)
    for table, item, ref in methane.rows(docs, (INFO, COVER, HIST, ANNUAL)):
        key = "hh:"+item["facility_id"], int(item["reporting_year"])
        if table == INFO:
            require(key not in info, "duplicate HH filing")
            info[key] = (item, ref)
        elif table == COVER:
            covers[key].append([item["cover_type_name"], item["surface_area"], ref])
        else:
            historic = table == HIST
            y = item["hist_waste_disposal_year" if historic else "waste_disp_reporting_year"]
            t = item["histyr_ann_wste_disposal_qty" if historic else "total_waste_disposal_qty_ry"]
            index = int(ref[0].split("-")[1].split(":")[0])+ref[1]
            quantities[key].append((y, t, -index if historic else index))
    listings = defaultdict(list)
    docs["lmop"] = inventory["sources"]["lmop"]
    require(compare_digest(docs["lmop"]["sha256"], src.lmop.XLSX) and docs["lmop"]["sheet"] == 2, "wrong LMOP workbook")
    for r in inventory["records"]:
        if r["source"] == "lmop" and r["reporter"]:
            listings["hh:"+r["reporter"]].append(r)
    result = {}
    for r in inventory["records"]:
        if r["source"] != "hh" or r["state"] not in src.STATES:
            continue
        site = r["id"]
        reports = []
        for e in r["history"]:
            year = e["year"]
            key = site, year
            item, ref = info.pop(key)
            require(ref == [INFO+e["doc"][2:], e["row"]] and docs[ref[0]] == inventory["sources"][e["doc"]]
                    and item["landfill_capacity"] == e["design"] and item["is_landfill_open"] == e["open"]
                    and (not reports or reports[-1]["year"] < year), "wrong HH filing in national inventory")
            first = item["first_yr_lndfil_accepted_waste"]
            rows = quantities.pop(key, [])
            annual = [(None, i, t) for y, t, i in rows if i > 0 and y == str(year)]
            require(src.same_year(annual) == (e["annual_t"], e["annual_status"]), "different annual HH source")
            f = ledger(year, e["design"], int(first) if first else None, rows)
            f.update(ref=ref, annual_t=e["annual_t"], covers=covers.pop(key, []),
                     area=fixed(number(item["lndfil_surface_containing_wste"])),
                     open=e["open"], scales=item["scales_present"], gas=e["gas"],
                     recirculation=item["leachate_recirculation_used"], name=item["facility_name"],
                     state=e["state"], closure_estimate=item["estimated_yr_of_lndfil_closure"])
            if f["submitted_t"] is not None:
                require(number(f["cohorts"][-1][1]) == number(e["annual_t"]), "changed same-year disposal")
                if year == 2023:
                    require(number(f["submitted_t"]) == number(r["details"].get("Cumulative through 2023 (t)")),
                            "different 2023 submitted mass")
            f["bridge"] = compare(reports[-1] if reports else None, f)
            reports.append(f)
        require(site not in result and reports, "duplicate or empty HH program record")
        candidates = [compare_listing(x, reports) for x in listings[site]]
        require({x["id"] for x in candidates} ==
                {l["to"] for l in r["links"] if l["to"].startswith("lmop:") and "ghgrp" in l["via"]},
                "inconsistent LMOP program links")
        result[site] = dict(name=r["name"], state=r["state"], reports=reports, listings=candidates)
    require(not (info or covers or quantities) and result, "omitted HH rows")
    return result


def scene(tau):
    """Normalized overdamped relaxation. One simulation second stands for one scenario year."""
    return dict(schema="frankensim.system.v1", duration=f"{HORIZON} s", step="0.02 s", sample_every="0.5 s",
                elements=[dict(id="piston", kind="mass", mass=f"{tau*tau/25:g} kg"),
                          dict(id="spring", kind="spring", stiffness="1 N/m", extension="1 m"),
                          dict(id="damper", kind="damper", damping=f"{tau} N*s/m")],
                connections=[dict(join=["piston.p", "spring.a", "damper.a"]),
                             dict(prescribe="spring.b", velocity="0 m/s"),
                             dict(prescribe="damper.b", velocity="0 m/s"),
                             dict(prescribe="damper.heat", temperature="293 K")])


def response(tau, t):
    slow, fast = [(1+s*math.sqrt(.84))/(.08*tau) for s in (-1, 1)]
    return 1-(fast*math.exp(-slow*t)-slow*math.exp(-fast*t))/(fast-slow)


def verify_trace(tau, result):
    require(result["schema"] == "frankensim.system.result.v1" and result["scene_schema"] == scene(tau)["schema"]
            and result["steps"] == result["ledger_steps"] == 50*HORIZON and result["time_s"] == HORIZON
            and result["element_ids"] == ["piston", "spring", "damper"] and len(result["samples"]) == 2*HORIZON+1,
            "wrong relaxation run")
    position, errors = [], []
    for i, sample in enumerate(result["samples"]):
        x = sample["values"]["piston.position_m"]
        extension = sample["values"]["spring.extension_m"]
        require(type(x) in (int, float) and abs(sample["time_s"]-i/2) < 1e-8
                and 0 <= x <= 1+1e-12 and (not position or x >= position[-1]-1e-12)
                and abs(x+extension-1) < 1e-10, "invalid relaxation sample")
        position.append(min(x, 1.))
        errors.append(abs(x-response(tau, i/2)))
    energy = result["totals"]
    residual = energy["energy_residual_j"]
    last = result["samples"][-1]["values"]
    change = .5*(last["spring.extension_m"]**2+(tau/5*last["piston.velocity_m_s"])**2-1)
    require(abs(residual) < 1e-10 and abs(energy["stored_change_j"]-change) < 1e-10
            and abs(energy["boundary_energy_in_j"]-change) < 1e-10 and max(errors) < 5e-6,
            "relaxation energy or analytical check failed")
    return dict(tau=tau, response=position, max_error=max(errors), energy_residual_j=residual,
                scene_sha256=digest(canonical(scene(tau))), result=result)


def simulate(binary, folder):
    binary = binary.resolve()
    with binary.open("rb") as stream:
        require(compare_digest(hashlib.file_digest(stream, "sha256").hexdigest(), landfill.SIM),
                "unexpected FrankenSim build")
    folder.mkdir(mode=0o700)
    traces = []
    for tau in TAUS:
        path = folder / f"relax-{tau}.json"
        private(path, canonical(scene(tau)))

        def run(*args):
            try:
                proc = subprocess.run([str(binary), "--json", "system", path.name, *args], cwd=folder,
                                      capture_output=True, timeout=35, check=False)
            except subprocess.TimeoutExpired as exc:
                raise payload.Refusal(253, 5, "solver timeout", "Retry the pinned solver.") from exc
            require(proc.returncode == 0 and not proc.stderr, "FrankenSim failed on "+path.name)
            return proc.stdout

        valid = src.debris.decode_json(run("--validate"), "validation")
        raw = run()
        require(raw == run(), "non-repeatable relaxation")
        result = src.debris.decode_json(raw, "relaxation")
        require(valid["valid"] is True and valid["deprecated"] is False
                and compare_digest(valid["scene_digest"], result["scene_digest"]), "different admitted scene")
        traces.append(verify_trace(tau, result))
        private(folder / f"trace-{tau}.json", raw)
    return traces


def volume(filing, trace, density, cover, strain):
    """Illustrative m³. Retained cover is independent of the age response of the waste."""
    require(.3 <= density <= 1.5 and 0 <= cover <= .5 and 0 <= strain <= .5, "outside scenario controls")
    if filing["submitted_t"] is None:
        return None
    loose = float(filing["submitted_t"])/density
    loss = math.fsum(float(mass)/density*strain*trace["response"][2*(filing["year"]-year)+1]
                     for year, mass, _ in filing["cohorts"])
    occupied = loose*(1+cover)-loss
    area = float(filing["area"] or 0)
    return dict(waste_m3=loose, cover_m3=loose*cover, settlement_m3=loss, occupied_m3=occupied,
                equivalent_depth_m=occupied/area if area else None, recoverable_m3=None)


def volume_change(prior, current, trace, density, cover, strain):
    """Age the old cohorts first. Value revisions at the new age so the interaction enters only once."""
    if current["bridge"]["status"] != "comparable":
        return None
    old = volume(prior, trace, density, cover, strain)["occupied_m3"]
    new = volume(current, trace, density, cover, strain)["occupied_m3"]
    response_values = trace["response"]
    changes, losses = [], []
    for (y, before, _), (year, after, _) in zip(prior["cohorts"], current["cohorts"][:-1], strict=True):
        require(y == year, "mismatched volume cohorts")
        age = 2*(current["year"]-year)+1
        changes.append(float(Decimal(after)-Decimal(before))/density*(1+cover-strain*response_values[age]))
        losses.append(float(before)/density*strain*(response_values[age]-response_values[age-2]))
    placement = float(current["annual_t"])/density*(1+cover-strain*response_values[1])
    loss, revision = math.fsum(losses), math.fsum(changes)
    require(math.isclose(old+placement+revision-loss, new, rel_tol=1e-10, abs_tol=1e-6),
            "volume change does not close")
    return dict(previous_year=prior["year"], prior_m3=old, new_cohort_m3=placement, revised_m3=revision,
                older_settlement_m3=loss, net_change_m3=new-old)


def evaluate(filings):
    pairs = [f["bridge"] for f in filings if f["bridge"]["status"] == "comparable"]
    scores = {}
    for year in range(2011, 2024):
        group = [f["bridge"] for f in filings if f["year"] == year and f["bridge"]["status"] == "comparable"]
        if not group:
            continue
        errors = [abs(Decimal(b["error_t"])) for b in group]
        static = [abs(Decimal(b["change_t"])) for b in group]
        scores[str(year)] = dict(pairs=len(group), carry_mae_t=fixed(round(sum(errors)/len(group), 3)),
                                 unchanged_mae_t=fixed(round(sum(static)/len(group), 3)),
                                 carry_median_t=fixed(median(errors)), unchanged_median_t=fixed(median(static)),
                                 carry_wins=sum(a < b for a, b in zip(errors, static)))
    return dict(filings=len(filings), supported=sum(f["submitted_t"] is not None for f in filings),
                surfaces=sum(float(f["area"] or 0) > 0 for f in filings),
                covers=sum(len(f["covers"]) for f in filings), issues=Counter(k for f in filings for k in f["issues"]),
                mass_rows=sum(len(f["undated"])+sum(len(c[2]) for c in f["cohorts"]) for f in filings),
                negative=sum(Decimal(f["balance_t"] or "0") < 0 for f in filings), pairs=len(pairs),
                revised=sum(b["revised_years"] > 0 for b in pairs), crossed=sum(b["crossed_zero"] for b in pairs),
                by_year=scores)


def listing_stats(sites):
    unique = [r["listings"][0] for r in sites.values() if len(r["listings"]) == 1]
    stats = dict(unique=len(unique), ambiguous=sum(len(r["listings"]) > 1 for r in sites.values()),
                 missing=sum(not r["listings"] for r in sites.values()))
    for field in ("stock", "intake"):
        gaps = [Decimal(r[field]["gap_t"]) for r in unique if r[field]["gap_t"] is not None]
        patterns = [r[field]["rounded_pattern"] for r in unique if r[field]["rounded_pattern"] is not None]
        stats[field] = dict(pairs=len(gaps), above=sum(g > 0 for g in gaps), below=sum(g < 0 for g in gaps),
                            tested=len(patterns), rounded=sum(patterns),
                            equal=gaps.count(0), median_abs_t=fixed(median(map(abs, gaps))) if gaps else None)
    return stats


def study(inventory, national_pin, results):
    docs = {}
    require(len(results) == len(TAUS), "incomplete relaxation series")
    traces = [verify_trace(t, r) for t, r in zip(TAUS, results)]
    with localcontext() as ctx:
        ctx.prec = 64
        sites = records(inventory, docs)
        filings = [f for r in sites.values() for f in r["reports"]]
        require(all(f["year"]-f["start"] < HORIZON for f in filings)
                and all(d["captured_at"] <= inventory["known_from"] for d in docs.values()),
                "HH input outside study window")
        stats = evaluate(filings)
        stats["listings"] = listing_stats(sites)
    return dict(format=FORMAT, records=sites, sources=docs, stats=stats, national_pin=national_pin,
                ghgrp_warc_sha256=src.ghgrp.DIGEST, known_from=inventory["known_from"],
                solver=landfill.SIM, traces=traces, **CLAIMS)


def summary(data, pin):
    return dict(pin=pin, national_pin=data["national_pin"], known_from=data["known_from"],
                records=len(data["records"]), solver=landfill.SIM, runtime=landfill.RUNTIME,
                template=digest(Path(__file__).with_name("airspace.html").read_bytes()),
                **{k: v for k, v in data["stats"].items() if k != "by_year"}, **CLAIMS)


def available(data, cut):
    for date in (data["known_from"], cut):
        require(datetime.strptime(date, "%Y-%m-%dT%H:%M:%SZ").isoformat()+"Z" == date, "invalid UTC date")
    if cut < data["known_from"]:
        raise payload.Refusal(253, 5, "airspace release unavailable", "Retry at "+data["known_from"]+" or later.")
    require(data["format"] == FORMAT and compare_digest(data["ghgrp_warc_sha256"], src.ghgrp.DIGEST)
            and compare_digest(data["solver"], landfill.SIM) and all(data[k] is False for k in CLAIMS),
            "wrong airspace format, source or claim")


def metadata(data, inventory, national_pin, pin, cut):
    available(data, cut)
    require(compare_digest(data["national_pin"], national_pin), "different national inventory")
    rebuilt = study(inventory, national_pin, [t["result"] for t in data["traces"]])
    require(canonical(rebuilt) == canonical(data), "airspace differs from the EPA and solver replay")
    return summary(data, pin)


def render(data, pin, renderer, views):
    template = Path(__file__).with_name("airspace.html").read_bytes()
    require(template.count(b"__AIRSPACE__") == 1, "invalid airspace template")
    view = dict(data, pin=pin, runtime=landfill.runtime_bytes(renderer), views=sorted(views))
    return template.replace(b"__AIRSPACE__", canonical(view).replace(b"<", b"\\u003c"))


def inspect(data, key, year, cut, original=False, tau=8, density=.8, cover=.12, strain=.15):
    available(data, cut)
    reports = data["records"].get(key, {}).get("reports", [])
    f = next((f for f in reports if f["year"] == year), None)
    if f is None:
        raise payload.Refusal(253, 5, "no such filing", "Select an HH program ID and a reported year.")
    refs = [f["ref"]]+[c[2] for c in f["covers"]]
    refs.extend(citation(i) for i in f["undated"])
    refs.extend(citation(i) for _, _, ids in f["cohorts"] for i in ids)
    trace = verify_trace(tau, data["traces"][TAUS.index(tau)]["result"])
    prior = next((p for p in reports if p["year"] == year-1), None)
    answer = dict(id=key, filing=f, known_from=data["known_from"], sources={p: data["sources"][p] for p, _ in refs},
                  listing_candidates=data["records"][key]["listings"], workbook=data["sources"]["lmop"],
                  assumptions=dict(tau_years=tau, density_t_m3=density, cover_ratio=cover, final_strain=strain),
                  scenario=volume(f, trace, density, cover, strain),
                  volume_change=volume_change(prior, f, trace, density, cover, strain), **CLAIMS)
    if original:
        answer["original_rows"] = methane.originals(key, year, refs, data["sources"])
    return answer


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
    query.add_argument("--tau", type=int, choices=TAUS, default=8)
    query.add_argument("--density", type=float, default=.8)
    query.add_argument("--cover", type=float, default=.12)
    query.add_argument("--strain", type=float, default=.15)
    query.add_argument("--original-rows", action="store_true")
    args = parser.parse_args()
    if args.command == "inspect":
        raw = payload.verified(args.study, args.pin, assets.LIMIT)
        data = src.debris.decode_json(raw, "airspace")
        return dict(inspect(data, args.id, args.year, args.as_of, args.original_rows, args.tau,
                            args.density, args.cover, args.strain), pin=args.pin)
    inv = assets.load(args.national, args.national_pin, args.as_of)
    traces = simulate(args.binary, args.scenes)
    data = study(inv, args.national_pin, [t["result"] for t in traces])
    raw = canonical(data)
    require(len(raw) <= assets.LIMIT, "oversized airspace study")
    receipt = summary(data, digest(raw))
    private(args.out, raw)
    return receipt


if __name__ == "__main__":
    sys.exit(payload.run(lambda: src.debris.checked(main)))
