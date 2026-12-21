"""Retrospective tests of EPD report stability, without transferring a quantity or classifying a closure."""
from collections import Counter, defaultdict
from decimal import Decimal, ROUND_HALF_EVEN, localcontext
from statistics import median

import georgia_tables as tables
from us_assets import payload, require

D = Decimal
text = tables.decimal
COHORTS = ("all", "near", "bounded", "labels", "continuous")


def value(row, field):
    raw = row["values"][field]
    return D(raw) if raw is not None else None


def middle(values):
    return text(median(values)) if values else None


def schedule(row, loads, conflict):
    """Compare average daily tons times operating days with reconciled annual tons."""
    result = dict(tons=loads, check="capacity conflict" if conflict else "missing schedule")
    if conflict:
        return result
    daily, days = value(row, "daily"), value(row, "days")
    if daily is None or days is None:
        return result
    product = daily*days
    result["product"] = text(product)
    if len(loads) != 1:
        result["check"] = "missing report" if not loads else "several reports"
        return result
    other, = loads.values()
    if other is None:
        result["check"] = "unreconciled"
        return result
    delta = product-D(other)
    return dict(result, check="compared", delta=text(delta),
                within_one_percent=abs(delta)*100 <= D(other) if D(other) else None)


def observations(records, books):
    """One observation per keyed capacity file-year, preserving the complete row sets."""
    caps, loads, omitted = defaultdict(list), defaultdict(dict), Counter()
    years = sorted({r["year"] for r in records.values() if r["kind"] == "capacity"})
    require(years and years == list(range(years[0], years[-1]+1)), "nonconsecutive Georgia capacity files")
    series = {str(y): {} for y in years}
    for code, r in records.items():
        if r["kind"] == "register" or r["year"] not in years:
            continue
        idx = r["year"], r["key"]
        if r["kind"] == "tonnage":
            loads[idx][code] = r["reconciled"]
        elif r["check"] in ("wrong year", "no permit"):
            omitted[r["check"]] += 1
        else:
            caps[idx].append(code)
    for (year, key), ids in sorted(caps.items()):
        ids.sort(key=lambda k: records[k]["row"])
        a = records[ids[0]]
        require(key and all(records[k]["group"] == ids and records[k]["check"] == a["check"] for k in ids),
                "inconsistent Georgia capacity group")
        conflict = a["check"] == "conflict"
        quantities = {tuple(records[k]["values"][field] for field in tables.CAP[5:]) for k in ids}
        require(a["check"] == ("single" if len(ids) == 1 else "repeated" if len(quantities) == 1 else "conflict"),
                "Georgia capacity conflict misclassified")
        amounts = [value(records[k], "years") for k in ids]
        labels = books["ga-cap-"+str(year)]["labels"]
        # The gross volume heading or a per-day rate alone never supplies either net unit.
        units = (labels.get("net") == "Net Remaining (yd3)" and
                 labels.get("annual") == "Net Volume Per Year (yd3)")
        point = dict(rows=ids, check=a["check"], yd3=units, schedule=schedule(a, loads[year, key], conflict))
        if None not in amounts:
            point["range"] = [text(min(amounts)), text(max(amounts))]
            if not conflict:
                point["years"] = text(amounts[0])
        series[str(year)][key] = point
    return series, dict(omitted)


def decomposition(before, after, annual, later_rate, reported_change):
    """Split the change in net stock / annual net volume. Average both substitution orders."""
    if not annual or not later_rate:
        return None
    earlier, later = before/annual, after/later_rate
    held_rate, held_stock = after/annual, before/later_rate
    stock = ((held_rate-earlier)+(later-held_stock))/2
    rate = ((held_stock-earlier)+(later-held_rate))/2
    # Only nonterminating ratios need a display precision. Scores use the original decimal estimates.
    def rounded(v):
        q = v.quantize(D("0.000000000001"), rounding=ROUND_HALF_EVEN)
        return text(q) if q else "0"
    return dict(earlier=rounded(earlier), later=rounded(later), held_rate=rounded(held_rate),
                held_stock=rounded(held_stock), stock=rounded(stock), rate=rounded(rate),
                remainder=rounded(reported_change-(later-earlier)))


def net(first, last, years, records):
    """A fixed earlier annual net volume versus the later printed net stock. No tons conversion."""
    if not (first["yd3"] and last["yd3"]):
        return None
    a, b = (records[entry["rows"][0]] for entry in (first, last))
    before, after, annual = value(a, "net"), value(b, "net"), value(a, "annual")
    if None in (before, after, annual):
        return None
    expected = max(D(0), before-years*annual)
    later_rate = value(b, "annual")
    split = decomposition(before, after, annual, later_rate, D(last["years"])-D(first["years"]))
    return dict(earlier=text(before), annual=text(annual), expected=text(expected), later=text(after),
                delta=text(after-expected), change=text(after-before), later_annual=text(later_rate), split=split)


def interval(key, start, end, series, records):
    a = series[str(start)][key]
    b = series[str(end)].get(key)
    result = dict(check="absent", near="years" in a and D(a["years"]) <= 5)
    if not b:
        return result
    span = D(end-start)
    rows = [records[k] for k in a["rows"]+b["rows"]]
    result["labels"] = all(len({r[f] for r in rows}) == 1 and bool(rows[0][f]) for f in ("name", "type"))
    if "range" in a and "range" in b:
        result["shift_range"] = [text(span+D(b["range"][0])-D(a["range"][1])),
                                 text(span+D(b["range"][1])-D(a["range"][0]))]
    if "conflict" in (a["check"], b["check"]):
        return dict(result, check="conflict")
    if "years" not in a or "years" not in b:
        return dict(result, check="no years")
    old, new = D(a["years"]), D(b["years"])
    expected = max(D(0), old-span)
    change = new-old
    miss = new-expected
    winner = "countdown" if abs(miss) < abs(change) else "unchanged" if abs(miss) > abs(change) else "tie"
    continuous = all("years" in series[str(y)].get(key, {}) for y in range(start+1, end))
    return dict(result, check="compared", earlier=text(old), later=text(new), expected=text(expected),
                error=text(miss), change=text(change), shift=text(span+change), winner=winner,
                bounded=old+start <= 2200 and new+end <= 2200, continuous=continuous,
                volume=net(a, b, span, records))


def score(cases):
    """Use a matched denominator for both baselines. Do not hide the excluded start keys."""
    counts = Counter(r["check"] for r in cases)
    eligible = [r for r in cases if r["check"] == "compared"]
    misses = [abs(D(r["error"])) for r in eligible]
    deltas = [abs(D(r["change"])) for r in eligible]
    shifts = [D(r["shift"]) for r in eligible]
    stock = [r["volume"] for r in eligible if r["volume"]]
    return dict(total=len(cases), checks=dict(counts), n=len(eligible),
                median_error=middle(misses), median_unchanged_error=middle(deltas),
                median_shift=middle(shifts), moved_over_year=sum(abs(x) > 1 for x in shifts),
                wins=dict(Counter(r["winner"] for r in eligible)),
                at_most_five=sum(D(r["later"]) <= 5 for r in eligible),
                later_than_five=sum(D(r["later"]) > 5 for r in eligible if r["near"]),
                elapsed=sum(D(r["expected"]) == 0 for r in eligible),
                positive_after_elapsed=sum(D(r["later"]) > 0 and D(r["expected"]) == 0 for r in eligible),
                volume=dict(n=len(stock), split=sum(bool(r["split"]) for r in stock),
                            increases=sum(D(r["change"]) > 0 for r in stock),
                            median_error=middle([abs(D(r["delta"])) for r in stock]),
                            median_unchanged_error=middle([abs(D(r["change"])) for r in stock])))


def scores(cases):
    return {f: score([c for c in cases if f == "all" or c.get(f)]) for f in COHORTS}


def history(records, books):
    with localcontext() as ctx:
        ctx.prec = 96
        series, omitted = observations(records, books)
        years = list(map(int, series))
        spans, pooled = {}, defaultdict(list)
        for start in years:
            for end in years:
                if end <= start:
                    continue
                before, after = series[str(start)], series[str(end)]
                cases = {key: interval(key, start, end, series, records) for key in before}
                spans[f"{start}-{end}"] = dict(start=start, end=end, cases=cases,
                                                added=sorted(set(after)-set(before)), scores=scores(cases.values()))
                pooled[str(end-start)].extend(cases.values())
        checks = [v["schedule"] for s in series.values() for v in s.values()]
        mass = dict(counts=dict(Counter(r["check"] for r in checks)), n=len(checks),
                    tested=sum(r.get("within_one_percent") is not None for r in checks),
                    within_one_percent=sum(r.get("within_one_percent") is True for r in checks),
                    median_gap=middle([abs(D(r["delta"])) for r in checks if "delta" in r]))
        return dict(series=series, omitted=omitted, spans=spans, horizons={k: scores(v) for k, v in pooled.items()},
                    mass=mass)


def compare(data, start, end, permit=None, cohort="all", limit=12):
    history = data["comparisons"]
    window = history["spans"].get(f"{start}-{end}")
    if not window:
        raise payload.Refusal(253, 5, "unknown Georgia interval",
                              "Use two increasing capacity file years between 2013 and 2025.")
    key = tables.key(permit) if permit is not None else None
    if permit is not None and key not in window["cases"]:
        raise payload.Refusal(253, 5, "no starting observation for this key",
                              "Choose a permit with a valid capacity row in the earlier file.")
    items = []
    for name, pair in window["cases"].items():
        if (key is not None and key != name) or (cohort != "all" and not pair.get(cohort)):
            continue
        series = history["series"]
        items.append(dict(permit_key=name, comparison=pair, start=series[str(start)][name],
                          end=series[str(end)].get(name)))
    return dict(start_year=start, end_year=end, cohort=cohort, cohort_score=window["scores"][cohort],
                all_starts=len(window["cases"]), additions=len(window["added"]), total=len(items),
                items=items[:limit], basis="retrospective report comparison by permit text only")
