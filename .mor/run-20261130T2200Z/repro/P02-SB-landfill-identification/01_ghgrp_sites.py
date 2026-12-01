"""P02 step 1: build a per-facility GHGRP Subpart HH table (RY2023 submission) for TX and CA.

Inputs (untrusted downloads, Envirofacts CSV, 2026-11-30):
  DATA/ghgrp/hh_landfill_info_2023.csv
  DATA/ghgrp/hh_hist_yr_waste_qty  (4 page files hh_hist_*.csv)
  DATA/ghgrp/hh_ann_waste_disposal_qty_2023.csv
  DATA/ghgrp/pub_dim_facility_{TX,CA}_2023.csv
Output: OUT/ghgrp_sites_TX_CA.csv and OUT/ghgrp_national_summary.txt

Units: GHGRP quantities are metric tonnes (t). No conversion is applied here.
Dedup rule: both waste tables repeat the facility-year total once per method row; keep one total per (facility, year).
Cumulative disposal: hist table covers only years BEFORE first reporting year; ann table covers 2010-2023.
Usage: python -I 01_ghgrp_sites.py DATA_DIR OUT_DIR
"""
import csv, glob, os, sys, statistics as st
from collections import defaultdict

DATA, OUT = sys.argv[1], sys.argv[2]
G = os.path.join(DATA, 'ghgrp')


def fnum(s):
    try:
        return float(s)
    except (TypeError, ValueError):
        return None


def rd(p):
    with open(p, encoding='utf-8', newline='') as f:
        return list(csv.DictReader(f))


info = {r['facility_id']: r for r in rd(os.path.join(G, 'hh_landfill_info_2023.csv'))}

hist = defaultdict(dict)       # fid -> year -> total (deduped)
hist_dup_rows = 0
for p in sorted(glob.glob(os.path.join(G, 'hh_hist_*.csv'))):
    for r in rd(p):
        y = fnum(r['hist_waste_disposal_year'])
        if y is None:
            continue
        y = int(y)
        if y in hist[r['facility_id']]:
            hist_dup_rows += 1
            continue
        hist[r['facility_id']][y] = fnum(r['histyr_ann_wste_disposal_qty']) or 0.0

ann = defaultdict(dict)        # fid -> year -> total (deduped)
ann_meth = defaultdict(dict)   # fid -> year -> set(methods with nonzero by-method qty)
for r in rd(os.path.join(G, 'hh_ann_waste_disposal_qty_2023.csv')):
    y = fnum(r['waste_disp_reporting_year'])
    if y is None:
        continue
    y = int(y)
    fid = r['facility_id']
    if y not in ann[fid]:
        ann[fid][y] = fnum(r['total_waste_disposal_qty_ry']) or 0.0
    if (fnum(r['waste_disposal_qty_ry_by_mthd']) or 0) > 0:
        ann_meth[fid].setdefault(y, set()).add(r['method_used_to_find_qty'][:20])

fac = {}
for s in ('TX', 'CA'):
    for r in rd(os.path.join(G, f'pub_dim_facility_{s}_2023.csv')):
        if r['facility_id'] in info:
            fac[r['facility_id']] = r

cols = ['facility_id', 'state', 'facility_name', 'latitude', 'longitude', 'frs_id', 'parent_company',
        'capacity_t', 'first_yr_accepted', 'last_yr_accepted', 'est_closure_yr', 'is_open', 'has_gccs', 'scales',
        'hist_first_yr', 'hist_last_yr', 'n_hist_yrs', 'cum_hist_t', 'ann_first_yr', 'ann_last_yr', 'n_ann_yrs',
        'cum_ann_t', 'gap_yrs_missing', 'cum_total_t', 'ann_2023_t', 'meth_2023', 'rem_hist_only_t', 'rem_full_t',
        'frac_rem_full', 'yrs_left_ghgrp_rate', 'yrs_left_ghgrp_closure']
rows = []
for fid, f in sorted(fac.items()):
    i = info[fid]
    cap = fnum(i['landfill_capacity'])
    h, a = hist.get(fid, {}), ann.get(fid, {})
    cum_h = sum(h.values())
    cum_a = sum(a.values())
    hy = sorted(h)
    ay = sorted(a)
    span = set(range(min(hy + ay), max(hy + ay) + 1)) if (hy or ay) else set()
    gap = len(span - set(hy) - set(ay))
    a23 = a.get(2023)
    cl = fnum(i['estimated_yr_of_lndfil_closure'])
    rem_full = cap - cum_h - cum_a if cap is not None else None
    rows.append({
        'facility_id': fid, 'state': f['state'], 'facility_name': f['facility_name'],
        'latitude': f['latitude'], 'longitude': f['longitude'], 'frs_id': f['frs_id'],
        'parent_company': f['parent_company'], 'capacity_t': cap,
        'first_yr_accepted': i['first_yr_lndfil_accepted_waste'], 'last_yr_accepted': i['last_yr_lndfil_accepted_waste'],
        'est_closure_yr': i['estimated_yr_of_lndfil_closure'], 'is_open': i['is_landfill_open'],
        'has_gccs': i['does_lndfil_have_gas_clct'], 'scales': i['scales_present'],
        'hist_first_yr': hy[0] if hy else '', 'hist_last_yr': hy[-1] if hy else '', 'n_hist_yrs': len(hy),
        'cum_hist_t': round(cum_h, 1), 'ann_first_yr': ay[0] if ay else '', 'ann_last_yr': ay[-1] if ay else '',
        'n_ann_yrs': len(ay), 'cum_ann_t': round(cum_a, 1), 'gap_yrs_missing': gap,
        'cum_total_t': round(cum_h + cum_a, 1), 'ann_2023_t': a23 if a23 is not None else '',
        'meth_2023': '|'.join(sorted(ann_meth.get(fid, {}).get(2023, []))),
        'rem_hist_only_t': round(cap - cum_h, 1) if cap is not None else '',
        'rem_full_t': round(rem_full, 1) if rem_full is not None else '',
        'frac_rem_full': round(rem_full / cap, 4) if cap else '',
        'yrs_left_ghgrp_rate': round(rem_full / a23, 1) if (rem_full is not None and a23) else '',
        'yrs_left_ghgrp_closure': (cl - 2023) if (cl is not None and cl < 2500) else '',
    })

os.makedirs(OUT, exist_ok=True)
with open(os.path.join(OUT, 'ghgrp_sites_TX_CA.csv'), 'w', newline='', encoding='utf-8') as fo:
    w = csv.DictWriter(fo, fieldnames=cols)
    w.writeheader()
    w.writerows(rows)

# National diagnostics (all 1,125 RY2023 HH facilities)
lines = [f'hist duplicate method rows dropped: {hist_dup_rows}']
nat = []
for fid, i in info.items():
    cap = fnum(i['landfill_capacity'])
    h, a = hist.get(fid, {}), ann.get(fid, {})
    if cap is None or cap <= 0:
        continue
    nat.append((fid, cap, sum(h.values()), sum(a.values()), i['is_landfill_open'], max(h, default=None), min(a, default=None)))
n = len(nat)
neg_full = sum(1 for x in nat if x[1] - x[2] - x[3] < 0)
neg_hist = sum(1 for x in nat if x[1] - x[2] < 0)
share_ann = [x[3] / (x[2] + x[3]) for x in nat if (x[2] + x[3]) > 0]
lines += [
    f'facilities with capacity>0: {n}',
    f'facilities with any hist rows: {sum(1 for x in nat if x[5] is not None)}; with any ann rows: {sum(1 for x in nat if x[6] is not None)}',
    f'negative remaining (cap - hist - ann): {neg_full} ({neg_full / n:.1%})',
    f'negative remaining (cap - hist only):  {neg_hist} ({neg_hist / n:.1%})',
    f'share of cumulative disposal that is 2010-2023 (ann table): median {st.median(share_ann):.2f}, '
    f'IQR {st.quantiles(share_ann, n=4)[0]:.2f}-{st.quantiles(share_ann, n=4)[2]:.2f}',
    f'open facilities: {sum(1 for x in nat if x[4] == "Y")}',
]
fr = [(x[1] - x[2] - x[3]) / x[1] for x in nat if x[4] == 'Y']
q = st.quantiles(fr, n=10)
lines.append(f'open sites fraction remaining (cap-cum)/cap: p10 {q[0]:.2f} median {st.median(fr):.2f} p90 {q[8]:.2f}')
with open(os.path.join(OUT, 'ghgrp_national_summary.txt'), 'w', encoding='utf-8') as fo:
    fo.write('\n'.join(lines) + '\n')
print('\n'.join(lines))
print('TX/CA rows', len(rows), {s: sum(1 for r in rows if r['state'] == s) for s in ('TX', 'CA')})
