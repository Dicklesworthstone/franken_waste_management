"""P02 step 7: (a) GHGRP HH RY2023 coverage by state-capacity-publication class (rescission exposure);
(b) CA owner/operator agreement: GHGRP parent_company vs SWIS Owner Name / Operator Name (organisation names only;
contact-person columns are never read into outputs).
State classes from R3 §3 / E207: PUB = per-landfill remaining capacity published; NONE = R3 found none; UNK = not
checked or lead only.
Usage: python -I 07_coverage_owner.py DATA_DIR OUT_DIR
"""
import csv, glob, os, re, sys
from collections import Counter, defaultdict

DATA, OUT = sys.argv[1], sys.argv[2]
PUB = {'CA', 'TX', 'MI', 'OH', 'IL', 'NC', 'GA', 'VA', 'MD', 'WI', 'FL', 'NY'}
NONE = {'PA', 'WA', 'OR', 'IN'}


def rd(p):
    with open(p, encoding='utf-8', newline='') as f:
        return list(csv.DictReader(f))


def fnum(s):
    try:
        return float(s)
    except (TypeError, ValueError):
        return None


G = os.path.join(DATA, 'ghgrp')
info = {r['facility_id']: r for r in rd(os.path.join(G, 'hh_landfill_info_2023.csv'))}
state = {}
parent = {}
for p in sorted(glob.glob(os.path.join(G, 'pdf_all_2023_*.csv'))):
    for r in rd(p):
        state[r['facility_id']] = r['state']
        parent[r['facility_id']] = r['parent_company']
ann23 = {}
for r in rd(os.path.join(G, 'hh_ann_waste_disposal_qty_2023.csv')):
    if r['waste_disp_reporting_year'].strip() and int(float(r['waste_disp_reporting_year'])) == 2023:
        ann23.setdefault(r['facility_id'], fnum(r['total_waste_disposal_qty_ry']) or 0.0)
agg = defaultdict(lambda: [0, 0, 0.0])
missing_state = 0
for fid, i in info.items():
    s = state.get(fid)
    if s is None:
        missing_state += 1
        continue
    cls = 'PUB' if s in PUB else ('NONE' if s in NONE else 'UNK')
    agg[cls][0] += 1
    if i['is_landfill_open'] == 'Y':
        agg[cls][1] += 1
    agg[cls][2] += ann23.get(fid, 0.0)
tot = sum(v[2] for v in agg.values())
lines = [f'HH RY2023 facilities: {len(info)}; state not found in pub_dim_facility 2023: {missing_state}',
         'class: facilities / open / 2023 disposal Mt / share of HH 2023 disposal']
for c in ('PUB', 'NONE', 'UNK'):
    v = agg[c]
    lines.append(f'  {c}: {v[0]} / {v[1]} / {v[2] / 1e6:.1f} / {v[2] / tot:.3f}')
by_state = Counter()
for fid in info:
    if state.get(fid) and state[fid] not in PUB:
        by_state[state[fid]] += ann23.get(fid, 0.0)
lines.append('top non-PUB states by HH 2023 disposal (Mt): ' + ', '.join(f'{s} {v / 1e6:.1f}' for s, v in by_state.most_common(12)))
mc = Counter()
for fid, i in info.items():
    mc['scales' if i['scales_present'] == 'Y' else 'no_scales'] += 1
lines.append(f'scales_present flag (all HH): {dict(mc)}')


# (b) CA owner/operator agreement
def brand(s):
    u = (s or '').upper()
    # public first: 'SOLID WASTE MANAGEMENT' in agency names must not match WM
    if re.search(r'COUNTY|CITY|DISTRICT|AUTHORITY|AGENCY|DEPARTMENT|UNITED STATES|U\.S\.|\bUS\b|STATE OF|ARMY|NAVY|MARINE|AIR FORCE|JPA|JOINT POWERS|SANITATION|\bOC WASTE', u) and 'WASTE CONNECTIONS US' not in u:
        return 'PUBLIC'
    if re.search(r'WASTE MANAGEMENT|USA WASTE|\bWM\b|WMI\b', u):
        return 'WM'
    if re.search(r'REPUBLIC|BROWNING|\bBFI\b|ALLIED WASTE', u):
        return 'REPUBLIC'
    if 'WASTE CONNECTIONS' in u:
        return 'WCN'
    if re.search(r'\bGFL\b', u):
        return 'GFL'
    return 'OTHER:' + re.sub(r'\s*\(\d+%\)', '', u)[:30]


def load(fn, col):
    t = open(os.path.join(DATA, 'ca', fn), 'rb').read().decode('utf-16-le')
    L = [l for l in t.replace('\r\n', '\n').split('\n') if l.strip()]
    h = L[0].split('\t')
    d = defaultdict(set)
    for l in L[1:]:
        r = dict(zip(h, l.split('\t')))
        if r.get('Is Archived') == 'No':
            d[r['SWIS Number']].add(r[col].strip())
    return d


own = load('swis_owners.txt', 'Owner Name')
opr = load('swis_operators.txt', 'Operator Name')
ca = [r for r in rd(os.path.join(OUT, 'ca_joined.csv')) if r['grade'] in ('A', 'B') and r['is_open'] == 'Y']
res = Counter()
rows = []
for r in ca:
    sw = r['swis'].split('|')[0]
    gp = [x.strip() for x in parent.get(r['facility_id'], '').split(';') if x.strip()]
    gb = {brand(x) for x in gp}
    ob = {brand(x) for x in own.get(sw, set())}
    pb = {brand(x) for x in opr.get(sw, set())}
    agree_own = bool(gb & ob)
    agree_opr = bool(gb & pb)
    res['n'] += 1
    res['agree_owner'] += agree_own
    res['agree_operator'] += agree_opr
    res['agree_either'] += (agree_own or agree_opr)
    res['owner!=operator_brand_in_SWIS'] += (bool(ob) and bool(pb) and not (ob & pb))
    rows.append({'facility_id': r['facility_id'], 'swis': sw, 'ghgrp_parent': ';'.join(gp), 'ghgrp_brand': '|'.join(sorted(gb)),
                 'swis_owner_brand': '|'.join(sorted(ob)), 'swis_operator_brand': '|'.join(sorted(pb)),
                 'agree_owner': agree_own, 'agree_operator': agree_opr})
with open(os.path.join(OUT, 'ca_owner_operator_check.csv'), 'w', newline='', encoding='utf-8') as fo:
    w = csv.DictWriter(fo, fieldnames=list(rows[0].keys()))
    w.writeheader()
    w.writerows(rows)
lines.append(f'CA A/B open joined owner/operator brand agreement: {dict(res)}')
dis = [x for x in rows if not (x['agree_owner'] or x['agree_operator'])]
lines.append('CA disagreements (GHGRP brand vs SWIS owner/operator brand): ' + '; '.join(
    f"{x['facility_id']} G={x['ghgrp_brand']} own={x['swis_owner_brand']} op={x['swis_operator_brand']}" for x in dis[:10]))
open(os.path.join(OUT, 'coverage_owner.txt'), 'w', encoding='utf-8').write('\n'.join(lines) + '\n')
print('\n'.join(lines))
