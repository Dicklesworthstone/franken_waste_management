"""Recount the retrospective endpoints from source-checked records using rational arithmetic."""
from collections import Counter, defaultdict
from fractions import Fraction as F
from itertools import combinations, product


def check(ok, message):
    if not ok:
        raise ValueError("Georgia comparison mismatch in "+message)


def mid(items):
    if not items:
        return None
    values = sorted(items)
    return (values[len(values)//2]+values[(len(values)-1)//2])/2


def number(raw):
    return F(raw) if raw is not None else None


def confirm_volume(pair, first, last, elapsed):
    v = pair["volume"]
    if first["year"] < 2021 or last["year"] > 2024:
        check(v is None, "units")
        return
    n, a = (F(first["values"][k]) for k in ("net", "annual"))
    m, b = (F(last["values"][k]) for k in ("net", "annual"))
    expected = n-elapsed*a if n >= elapsed*a else F(0)
    check([F(v[k]) for k in ("earlier", "annual", "expected", "later", "later_annual", "delta", "change")] ==
          [n, a, expected, m, b, m-expected, m-n], "annual net volume")
    stock = (m-n)*(a+b)/(2*a*b)
    rate = (a-b)*(n+m)/(2*a*b)
    check(stock+rate == m/b-n/a, "rational decomposition")
    rem = F(last["values"]["years"])-F(first["values"]["years"])-stock-rate
    for k, ref in zip(("earlier", "later", "held_rate", "held_stock", "stock", "rate", "remainder"),
                      (n/a, m/b, m/a, n/b, stock, rate, rem), strict=True):
        check(abs(F(v["split"][k])-ref) <= F(1, 2*10**12), "ratio rounding "+k)


def verify_score(score, members):
    eligible = [r for r in members if r["check"] == "compared"]
    counts = Counter(r["check"] for r in members)
    check(score["n"] == len(eligible) and score["total"] == len(members) and score["checks"] == counts,
          "score accounting")
    miss = [abs(F(t["error"])) for t in eligible]
    stay = [abs(F(t["change"])) for t in eligible]
    shifts = [F(t["shift"]) for t in eligible]
    check([number(score[k]) for k in ("median_error", "median_unchanged_error", "median_shift")] ==
          [mid(miss), mid(stay), mid(shifts)], "medians")
    check(score["moved_over_year"] == sum(v < -1 or v > 1 for v in shifts)
          and score["wins"] == Counter(t["winner"] for t in eligible), "winner counts")
    ended = [p for p in eligible if F(p["expected"]) == 0]
    check(score["elapsed"] == len(ended) and score["positive_after_elapsed"] == sum(bool(F(p["later"])) for p in ended)
          and score["at_most_five"] == sum(F(p["later"]) <= 5 for p in eligible)
          and score["later_than_five"] == sum(F(p["earlier"]) <= 5 < F(p["later"]) for p in eligible), "thresholds")
    stocks = [p["volume"] for p in eligible if p["volume"] is not None]
    v = score["volume"]
    check(v["n"] == v["split"] == len(stocks) and v["increases"] == sum(F(p["change"]) > 0 for p in stocks)
          and number(v["median_error"]) == mid([abs(F(p["delta"])) for p in stocks])
          and number(v["median_unchanged_error"]) == mid([abs(F(p["change"])) for p in stocks]), "volume score")


def check_scores(scores, pairs):
    check(set(scores) == {"all", "labels", "bounded", "near", "continuous"}, "cohorts")
    for name, summary in scores.items():
        verify_score(summary, [r for r in pairs if name == "all" or r.get(name)])


def verify_mass(points, loads, records, mass):
    reasons, deltas = Counter(), []
    tested = within = 0
    for (year, key), codes in points.items():
        obs = records[codes[0]]
        v = obs["values"]
        schedule = loads[year][key]["schedule"]
        matches = {k: r["reconciled"] for k, r in records.items()
                   if r["kind"] == "tonnage" and r["key"] == key and str(r["year"]) == year}
        check(schedule["tons"] == matches, "mass row set")
        if obs["check"] == "conflict":
            reason = "capacity conflict"
        elif v["days"] is None or v["daily"] is None:
            reason = "missing schedule"
        else:
            amount = F(v["days"])*F(v["daily"])
            check(F(schedule["product"]) == amount, "schedule arithmetic")
            check(len(matches) <= 1, "duplicate tons reports")
            if not matches:
                reason = "missing report"
            elif None in matches.values():
                reason = "unreconciled"
            else:
                reason = "compared"
                total = F(next(iter(matches.values())))
                gap = amount-total
                deltas.append(abs(gap))
                in_band = abs(gap/total) <= F(1, 100) if total else None
                check(F(schedule["delta"]) == gap and schedule["within_one_percent"] is in_band, "mass difference")
                tested += in_band is not None
                within += in_band is True
        check(schedule["check"] == reason and ("delta" in schedule) == (reason == "compared")
              and ("product" in schedule) == (reason not in ("capacity conflict", "missing schedule")), "schedule rule")
        reasons[reason] += 1
    check(mass["n"] == len(points) and mass["counts"] == reasons and mass["tested"] == tested and
          mass["within_one_percent"] == within and F(mass["median_gap"]) == mid(deltas), "schedule totals")


def check_workloads(workloads, records):
    """Search backward from each starting year in the workbook rows. No rolling state."""
    index = defaultdict(lambda: defaultdict(list))
    for code, row in records.items():
        if row["kind"] == "capacity" and row["key"] and row["year_check"] != "conflict":
            index[row["key"]][row["year"]].append(code)
    for files in index.values():
        for ids in files.values():
            ids.sort(key=lambda i: records[i]["row"])

    def state(ids):
        if not ids:
            return "absent", None
        if len({tuple(sorted(records[i]["values"].items())) for i in ids}) > 1:
            return "conflict", None
        raw = records[ids[0]]["values"]["years"]
        return ("missing" if raw is None else "short" if F(raw) <= 5 else "long"), raw

    groups = ("listed", "countdown", "one_gap", "older", "above", "older_above", "unusable", "unseen")
    outcomes = ("short", "long", "absent", "conflict", "missing")

    def summary(cube):
        return {g: dict(total=sum(cube[g, k] for k in outcomes), **{k: cube[g, k] for k in outcomes}) for g in groups}

    total = windows = 0
    check(set(workloads) == set(map(str, range(1, 13))), "review distances")
    for distance, result in workloads.items():
        d = int(distance)
        pooled = Counter()
        rows = {(r["start"], r["key"]): r for r in result["cases"]}
        check(len(rows) == len(result["cases"]), "duplicate review")
        starts = range(2013, 2026-d)
        check(result["windows"].keys() == set(map(str, starts)), "review windows")
        for start in starts:
            end = start+d
            cube = Counter()
            for key, files in index.items():
                seen = max((y for y in files if y <= start), default=None)
                if seen is None and end not in files:
                    continue
                origin, target = files.get(seen, []), files.get(end, [])
                outcome, _ = state(target)
                label, raw = state(origin)
                if seen is None:
                    group = "unseen"
                elif raw is None:
                    group = "unusable"
                elif seen == start and label == "short":
                    group = "listed"
                elif F(raw)+seen > end+5:
                    group = "above" if seen == start else "older_above"
                else:
                    group = {0: "countdown", 1: "one_gap"}.get(start-seen, "older")
                check(rows.pop((start, key), None) ==
                      dict(start=start, end=end, key=key, group=group, seen=seen, source=origin,
                           estimate=raw, outcome=outcome, target=target), "earlier evidence or later outcome")
                cube[group, outcome] += 1
            check(result["windows"][str(start)] == summary(cube), "review by start year")
            pooled.update(cube)
            windows += 1
        check(not rows and result["groups"] == summary(pooled), "pooled review counts")
        total += sum(pooled.values())
    return dict(windows=windows, cases=total)


def check_followup(reports, records):
    """Start at the source rows. Take the union of pairs reached in either direction."""
    values, conflicts = {}, set()
    for r in records.values():
        if r["kind"] != "capacity" or not r["key"] or r["year_check"] == "conflict":
            continue
        loc = (r["year"], r["key"])
        if r["check"] == "conflict":
            conflicts.add(loc)
        else:
            values[loc] = number(r["values"]["years"])
    short = {loc for loc, v in values.items() if v is not None and v <= 5}

    def label(loc):
        if loc in conflicts:
            return "conflict"
        if loc not in values:
            return "absent"
        if values[loc] is None:
            return "missing"
        return "short" if loc in short else "long"

    total = 0
    check(set(reports) == set(map(str, range(1, 13))), "follow-up distances")
    for distance, result in reports.items():
        d = int(distance)
        starts = {(y, k) for y, k in short if y+d <= 2025}
        ends = {(y-d, k) for y, k in short if y-d >= 2013}
        repeated = len(starts & ends)
        cases = {(r["start"], r["key"]): r for r in result["items"]}
        check(cases.keys() == starts | ends and len(cases) == len(result["items"]), "follow-up union")
        check((result["starts"], result["ends"], result["start_keys"], result["end_keys"]) ==
              (len(starts), len(ends), len({k for _, k in starts}), len({k for _, k in ends})), "key counts")
        check(result["at_end"] == Counter(label((y+d, k)) for y, k in starts)
              and result["at_start"] == Counter(label(loc) for loc in ends), "two directions")
        left, right, gaps = [], [], Counter()
        ties = 0
        for (y, k), item in cases.items():
            z = y+d
            check(item["before"] == label((y, k)) and item["after"] == label((z, k)) and item["end"] == z,
                  "follow-up row association")
            old, new = values.get((y, k)), values.get((z, k))
            if (y, k) not in starts or new is not None:
                check("gap" not in item and "return_year" not in item, "spurious recovery")
                if (y, k) in starts:
                    left.append(abs(max(old-d, 0)-new))
                    right.append(abs(old-new))
                continue
            ties += old == 0
            seen = sorted(t for (t, key), v in values.items() if key == k and z < t <= z+2 and v is not None)
            gap = "censored" if z >= 2024 else "returned" if seen else "unresolved"
            check(item["gap"] == gap and item.get("return_year") == (seen[0] if gap == "returned" else None),
                  "two equal opportunities")
            gaps[gap] += 1
        n = sum(gaps.values())
        delta = sum((a < b)-(a > b) for a, b in zip(left, right, strict=True))
        check(gaps == result["gaps"] and n == result["unknown"] and ties == result["fixed_ties"]
              and result["repeated_bounds"] == [repeated, repeated+n] and result["margin"] == delta
              and result["margin_bounds"] == [delta-n+ties, delta+n-ties], "bounds on counts")
        for errors, field in [(left, "countdown_bounds"), (right, "unchanged_bounds")]:
            # A sentinel strictly above every known error. A median that moves with it has no finite upper bound.
            high = max(errors, default=0)+1
            best = mid(errors+[F(0)]*n)
            worst = mid(errors+[high]*n)
            if worst != mid(errors+[high+1]*n):
                worst = None
            check(list(map(number, result[field])) == [best, worst], "median error bounds")
        total += len(cases)
    return dict(year_gaps=len(reports), rows=total)


def check_history(db):
    comparison = db["comparisons"]
    series = comparison["series"]
    years = sorted(series)
    records = db["records"]
    check(years == list(map(str, range(2013, 2026))), "missing file year")
    points = defaultdict(list)
    missing = Counter()
    for code, r in records.items():
        if r["kind"] == "capacity":
            if r["year_check"] == "conflict":
                missing["wrong year"] += 1
            elif r["key"]:
                points[str(r["year"]), r["key"]].append(code)
            else:
                missing["no permit"] += 1
    check(comparison["omitted"] == missing and set(points) == {(y, k) for y in years for k in series[y]}, "cohort")
    for (year, key), ids in points.items():
        p = series[year][key]
        check(p["rows"] == sorted(ids, key=lambda i: records[i]["row"])
              and p["yd3"] is (2021 <= int(year) <= 2024)
              and all(records[k]["check"] == p["check"] for k in ids), "annual group")
        source = [number(records[k]["values"]["years"]) for k in ids]
        if None in source:
            check("range" not in p and "years" not in p, "missing estimate")
        else:
            check(list(map(F, p["range"])) == [min(source), max(source)], "annual range")
            if p["check"] != "conflict":
                check(F(p["years"]) == source[0], "annual estimate")
            else:
                check("years" not in p, "conflict upgraded")
    verify_mass(points, series, records, comparison["mass"])
    spans, pooled = comparison["spans"], defaultdict(list)
    check(set(spans) == {a+"-"+b for a, b in combinations(years, 2)}, "windows")
    for a, b in combinations(years, 2):
        interval = spans[a+"-"+b]
        step = int(b)-int(a)
        cases = interval["cases"]
        check((interval["start"], interval["end"]) == (int(a), int(b))
              and interval["added"] == sorted(series[b].keys()-series[a].keys())
              and series[a].keys() == cases.keys(), "window bounds")
        for k, result in cases.items():
            left, right = points[(a, k)], points.get((b, k), [])
            source = records[left[0]]
            x = number(source["values"]["years"])
            check(result["near"] is (x is not None and x <= 5 and source["check"] != "conflict"), "near")
            if right:
                same = all(records[i][f] == source[f] and source[f] for i in left+right for f in ("name", "type"))
                check(result["labels"] is same, "name and type")
            complete = all(records[r]["values"]["years"] is not None for r in left+right)
            if not right:
                reason = "absent"
            elif any(records[r]["check"] == "conflict" for r in left+right):
                reason = "conflict"
            else:
                reason = "compared" if complete else "no years"
            check(result["check"] == reason, "pair check")
            if right and complete:
                shifts = [F(records[j]["values"]["years"])+int(b)-F(records[i]["values"]["years"])-int(a)
                          for i, j in product(left, right)]
                check(list(map(F, result["shift_range"])) == [min(shifts), max(shifts)], "pair envelope")
            else:
                check("shift_range" not in result, "incomplete range")
            if reason != "compared":
                check(not {"expected", "shift", "error", "winner", "volume"} & result.keys(), "withheld result")
                continue
            arrival = records[right[0]]
            y = F(arrival["values"]["years"])
            predicted = x-step if x > step else F(0)
            check([F(result[f]) for f in ("earlier", "later", "expected", "error", "change", "shift")] ==
                  [x, y, predicted, y-predicted, y-x, (y+int(b))-(x+int(a))], "countdown")
            diff = (predicted-y)**2-(x-y)**2
            check(result["winner"] == ("tie" if diff == 0 else "countdown" if diff < 0 else "unchanged"),
                  "closer rule")
            present = sum("years" in series[z].get(k, {}) for z in years if a <= z <= b)
            check(result["continuous"] is (present == step+1)
                  and result["bounded"] is (max(x+int(a), y+int(b)) <= 2200), "sensitivity")
            confirm_volume(result, source, arrival, step)
        check_scores(interval["scores"], cases.values())
        pooled[str(step)].extend(cases.values())
    check(pooled.keys() == comparison["horizons"].keys(), "horizons")
    for step, items in pooled.items():
        check_scores(comparison["horizons"][step], items)
    all_cases = [r for seq in pooled.values() for r in seq]
    return dict(years=len(years), windows=len(spans), score_sets=5*(len(spans)+len(pooled)),
                cases=Counter(r["check"] for r in all_cases), volumes=sum(bool(r.get("volume")) for r in all_cases),
                permit_years=len(points), keys=len({key for _, key in points}))
