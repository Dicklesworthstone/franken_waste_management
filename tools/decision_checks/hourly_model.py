"""Compare recorded hourly precipitation and a uniform day under exactly the same service clock."""
from collections import Counter
from pathlib import Path

from dispatch import YEARS, canonical, payload, require, rt
import dispatch_book as book
import dispatch_fleet as fleet
from dispatch_years import litres
import hpd

MM = .254
DAYS = 4


def pin():
    files = ("hpd.py", "hourly.py", "hourly_model.py", "hourly_model.js", "dispatch_years.py", "dispatch_book.py")
    return rt.digest(canonical(dict(fleet=fleet.model_pin(),
                                    source={k: rt.digest(Path(__file__).with_name(k).read_bytes()) for k in files})))


def climate(info, year):
    hours = [0]*(24*len(hpd.DATES[year]))
    previous = -1
    require(info["status"] == "complete", "incomplete HPD forcing")
    for i, n in info["wet"]:
        require(type(i) is type(n) is int and previous < i < len(hours) and 0 < n < 9999, "bad hourly observation")
        previous, hours[i] = i, n
    daily = [sum(hours[i:i+24]) for i in range(0, len(hours), 24)]
    require(sum(daily) == info["total"], "changed HPD amount")
    return daily, [n*MM for n in hours]


def prepare(data, key, year, trucks, outage):
    if year not in YEARS or data["support"][year].get(key) != "complete":
        raise payload.Refusal(253, 5, "no complete hourly group on one standard clock",
                              "Inspect gauge exclusions and select a supported anchor and year.")
    require(type(trucks) is int and trucks in (1, 2) and outage in ("none", "outlet"), "invalid hourly controls")
    p = fleet.settings(dict(fleet=trucks, outage=outage, days=DAYS, thermal=False))
    group = data["groups"][key]
    sites, weather, hours = [], [], []
    group_depth = [0]*len(hpd.DATES[year])
    for k, radius in zip(group["members"], group["radial_m"], strict=True):
        name, distance = data["links"][k][year]["eligible"][0]
        station = data["catalog"][name]
        info = station["years"][year]
        daily, measured = climate(info, year)
        for i, n in enumerate(daily):
            group_depth[i] += n
        weather.append(([n*MM for n in daily], None))
        hours.append(measured)
        road, duration = fleet.drive(radius, p)
        sites.append(dict(id=k, station=name, gauge_m=distance, offset=station["offset"], cell=data["records"][k]["cell"],
                          radial_m=radius, road_m=road, drive_min=duration, hundredths=info["total"]))
    require(len(sites) == 3 and len({s["offset"] for s in sites}) == 1, "mixed hourly clock")
    wet = max(range(len(group_depth)-2), key=lambda i: sum(group_depth[i:i+3]))
    p["start"] = min(wet, len(group_depth)-DAYS)
    return sites, weather, hours, p, wet


def metrics(op):
    return dict(deficit_l=litres(op), feasible=op["deficit"] <= 1e-9, by_site_l=[litres(s) for s in op["sites"]],
                first=[s["first"] for s in op["sites"]], peak_sump=[s["peak_sump"] for s in op["sites"]],
                waiting=op["waiting"], deferred=sum(op["waiting"]),
                **{k: op[k] for k in ("deficit", "input", "input_kg", "hauled", "treated", "held", "trips",
                                       "queue_min", "duty_min", "conflicts", "uncontained_kg", "delayed")})


def compare(data, key, year, trucks, outage, *, trace=False):
    sites, weather, hours, p, wet = prepare(data, key, year, trucks, outage)
    pair = dict(anchor=key, year=year, inputs=sites, settings=p, wettest=wet)
    for label, hourly in (("uniform", None), ("measured", hours)):
        logs = [[] for _ in sites] if trace else None
        op = fleet.season(sites, weather, data["response"]["coefficients"], p,
                          trace=True, hourly=hourly, hour_logs=logs)
        witness = book.check(dict(settings=p, operation=op, inputs=sites))
        pair[label] = metrics(op)
        if trace:
            pair[label].update(operation=op, hours=logs, book=witness)
    a, b = pair["uniform"], pair["measured"]
    require(all(book.close(a[k], b[k]) for k in ("input", "input_kg")), "paired inputs changed")
    pair["change"] = {k: b[k]-a[k] for k in ("deficit_l", "trips", "deferred", "queue_min", "duty_min")}
    return pair


def population(data):
    rows, counts = [], {}
    for year in YEARS:
        for outage in ("none", "outlet"):
            for trucks in (1, 2):
                count = Counter()
                for key, status in sorted(data["support"][year].items()):
                    if status != "complete":
                        continue
                    row = compare(data, key, year, trucks, outage)
                    rows.append(row)
                    a, b, delta = row["uniform"], row["measured"], row["change"]
                    count["pairs"] += 1
                    count["higher_l"] += delta["deficit_l"] > 0
                    count["lower_l"] += delta["deficit_l"] < 0
                    count["same_l"] += delta["deficit_l"] == 0
                    count["trips_changed"] += delta["trips"] != 0
                    count["deferred_changed"] += delta["deferred"] != 0
                    count["uniform_only_feasible"] += a["feasible"] and not b["feasible"]
                    count["measured_only_feasible"] += b["feasible"] and not a["feasible"]
                require(count["pairs"] == data["summary"][year]["groups"], "missing hourly comparison")
                counts[f"{year}-{outage}-{trucks}"] = dict(count)
    return rows, counts
