"""P02 step 5: join GHGRP HH (RY2023) to TX TCEQ AS-187 (FY2024) and CA SWIS (live 2026-11-30) at grade A/B; compare
GHGRP-derived remaining capacity with the state-reported figure.

Grades (R3 §5.2): A = exact shared key chain; B = spatial <= 1 km + shared distinctive name token. Nothing below B is used.
  TX A: GHGRP pub_dim_facility.frs_id -> FRS frs_program_facility 'TX-TCEQ ACR' RN -> TCEQ list RN -> permit -> AS-187 row.
  CA A: GHGRP frs_id == SWIS 'EPA Federal RegistryID'.
GHGRP remaining (metric t) = landfill_capacity - (sum hist_yr pre-reporting years + sum ann 2010..2023), deduped per year.
Unit identities only (E501): 1 short ton = 0.90718474 t; 1 t = 2204.62262 lb.  Densities are assumptions, labelled.
Usage: python -I 05_join_compare.py DATA_DIR OUT_DIR
"""
import csv, glob, json, math, os, random, re, statistics as st, sys
from collections import defaultdict, Counter

DATA, OUT = sys.argv[1], sys.argv[2]
ST = 0.90718474
LB_PER_T = 2204.62262
TX_ASOF = 2024 + 8 / 12          # 2024-08-31
STOP = set('''LANDFILL LANDFILLS SANITARY COUNTY CITY OF THE SOLID WASTE DISPOSAL SITE FACILITY MUNICIPAL MSW LF INC LLC LP
TX TEXAS CA CALIFORNIA REGIONAL RECYCLING ENVIRONMENTAL CENTER CENTRE MANAGEMENT CLASS AND CO COMPANY SYSTEMS SYSTEM SERVICES
SERVICE AREA DISTRICT RESOURCE RECOVERY PARK FACILITIES AUTHORITY SWDS SLF MRF II III I IV DS'''.split())


def rd(p):
    with open(p, encoding='utf-8', newline='') as f:
        return list(csv.DictReader(f))


def fnum(s):
    try:
        return float(s)
    except (TypeError, ValueError):
        return None


def toks(s):
    return {t for t in re.findall(r'[A-Z0-9]+', (s or '').upper()) if t not in STOP and len(t) > 1}


def strong_name(a, b):
    ta, tb = toks(a), toks(b)
    if not ta or not tb:
        return False
    inter = ta & tb
    return len(inter) >= 2 or len(inter) / len(ta | tb) >= 0.5


def hav(a, b, c, d):
    if None in (a, b, c, d):
        return None
    p1, p2 = math.radians(a), math.radians(c)
    dp, dl = p2 - p1, math.radians(d - b)
    x = math.sin(dp / 2) ** 2 + math.cos(p1) * math.cos(p2) * math.sin(dl / 2) ** 2
    return 6371.0 * 2 * math.asin(math.sqrt(x))


def q(xs, p):
    xs = sorted(xs)
    if not xs:
        return None
    k = (len(xs) - 1) * p
    f = math.floor(k)
    c = min(f + 1, len(xs) - 1)
    return xs[f] + (xs[c] - xs[f]) * (k - f)


def summ(xs, boot=True):
    xs = [x for x in xs if x is not None and math.isfinite(x)]
    if not xs:
        return {'n': 0}
    d = {'n': len(xs), 'median': q(xs, .5), 'p25': q(xs, .25), 'p75': q(xs, .75), 'p10': q(xs, .1), 'p90': q(xs, .9),
         'min': min(xs), 'max': max(xs)}
    if boot and len(xs) >= 8:
        rng = random.Random(20261130)
        meds = sorted(q([rng.choice(xs) for _ in xs], .5) for _ in range(2000))
        d['median_boot95'] = [meds[49], meds[1949]]
    return {k: (round(v, 4) if isinstance(v, float) else v) for k, v in d.items()}


def ratio_bands(rs):
    rs = [r for r in rs if r is not None and r > 0]
    n = len(rs)
    if not n:
        return {}
    return {'within_10pct': round(sum(1 for r in rs if abs(r - 1) <= .10) / n, 3),
            'within_25pct': round(sum(1 for r in rs if abs(r - 1) <= .25) / n, 3),
            'within_factor2': round(sum(1 for r in rs if .5 <= r <= 2) / n, 3),
            'abs_log2_p90': round(q([abs(math.log2(r)) for r in rs], .9), 3)}


# ---------- GHGRP yearly series (for date alignment) ----------
G = os.path.join(DATA, 'ghgrp')
series = defaultdict(dict)
for p in sorted(glob.glob(os.path.join(G, 'hh_hist_*.csv'))):
    for r in rd(p):
        y = fnum(r['hist_waste_disposal_year'])
        if y is not None and int(y) not in series[r['facility_id']]:
            series[r['facility_id']][int(y)] = fnum(r['histyr_ann_wste_disposal_qty']) or 0.0
for r in rd(os.path.join(G, 'hh_ann_waste_disposal_qty_2023.csv')):
    y = fnum(r['waste_disp_reporting_year'])
    if y is not None and int(y) not in series[r['facility_id']]:
        series[r['facility_id']][int(y)] = fnum(r['total_waste_disposal_qty_ry']) or 0.0


def cum_through(fid, t):
    """Cumulative t disposed up to fractional year t (e.g. 2024.667). Years after the last reported are extrapolated
    at the last reported annual rate (temporal-mismatch correction; labelled)."""
    s = series.get(fid, {})
    if not s:
        return None
    last = max(s)
    tot = 0.0
    y0 = int(math.floor(t))
    for y, v in s.items():
        if y < y0:
            tot += v
    frac = t - y0
    if y0 in s:
        tot += frac * s[y0]
    elif y0 > last:
        rate = s[last]
        tot += rate * ((y0 - last - 1) + frac)
    return tot


gs = rd(os.path.join(OUT, 'ghgrp_sites_TX_CA.csv'))
for g in gs:
    for k in ('capacity_t', 'cum_total_t', 'cum_hist_t', 'ann_2023_t', 'rem_full_t', 'rem_hist_only_t', 'latitude',
              'longitude', 'est_closure_yr'):
        g[k] = fnum(g[k])
    if g['est_closure_yr'] is not None and g['est_closure_yr'] > 2500:
        g['est_closure_yr'] = None

summary = {'generated_utc': '2026-11-30', 'notes': []}

# ============================ TEXAS ============================
tx = rd(os.path.join(OUT, 'tx_as187_fy2024_landfills.csv'))
for r in tx:
    for k in ('tons_fy2024_st', 'rem_cy', 'rate_lb_cy', 'rem_tons_st', 'rem_yrs', 'list_lat', 'list_lon'):
        r[k] = fnum(r[k])
frs = rd(os.path.join(OUT, 'frs_tx_programs.csv'))
rn_by_fid = defaultdict(set)
for r in frs:
    if r['pgm_sys_acrnm'] == 'TX-TCEQ ACR':
        rn_by_fid[r['facility_id']].add(r['pgm_sys_id'].strip().upper())
frs_fetched = {r['facility_id'] for r in frs}
tx_by_rn = defaultdict(list)
for r in tx:
    for rn in r['rn'].split('|'):
        if rn:
            tx_by_rn[rn.upper()].append(r)

gtx = [g for g in gs if g['state'] == 'TX']
links = []   # (fid, permit, grade, dist_km)
for g in gtx:
    hits = {}
    for rn in rn_by_fid.get(g['facility_id'], ()):
        for r in tx_by_rn.get(rn, []):
            hits[r['permit']] = ('A', hav(g['latitude'], g['longitude'], r['list_lat'], r['list_lon']))
    if not hits:
        gt = toks(g['facility_name'])
        for r in tx:
            dkm = hav(g['latitude'], g['longitude'], r['list_lat'], r['list_lon'])
            if dkm is not None and dkm <= 1.0 and (gt & (toks(r['site_name']) | toks(r['list_name']))):
                hits[r['permit']] = ('B', dkm)
    if not hits:   # R = relaxed sensitivity tier (NOT grade A/B): <=25 km + strong name match; excluded from primary stats
        for r in tx:
            dkm = hav(g['latitude'], g['longitude'], r['list_lat'], r['list_lon'])
            if dkm is not None and dkm <= 25 and (strong_name(g['facility_name'], r['site_name']) or strong_name(g['facility_name'], r['list_name'])):
                hits[r['permit']] = ('R', dkm)
    for p, (gr, dkm) in hits.items():
        links.append((g['facility_id'], p, gr, dkm))

permit_to_fids = defaultdict(set)
for fid, p, gr, dkm in links:
    permit_to_fids[p].add(fid)
tx_by_permit = {r['permit']: r for r in tx}
gby = {g['facility_id']: g for g in gs}
tx_rows = []
for fid in sorted({l[0] for l in links}):
    g = gby[fid]
    L = [l for l in links if l[0] == fid]
    prs = [tx_by_permit[l[1]] for l in L]
    t1 = [r for r in prs if '1' in r['type']] or prs        # MSW (Type I / IAE) permits; fall back to all
    shared = any(len(permit_to_fids[l[1]]) > 1 for l in L)
    prim = max(t1, key=lambda r: r['tons_fy2024_st'] or 0)
    s_rem_st = sum(r['rem_tons_st'] or 0 for r in t1)
    s_rem_cy = sum(r['rem_cy'] or 0 for r in t1)
    s_tons = sum(r['tons_fy2024_st'] or 0 for r in t1)
    s_rem_all = sum(r['rem_tons_st'] or 0 for r in prs)
    g_cum = cum_through(fid, TX_ASOF)
    g_rem_t = (g['capacity_t'] - g_cum) if (g['capacity_t'] is not None and g_cum is not None) else None
    g_rem_t_hist = g['rem_hist_only_t']
    a23 = g['ann_2023_t']
    rec = {
        'facility_id': fid, 'ghgrp_name': g['facility_name'], 'parent': g['parent_company'], 'is_open': g['is_open'],
        'grade': min(l[2] for l in L), 'max_dist_km': round(max((l[3] or 0) for l in L), 2),
        'permits': '|'.join(sorted(l[1] for l in L)), 'n_permits': len(L), 'n_type1': len(t1),
        'permit_shared_with_other_fid': shared, 'tx_site_name': prim['site_name'], 'tx_type': prim['type'],
        'capacity_t': g['capacity_t'], 'g_cum_t_asof': round(g_cum, 0) if g_cum is not None else None,
        'g_rem_st_asof': round(g_rem_t / ST, 0) if g_rem_t is not None else None,
        'g_rem_hist_only_st': round(g_rem_t_hist / ST, 0) if g_rem_t_hist is not None else None,
        's_rem_st': s_rem_st, 's_rem_cy': s_rem_cy, 's_rate_lb_cy': prim['rate_lb_cy'], 's_tons_fy24_st': s_tons,
        's_rem_yrs_primary': prim['rem_yrs'], 's_rem_st_allpermits': s_rem_all,
        'g_ann2023_st': round(a23 / ST, 0) if a23 else None, 'meth_2023': g['meth_2023'],
        'est_closure_yr': g['est_closure_yr'],
    }
    rec['ratio_rem'] = (rec['g_rem_st_asof'] / s_rem_st) if (s_rem_st and rec['g_rem_st_asof'] is not None) else None
    rec['ratio_rem_allpermits'] = (rec['g_rem_st_asof'] / s_rem_all) if (s_rem_all and rec['g_rem_st_asof'] is not None) else None
    rec['ratio_rem_hist_only'] = (rec['g_rem_hist_only_st'] / s_rem_st) if (s_rem_st and rec['g_rem_hist_only_st'] is not None) else None
    rec['ratio_ann'] = (rec['g_ann2023_st'] / s_tons) if (s_tons and rec['g_ann2023_st']) else None
    # GHGRP t -> cy at a fixed 1,200 lb/cy (assumption) vs state cy: exposes the density trap
    rec['ratio_cy_fixed1200'] = ((g_rem_t * LB_PER_T / 1200) / s_rem_cy) if (s_rem_cy and g_rem_t is not None) else None
    yrs_rate = (g_rem_t / a23) if (g_rem_t is not None and a23) else None
    yrs_clo = (g['est_closure_yr'] - TX_ASOF) if g['est_closure_yr'] else None
    rec['g_yrs_rate'] = round(yrs_rate, 1) if yrs_rate is not None else None
    rec['g_yrs_closure'] = round(yrs_clo, 1) if yrs_clo is not None else None
    rec['dyrs_rate'] = (yrs_rate - prim['rem_yrs']) if (yrs_rate is not None and prim['rem_yrs'] is not None) else None
    rec['dyrs_closure'] = (yrs_clo - prim['rem_yrs']) if (yrs_clo is not None and prim['rem_yrs'] is not None) else None
    for k in ('ratio_rem', 'ratio_rem_allpermits', 'ratio_rem_hist_only', 'ratio_ann', 'ratio_cy_fixed1200', 'dyrs_rate', 'dyrs_closure'):
        if rec[k] is not None:
            rec[k] = round(rec[k], 4)
    tx_rows.append(rec)

with open(os.path.join(OUT, 'tx_joined.csv'), 'w', newline='', encoding='utf-8') as fo:
    w = csv.DictWriter(fo, fieldnames=list(tx_rows[0].keys()))
    w.writeheader()
    w.writerows(tx_rows)

prim_all = [r for r in tx_rows if r['is_open'] == 'Y' and not r['permit_shared_with_other_fid']]
prim_set = [r for r in prim_all if r['grade'] in ('A', 'B')]
prim_R = [r for r in prim_all if r['grade'] == 'R']
txs = {
    'ghgrp_TX_facilities': len(gtx), 'ghgrp_TX_open': sum(1 for g in gtx if g['is_open'] == 'Y'),
    'frs_no_program_rows_or_error': len([g['facility_id'] for g in gtx if g['facility_id'] not in frs_fetched]),
    'frs_with_TCEQ_RN': sum(1 for g in gtx if rn_by_fid.get(g['facility_id'])),
    'open_frs_with_TCEQ_RN': sum(1 for g in gtx if g['is_open'] == 'Y' and rn_by_fid.get(g['facility_id'])),
    'joined_any': len(tx_rows), 'joined_grade_A': sum(1 for r in tx_rows if r['grade'] == 'A'),
    'joined_grade_B': sum(1 for r in tx_rows if r['grade'] == 'B'),
    'joined_tier_R_relaxed': sum(1 for r in tx_rows if r['grade'] == 'R'),
    'R_tier_n_in_set': len(prim_R),
    'R_tier_ratio_rem': summ([r['ratio_rem'] for r in prim_R]),
    'R_tier_ratio_ann': summ([r['ratio_ann'] for r in prim_R]),
    'R_tier_dyrs_closure': summ([r['dyrs_closure'] for r in prim_R]),
    'AB_plus_R_ratio_rem': summ([r['ratio_rem'] for r in prim_all]),
    'AB_plus_R_ratio_rem_bands': ratio_bands([r['ratio_rem'] for r in prim_all]),
    'joined_closed_ghgrp': sum(1 for r in tx_rows if r['is_open'] != 'Y'),
    'shared_permit_fids': sum(1 for r in tx_rows if r['permit_shared_with_other_fid']),
    'multi_permit_fids': sum(1 for r in tx_rows if r['n_permits'] > 1),
    'analysis_set_n': len(prim_set),
    'ratio_rem': summ([r['ratio_rem'] for r in prim_set]), 'ratio_rem_bands': ratio_bands([r['ratio_rem'] for r in prim_set]),
    'ratio_rem_negative_ghgrp': sum(1 for r in prim_set if r['g_rem_st_asof'] is not None and r['g_rem_st_asof'] < 0),
    'ratio_rem_allpermits': summ([r['ratio_rem_allpermits'] for r in prim_set]),
    'ratio_rem_hist_only (MO-literal method)': summ([r['ratio_rem_hist_only'] for r in prim_set]),
    'ratio_ann_CY2023_vs_FY2024': summ([r['ratio_ann'] for r in prim_set]), 'ratio_ann_bands': ratio_bands([r['ratio_ann'] for r in prim_set]),
    'ratio_cy_at_fixed_1200lb': summ([r['ratio_cy_fixed1200'] for r in prim_set]),
    'tx_rate_lb_cy_type1_all206': summ([r['rate_lb_cy'] for r in tx if '1' in r['type'] and r['rate_lb_cy']], boot=False),
    'tx_rate_lb_cy_joined': summ([r['s_rate_lb_cy'] for r in prim_set], boot=False),
    'dyrs_rate (GHGRP rem/ann2023 - TX RemYrs)': summ([r['dyrs_rate'] for r in prim_set]),
    'dyrs_closure (GHGRP est closure - asof - TX RemYrs)': summ([r['dyrs_closure'] for r in prim_set]),
    'abs_dyrs_rate_p90': q([abs(r['dyrs_rate']) for r in prim_set if r['dyrs_rate'] is not None], .9),
    'abs_dyrs_closure_p90': q([abs(r['dyrs_closure']) for r in prim_set if r['dyrs_closure'] is not None], .9),
}
# coverage: AS-187 Type I/IAE landfills joined vs not
joined_permits = {p for r in tx_rows if r['grade'] in ('A', 'B') for p in r['permits'].split('|')}
joined_permits_R = {p for r in tx_rows for p in r['permits'].split('|')}
t1all = [r for r in tx if '1' in r['type']]
jt = [r for r in t1all if r['permit'] in joined_permits]
nj = [r for r in t1all if r['permit'] not in joined_permits]
txs['coverage'] = {
    'as187_type1_landfills': len(t1all), 'as187_type1_joined': len(jt),
    'share_type1_tons_joined': round(sum(r['tons_fy2024_st'] or 0 for r in jt) / sum(r['tons_fy2024_st'] or 0 for r in t1all), 4),
    'share_type1_remtons_joined': round(sum(r['rem_tons_st'] or 0 for r in jt) / sum(r['rem_tons_st'] or 0 for r in t1all), 4),
    'share_type1_tons_joined_incl_R': round(sum(r['tons_fy2024_st'] or 0 for r in t1all if r['permit'] in joined_permits_R) / sum(r['tons_fy2024_st'] or 0 for r in t1all), 4),
    'median_tons_joined': q([r['tons_fy2024_st'] for r in jt], .5), 'median_tons_unjoined': q([r['tons_fy2024_st'] for r in nj], .5),
    'unjoined_type1_with_tons_gt_100k': [(r['permit'], r['site_name'], r['tons_fy2024_st']) for r in nj if (r['tons_fy2024_st'] or 0) > 100000],
}
# by method flag (scales vs other) - candidate pooling covariate
for lab, fn in (('scales_2023', lambda r: 'USED SCALES' in (r['meth_2023'] or '')), ('nonscales_2023', lambda r: 'USED SCALES' not in (r['meth_2023'] or ''))):
    sub = [r for r in prim_set if fn(r)]
    txs[f'ratio_rem_{lab}'] = summ([r['ratio_rem'] for r in sub], boot=False)
    txs[f'ratio_ann_{lab}'] = summ([r['ratio_ann'] for r in sub], boot=False)
summary['TX'] = txs

# ============================ CALIFORNIA ============================
ca = rd(os.path.join(OUT, 'ca_swis_disposal_activities.csv'))
for r in ca:
    for k in ('rem_cap', 'rem_cap_date_yr', 'max_permit_cap', 'cease_yr', 'lat', 'lon', 'disposal_acres'):
        r[k] = fnum(r[k])
act = [r for r in ca if r['act_status'] in ('Active', 'Inactive', 'Closing')]
sites = defaultdict(list)
for r in act:
    sites[r['swis']].append(r)
site_frs = {s: next((r['frs_id'] for r in L if r['frs_id']), '') for s, L in sites.items()}
frs_to_swis = defaultdict(set)
for s, f in site_frs.items():
    if f:
        frs_to_swis[f].add(s)
gca = [g for g in gs if g['state'] == 'CA']
clinks = []
for g in gca:
    hit = {(s, 'A', hav(g['latitude'], g['longitude'], sites[s][0]['lat'], sites[s][0]['lon'])) for s in frs_to_swis.get(g['frs_id'].strip(), ())}
    if not hit:
        gt = toks(g['facility_name'])
        for s, L in sites.items():
            dkm = hav(g['latitude'], g['longitude'], L[0]['lat'], L[0]['lon'])
            if dkm is not None and dkm <= 1.0 and (gt & toks(L[0]['site_name'])):
                hit.add((s, 'B', dkm))
    if not hit:
        for s, L in sites.items():
            dkm = hav(g['latitude'], g['longitude'], L[0]['lat'], L[0]['lon'])
            if dkm is not None and dkm <= 25 and strong_name(g['facility_name'], L[0]['site_name']):
                hit.add((s, 'R', dkm))
    for s, gr, dkm in hit:
        clinks.append((g['facility_id'], s, gr, dkm))
swis_to_fids = defaultdict(set)
for fid, s, gr, dkm in clinks:
    swis_to_fids[s].add(fid)
ca_rows = []
for fid in sorted({l[0] for l in clinks}):
    g = gby[fid]
    L = [l for l in clinks if l[0] == fid]
    acts = [a for l in L for a in sites[l[1]] if a['rem_cap'] is not None]
    cy = [a for a in acts if a['cap_uom'] == 'Cubic Yards']
    uoms = sorted({a['cap_uom'] for a in acts})
    rec = {'facility_id': fid, 'ghgrp_name': g['facility_name'], 'parent': g['parent_company'], 'is_open': g['is_open'],
           'grade': min(l[2] for l in L), 'max_dist_km': round(max((l[3] or 0) for l in L), 2),
           'swis': '|'.join(sorted({l[1] for l in L})), 'swis_shared_with_other_fid': any(len(swis_to_fids[l[1]]) > 1 for l in L),
           'n_disposal_acts_with_rem': len(acts), 'n_acts_cy': len(cy), 'uoms': '|'.join(uoms),
           'swis_name': sites[L[0][1]][0]['site_name'], 'capacity_t': g['capacity_t']}
    if cy:
        s_rem = sum(a['rem_cap'] for a in cy)
        s_max = sum(a['max_permit_cap'] or 0 for a in cy)
        d = max(a['rem_cap_date_yr'] for a in cy if a['rem_cap_date_yr']) if any(a['rem_cap_date_yr'] for a in cy) else None
        dates = sorted({a['rem_cap_date_yr'] for a in cy if a['rem_cap_date_yr']})
        cease = [a['cease_yr'] for a in cy if a['cease_yr'] and a['cease_type'] == 'Estimated']
        g_cum = cum_through(fid, d) if d else None
        g_rem = (g['capacity_t'] - g_cum) if (g_cum is not None and g['capacity_t']) else None
        rec.update({'s_rem_cy': s_rem, 's_max_permit_cy': s_max, 's_rem_date': d, 's_rem_date_spread_yrs': round(dates[-1] - dates[0], 2) if dates else None,
                    's_cease_est_yr': max(cease) if cease else None,
                    'g_rem_t_at_sdate': round(g_rem, 0) if g_rem is not None else None,
                    'g_frac_rem': round(g_rem / g['capacity_t'], 4) if g_rem is not None else None,
                    's_frac_rem': round(s_rem / s_max, 4) if s_max else None})
        rec['ratio_frac'] = round(rec['g_frac_rem'] / rec['s_frac_rem'], 4) if (rec['g_frac_rem'] is not None and rec['s_frac_rem']) else None
        rec['implied_rem_density_lb_cy'] = round(g_rem * LB_PER_T / s_rem, 0) if (g_rem is not None and s_rem) else None
        rec['implied_design_density_lb_cy'] = round(g['capacity_t'] * LB_PER_T / s_max, 0) if (s_max and g['capacity_t']) else None
        for dens in (1000, 1200, 1400):
            rec[f'ratio_cy_at_{dens}'] = round((g_rem * LB_PER_T / dens) / s_rem, 4) if (g_rem is not None and s_rem) else None
        a23 = g['ann_2023_t']
        g_rem_now = (g['capacity_t'] - cum_through(fid, 2024.0)) if g['capacity_t'] and series.get(fid) else None
        rec['g_yrs_rate_from2024'] = round(g_rem_now / a23, 1) if (g_rem_now is not None and a23) else None
        rec['g_est_closure_yr'] = g['est_closure_yr']
        rec['d_closure_yr (GHGRP est - SWIS est cease)'] = (g['est_closure_yr'] - math.floor(rec['s_cease_est_yr'])) if (g['est_closure_yr'] and rec['s_cease_est_yr']) else None
        rec['s_yrs_from2024'] = round(rec['s_cease_est_yr'] - 2024.0, 1) if rec['s_cease_est_yr'] else None
        rec['dyrs_rate (GHGRP rate-yrs - SWIS cease-yrs)'] = round(rec['g_yrs_rate_from2024'] - rec['s_yrs_from2024'], 1) if (rec['g_yrs_rate_from2024'] is not None and rec['s_yrs_from2024'] is not None) else None
    ca_rows.append(rec)
allk = []
for r in ca_rows:
    for k in r:
        if k not in allk:
            allk.append(k)
with open(os.path.join(OUT, 'ca_joined.csv'), 'w', newline='', encoding='utf-8') as fo:
    w = csv.DictWriter(fo, fieldnames=allk)
    w.writeheader()
    w.writerows(ca_rows)

call = [r for r in ca_rows if r['is_open'] == 'Y' and not r['swis_shared_with_other_fid'] and r.get('s_rem_cy')]
cset = [r for r in call if r['grade'] in ('A', 'B')]
cset_R = [r for r in call if r['grade'] == 'R']
recent = [r for r in cset if r.get('s_rem_date') and r['s_rem_date'] >= 2020]
cas = {
    'ghgrp_CA_facilities': len(gca), 'ghgrp_CA_open': sum(1 for g in gca if g['is_open'] == 'Y'),
    'swis_active_disposal_sites': len(sites), 'swis_active_sites_with_rem_cy': sum(1 for s, L in sites.items() if any(a['rem_cap'] is not None and a['cap_uom'] == 'Cubic Yards' for a in L)),
    'joined_any': len(ca_rows), 'joined_grade_A': sum(1 for r in ca_rows if r['grade'] == 'A'), 'joined_grade_B': sum(1 for r in ca_rows if r['grade'] == 'B'),
    'joined_closed_ghgrp': sum(1 for r in ca_rows if r['is_open'] != 'Y'),
    'joined_no_cy_remaining': sum(1 for r in ca_rows if not r.get('s_rem_cy')),
    'joined_nonCY_uom': [(r['facility_id'], r['uoms']) for r in ca_rows if r['uoms'] and 'Cubic Yards' not in r['uoms']],
    'shared_swis_fids': sum(1 for r in ca_rows if r['swis_shared_with_other_fid']),
    'analysis_set_n': len(cset), 'analysis_set_rem_date_ge_2020_n': len(recent),
    'ratio_frac (GHGRP frac remaining / SWIS frac remaining)': summ([r['ratio_frac'] for r in cset]),
    'ratio_frac_bands': ratio_bands([r['ratio_frac'] for r in cset]),
    'ratio_frac_recent': summ([r['ratio_frac'] for r in recent]),
    'ratio_frac_recent_bands': ratio_bands([r['ratio_frac'] for r in recent]),
    'implied_rem_density_lb_cy': summ([r['implied_rem_density_lb_cy'] for r in cset], boot=False),
    'implied_rem_density_recent': summ([r['implied_rem_density_lb_cy'] for r in recent], boot=False),
    'implied_design_density_lb_cy': summ([r['implied_design_density_lb_cy'] for r in cset], boot=False),
    'share_implied_rem_density_in_800_1800': round(sum(1 for r in cset if r['implied_rem_density_lb_cy'] and 800 <= r['implied_rem_density_lb_cy'] <= 1800) / max(1, len(cset)), 3),
    'ratio_cy_at_1000': summ([r['ratio_cy_at_1000'] for r in cset]), 'ratio_cy_at_1200': summ([r['ratio_cy_at_1200'] for r in cset]),
    'ratio_cy_at_1400': summ([r['ratio_cy_at_1400'] for r in cset]),
    'ratio_cy_at_1200_bands': ratio_bands([r['ratio_cy_at_1200'] for r in cset]),
    'ratio_cy_at_1200_recent': summ([r['ratio_cy_at_1200'] for r in recent]),
    'negative_ghgrp_remaining': sum(1 for r in cset if r['g_rem_t_at_sdate'] is not None and r['g_rem_t_at_sdate'] < 0),
    'd_closure_yr (GHGRP est - SWIS est cease)': summ([r['d_closure_yr (GHGRP est - SWIS est cease)'] for r in cset]),
    'abs_d_closure_yr_p90': q([abs(r['d_closure_yr (GHGRP est - SWIS est cease)']) for r in cset if r['d_closure_yr (GHGRP est - SWIS est cease)'] is not None], .9),
    'dyrs_rate (GHGRP rate-yrs - SWIS cease-yrs)': summ([r['dyrs_rate (GHGRP rate-yrs - SWIS cease-yrs)'] for r in cset]),
    'abs_dyrs_rate_p90': q([abs(r['dyrs_rate (GHGRP rate-yrs - SWIS cease-yrs)']) for r in cset if r['dyrs_rate (GHGRP rate-yrs - SWIS cease-yrs)'] is not None], .9),
    'rem_date_year_dist_analysis_set': sorted(Counter(int(r['s_rem_date']) for r in cset if r.get('s_rem_date')).items()),
}
summary['CA'] = cas
with open(os.path.join(OUT, 'summary.json'), 'w', encoding='utf-8') as fo:
    json.dump(summary, fo, indent=1, default=str)
print(json.dumps(summary, indent=1, default=str))
