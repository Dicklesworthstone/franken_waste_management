"""P02 step 2: FRS registry_id -> program IDs for TX GHGRP HH facilities (Envirofacts frs_program_facility).

Saves raw JSON per registry_id under DATA/frs/, writes OUT/frs_tx_programs.csv
(facility_id, frs_id, pgm_sys_acrnm, pgm_sys_id, primary_name).
Usage: python -I 02_frs_tx.py DATA_DIR OUT_DIR
"""
import csv, json, os, sys, time, urllib.request

DATA, OUT = sys.argv[1], sys.argv[2]
FD = os.path.join(DATA, 'frs')
os.makedirs(FD, exist_ok=True)
with open(os.path.join(OUT, 'ghgrp_sites_TX_CA.csv'), encoding='utf-8', newline='') as f:
    sites = [r for r in csv.DictReader(f) if r['state'] == 'TX']
out, errs = [], []
for s in sites:
    rid = s['frs_id'].strip()
    if not rid.isdigit():
        errs.append((s['facility_id'], 'no frs_id'))
        continue
    p = os.path.join(FD, f'{rid}.json')
    if not os.path.exists(p):
        url = f'https://data.epa.gov/efservice/frs_program_facility/registry_id/{rid}/JSON'
        try:
            with urllib.request.urlopen(urllib.request.Request(url, headers={'User-Agent': 'research-client'}), timeout=25) as r:
                b = r.read()
            with open(p, 'wb') as fo:
                fo.write(b)
        except Exception as e:  # report, continue
            errs.append((s['facility_id'], repr(e)))
            continue
        time.sleep(0.2)
    try:
        js = json.load(open(p, encoding='utf-8'))
    except Exception as e:
        errs.append((s['facility_id'], 'bad json ' + repr(e)))
        continue
    for row in js:
        out.append({'facility_id': s['facility_id'], 'frs_id': rid, 'pgm_sys_acrnm': row.get('pgm_sys_acrnm'),
                    'pgm_sys_id': row.get('pgm_sys_id'), 'primary_name': row.get('primary_name')})
with open(os.path.join(OUT, 'frs_tx_programs.csv'), 'w', newline='', encoding='utf-8') as fo:
    w = csv.DictWriter(fo, fieldnames=['facility_id', 'frs_id', 'pgm_sys_acrnm', 'pgm_sys_id', 'primary_name'])
    w.writeheader()
    w.writerows(out)
from collections import Counter
print('rows', len(out), 'errors', errs[:10], len(errs))
print(Counter(r['pgm_sys_acrnm'] for r in out).most_common(25))
