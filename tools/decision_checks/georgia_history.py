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


def report_state(obs):
    if not obs:
        return "absent"
    if obs["check"] == "conflict":
        return "conflict"
    if "years" not in obs:
        return "missing"
    return "short" if D(obs["years"]) <= 5 else "long"


REVIEW_GROUPS = ("listed", "countdown", "one_gap", "older", "above", "older_above", "unusable", "unseen")


def review_group(last, start, end):
    """Select leads using only the last occurrence through the starting file, including conflicts."""
    seen, observation = last
    if "years" not in observation:
        return "unusable"
    estimate = D(observation["years"])
    if seen == start and estimate <= 5:
        return "listed"
    if estimate > 5 + (end-seen):
        return "above" if seen == start else "older_above"
    if seen == start:
        return "countdown"
    return "one_gap" if seen == start-1 else "older"


def review_counts(cases):
    groups = {name: dict(total=0, short=0, long=0, absent=0, conflict=0, missing=0) for name in REVIEW_GROUPS}
    for case in cases:
        count = groups[case["group"]]
        count["total"] += 1
        count[case["outcome"]] += 1
    return groups


def workload(review, result):
    """Measure the extra review effort of widening the five-year screen. Never fill a gap."""
    years = result["years"]
    series = {int(y): observations for y, observations in review["series"].items()}
    history, windows, cases = {}, {}, []
    for start in sorted(series):
        end = start+years
        if end not in series:
            break
        history.update((k, (start, row)) for k, row in series[start].items())
        # Freeze the review list before inspecting any later file, even an intermediate one.
        groups = {k: review_group(v, start, end) for k, v in history.items()}
        later = series[end]
        batch = []
        for key in sorted(history.keys() | later.keys()):
            seen, source = history.get(key, (None, {}))
            target = later.get(key, {})
            batch.append(dict(start=start, end=end, key=key, group=groups.get(key, "unseen"),
                              seen=seen, source=source.get("rows", []), estimate=source.get("years"),
                              outcome=report_state(target), target=target.get("rows", [])))
        windows[str(start)] = review_counts(batch)
        cases.extend(batch)
    totals = review_counts(cases)
    require(totals["listed"]["total"] == result["starts"]
            and all(totals["listed"][k] == n for k, n in result["at_end"].items())
            and sum(group["short"] for group in totals.values()) == result["ends"],
            "review workload disagrees with Georgia watchlist")
    return dict(groups=totals, windows=windows, cases=cases,
                basis="One review per permit key and file pair. Earlier reports are leads only.")


def median_bounds(errors, unknown):
    """Marginal best and worst median absolute error. A missing upper bound is unbounded."""
    ordered = sorted(v.copy_abs() for v in errors)
    n = len(errors)+unknown
    if not n:
        return None
    with localcontext() as ctx:
        ctx.prec = 96
        lower = middle([D(0)]*unknown + ordered)
        upper = None
        if n//2 < len(ordered):
            upper = text((ordered[(n-1)//2]+ordered[n//2])/2)
        return [lower, upper]


def followup(review, years):
    """Check short estimates in both directions, keeping the original scoring population fixed."""
    if str(years) not in review["horizons"]:
        raise payload.Refusal(253, 5, "unknown Georgia follow-up interval",
                              "Use a positive number of years covered by the capacity files.")
    series = {int(y): observations for y, observations in review["series"].items()}
    earlier, later, gaps = Counter(), Counter(), Counter()
    items, countdown, unchanged = [], [], []
    fixed_ties = 0
    start_keys, end_keys = set(), set()
    for start in sorted(series):
        end = start+years
        if end not in series:
            continue
        first, last = series[start], series[end]
        window = review["spans"][f"{start}-{end}"]
        for key in sorted(first.keys() | last.keys()):
            a, b = report_state(first.get(key)), report_state(last.get(key))
            if "short" not in (a, b):
                continue
            item = dict(start=start, end=end, key=key, before=a, after=b)
            items.append(item)
            if b == "short":
                later[a] += 1
                end_keys.add(key)
            if a != "short":
                continue
            earlier[b] += 1
            start_keys.add(key)
            pair = window["cases"][key]
            if b in ("short", "long"):
                countdown.append(D(pair["error"]))
                unchanged.append(D(pair["change"]))
                continue
            # Unknown end reports never acquire a value from a later recovery.
            # Compare only gaps with two more files, even if the first one already has a report.
            if D(first[key]["years"]) == 0:
                fixed_ties += 1
            if end+2 not in series:
                item["gap"] = "censored"
            else:
                found = next((y for y in (end+1, end+2) if "years" in series[y].get(key, {})), None)
                item["gap"] = "returned" if found else "unresolved"
                if found:
                    item["return_year"] = found
            gaps[item["gap"]] += 1
    score = review["horizons"][str(years)]["near"]
    starts, ends, unknown = sum(earlier.values()), sum(later.values()), sum(gaps.values())
    shared = earlier["short"]
    require((starts, len(countdown), shared) == (score["total"], score["n"], score["at_most_five"])
            and shared == later["short"] and unknown+len(countdown) == starts
            and len(items) == starts+ends-shared, "inconsistent Georgia follow-up counts")
    wins = score["wins"]
    margin = wins.get("countdown", 0)-wins.get("unchanged", 0)
    swing = unknown-fixed_ties
    return dict(years=years, starts=starts, ends=ends, start_keys=len(start_keys), end_keys=len(end_keys),
                at_end=dict(earlier), at_start=dict(later), unknown=unknown, gaps=dict(gaps),
                repeated_bounds=[shared, shared+unknown], fixed_ties=fixed_ties, margin=margin,
                margin_bounds=[margin-swing, margin+swing], countdown_bounds=median_bounds(countdown, unknown),
                unchanged_bounds=median_bounds(unchanged, unknown), items=items)
