"""P02 step 6: diagnostics on the A/B joined sets: outliers, error vs fraction remaining (difference-of-large-numbers
amplification), capacity-envelope ratio, CA FRS-ID mismatch, closure-year sanity. Writes OUT/diagnostics.txt.
Usage: python -I 06_diagnostics.py DATA_DIR OUT_DIR
"""
import csv, math, os, sys
DATA, OUT = sys.argv[1], sys.argv[2]
ST = 0.90718474


def rd(p):
    with open(p, encoding='utf-8', newline='') as f:
        return list(csv.DictReader(f))


def f(s):
    try:
        return float(s)
    except (TypeError, ValueError):
        return None


def q(xs, p):
    xs = sorted(x for x in xs if x is not None)
    if not xs:
        return None
    k = (len(xs) - 1) * p
    lo = math.floor(k)
    hi = min(lo + 1, len(xs) - 1)
    return xs[lo] + (xs[hi] - xs[lo]) * (k - lo)


def spearman(a, b):
    pairs = [(x, y) for x, y in zip(a, b) if x is not None and y is not None]
    n = len(pairs)
    if n < 5:
        return None, n

    def rank(v):
        o = sorted(range(n), key=lambda i: v[i])
        r = [0] * n
        for k, i in enumerate(o):
            r[i] = k
        return r
    ra, rb = rank([p[0] for p in pairs]), rank([p[1] for p in pairs])
    d2 = sum((x - y) ** 2 for x, y in zip(ra, rb))
    return round(1 - 6 * d2 / (n * (n * n - 1)), 3), n


out = []
gs = {g['facility_id']: g for g in rd(os.path.join(OUT, 'ghgrp_sites_TX_CA.csv'))}
tx = [r for r in rd(os.path.join(OUT, 'tx_joined.csv')) if r['grade'] in ('A', 'B') and r['is_open'] == 'Y'
      and r['permit_shared_with_other_fid'] == 'False']
out.append(f'TX A/B analysis set n={len(tx)}')
# capacity-envelope ratio: GHGRP capacity vs (state remaining + GHGRP cumulative), both short tons
cap_ratio, frac, alr = [], [], []
for r in tx:
    cap_st = f(r['capacity_t']) / ST
    cum_st = f(r['g_cum_t_asof']) / ST
    s_rem = f(r['s_rem_st'])
    cr = cap_st / (s_rem + cum_st) if (s_rem + cum_st) > 0 else None
    r['cap_ratio'] = cr
    fr = (s_rem / (s_rem + cum_st)) if (s_rem + cum_st) > 0 else None
    r['state_frac_rem'] = fr
    rr = f(r['ratio_rem'])
    r['abs_log2'] = abs(math.log2(rr)) if (rr and rr > 0) else None
    cap_ratio.append(cr)
    frac.append(fr)
    alr.append(r['abs_log2'])
out.append(f"TX capacity-envelope ratio GHGRP_cap/(TX_rem + GHGRP_cum): median {q(cap_ratio, .5):.3f} IQR [{q(cap_ratio, .25):.3f}, {q(cap_ratio, .75):.3f}] p10 {q(cap_ratio, .1):.3f} p90 {q(cap_ratio, .9):.3f}")
out.append(f"TX Spearman(|log2 ratio_rem|, state fraction remaining) = {spearman(alr, frac)}  (negative => near-full sites have larger relative error)")
lowfr = [r for r in tx if r['state_frac_rem'] is not None and r['state_frac_rem'] < 0.3]
hifr = [r for r in tx if r['state_frac_rem'] is not None and r['state_frac_rem'] >= 0.3]
out.append(f"TX |log2 ratio| median: state frac_rem<0.3 n={len(lowfr)} {q([r['abs_log2'] for r in lowfr], .5)}; >=0.3 n={len(hifr)} {q([r['abs_log2'] for r in hifr], .5)}")
out.append('TX worst 8 by |log2 ratio_rem| (negative GHGRP remaining shown as ratio<0):')
srt = sorted(tx, key=lambda r: -(r['abs_log2'] if r['abs_log2'] is not None else 99))
for r in srt[:8]:
    out.append(f"  {r['facility_id']} {r['ghgrp_name'][:32]:32} grade={r['grade']} ratio={r['ratio_rem']} cap_t={float(r['capacity_t']):.3g} "
               f"g_rem_st={r['g_rem_st_asof']} s_rem_st={r['s_rem_st']} rate={r['s_rate_lb_cy']} capratio={r['cap_ratio']:.3f} ann_ratio={r['ratio_ann']} "
               f"TXyrs={r['s_rem_yrs_primary']} GHGRPclose={r['est_closure_yr']}")
out.append(f"TX GHGRP capacity < GHGRP cumulative (negative remaining) in set: {sum(1 for r in tx if f(r['g_rem_st_asof']) is not None and f(r['g_rem_st_asof']) < 0)}")

ca = [r for r in rd(os.path.join(OUT, 'ca_joined.csv')) if r['grade'] in ('A', 'B') and r['is_open'] == 'Y' and r.get('s_rem_cy')]
out.append(f'\nCA A/B analysis set n={len(ca)}')
alr = [abs(math.log2(f(r['ratio_frac']))) if f(r['ratio_frac']) else None for r in ca]
sfr = [f(r['s_frac_rem']) for r in ca]
out.append(f"CA Spearman(|log2 ratio_frac|, SWIS frac remaining) = {spearman(alr, sfr)}")
age = [2026.9 - f(r['s_rem_date']) if f(r['s_rem_date']) else None for r in ca]
out.append(f"CA Spearman(|log2 ratio_frac|, age of SWIS remaining-capacity figure) = {spearman(alr, age)}")
sfr_bad = [r for r in ca if f(r['s_frac_rem']) is not None and f(r['s_frac_rem']) > 1]
out.append(f"CA SWIS remaining > max permitted capacity (frac>1): {len(sfr_bad)} {[r['facility_id'] for r in sfr_bad]}")
out.append('CA worst 8 by |log2 ratio_frac|:')
for r, a in sorted(zip(ca, alr), key=lambda t: -(t[1] or 0))[:8]:
    out.append(f"  {r['facility_id']} {r['ghgrp_name'][:32]:32} grade={r['grade']} ratio_frac={r['ratio_frac']} g_frac={r['g_frac_rem']} s_frac={r['s_frac_rem']} "
               f"s_rem_cy={r['s_rem_cy']} s_max_cy={r['s_max_permit_cy']} date={r['s_rem_date']} cap_t={float(r['capacity_t']):.3g} implied_rem_lb_cy={r['implied_rem_density_lb_cy']} implied_design_lb_cy={r['implied_design_density_lb_cy']}")
# FRS mismatch in CA grade-B joins
swis = {}
for r in rd(os.path.join(OUT, 'ca_swis_disposal_activities.csv')):
    if r['frs_id']:
        swis.setdefault(r['swis'], r['frs_id'])
b = [r for r in rd(os.path.join(OUT, 'ca_joined.csv')) if r['grade'] == 'B']
both = [r for r in b if gs[r['facility_id']]['frs_id'].strip() and swis.get(r['swis'].split('|')[0])]
out.append(f"\nCA grade-B joins where BOTH sides carry an FRS ID but they differ: {len(both)} of {len(b)} (FRS duplicates registry IDs per physical site)")
for r in both[:5]:
    out.append(f"  GHGRP {r['facility_id']} frs={gs[r['facility_id']]['frs_id']} vs SWIS {r['swis']} frs={swis.get(r['swis'].split('|')[0])} ({r['ghgrp_name'][:30]})")
# GHGRP closure-year sanity (all 1,125 handled in 01; here TX/CA)
cl = [f(g['est_closure_yr']) for g in gs.values() if g['is_open'] == 'Y']
out.append(f"\nTX+CA open GHGRP est. closure year: n={len([c for c in cl if c])} >2200: {sum(1 for c in cl if c and c > 2200)}; <2024: {sum(1 for c in cl if c and c < 2024)}")
# GHGRP capacity vs cumulative coherence for all TX/CA open sites
neg = [g for g in gs.values() if g['is_open'] == 'Y' and f(g['rem_full_t']) is not None and f(g['rem_full_t']) < 0]
out.append(f"TX+CA open GHGRP sites with capacity < cumulative disposal through 2023: {len(neg)}: " + '; '.join(f"{g['facility_id']} {g['facility_name'][:24]} cap={float(g['capacity_t']):.3g} cum={float(g['cum_total_t']):.3g}" for g in neg[:6]))
open(os.path.join(OUT, 'diagnostics.txt'), 'w', encoding='utf-8').write('\n'.join(out) + '\n')
print('\n'.join(out))
