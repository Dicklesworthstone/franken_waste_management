"""P02 step 4: parse CalRecycle SWIS Site Activity export (tab-delimited, UTF-16LE, no BOM; fetched 2026-11-30).

Keeps Disposal-category activities. Native units retained: Remaining Capacity + 'Capacity UoM' + 'Remaining Capacity Date';
'Max Permit Capacity'; 'Cease Operation' (+ type Estimated/Actual). Writes OUT/ca_swis_disposal_activities.csv.
Usage: python -I 04_ca_swis.py SWIS_ACTIVITY_TXT OUT_DIR
"""
import csv, os, sys
from collections import Counter
from datetime import datetime

src, OUT = sys.argv[1], sys.argv[2]
t = open(src, 'rb').read().decode('utf-16-le')
L = [l for l in t.replace('\r\n', '\n').split('\n') if l.strip()]
h = L[0].split('\t')
rows = [dict(zip(h, l.split('\t'))) for l in L[1:]]
bad_width = sum(1 for l in L[1:] if len(l.split('\t')) != len(h))


def fnum(s):
    try:
        return float(str(s).replace(',', ''))
    except ValueError:
        return None


def fyear(s):
    s = (s or '').strip()
    for fmt in ('%m/%d/%Y', '%m/%d/%Y %I:%M:%S %p', '%Y-%m-%d'):
        try:
            d = datetime.strptime(s, fmt)
            return round(d.year + (d.timetuple().tm_yday - 0.5) / 365.25, 3)
        except ValueError:
            pass
    return None


out = []
for r in rows:
    if r['Activity Category'] != 'Disposal':
        continue
    out.append({
        'swis': r['SWIS Number'], 'site_name': r['Site Name'], 'activity': r['Activity'],
        'act_status': r['Activity Operational Status'], 'classification': r['Activity Classification'],
        'wdr_class': r['WDR Landfill class'], 'rem_cap': fnum(r['Remaining Capacity']),
        'rem_cap_date': r['Remaining Capacity Date'], 'rem_cap_date_yr': fyear(r['Remaining Capacity Date']),
        'max_permit_cap': fnum(r['Max Permit Capacity']), 'cap_uom': r['Capacity UoM'],
        'max_tpd': fnum(r['Max Permitted Throughput']), 'tp_uom': r['Throughput UoM'],
        'cease_date': r['Cease Operation'], 'cease_yr': fyear(r['Cease Operation']), 'cease_type': r['Cease Operation Type'],
        'disposal_acres': fnum(r['Disposal Acreage']), 'frs_id': r['EPA Federal RegistryID'].strip(),
        'lat': fnum(r['Latitude']), 'lon': fnum(r['Longitude']), 'county': r['County'],
        'operator_agency': r['Reporting Agency Legal Name'],
    })
os.makedirs(OUT, exist_ok=True)
with open(os.path.join(OUT, 'ca_swis_disposal_activities.csv'), 'w', newline='', encoding='utf-8') as fo:
    w = csv.DictWriter(fo, fieldnames=list(out[0].keys()))
    w.writeheader()
    w.writerows(out)
act = [r for r in out if r['act_status'] in ('Active', 'Inactive', 'Closing')]
print('rows', len(rows), 'bad width', bad_width, 'disposal activities', len(out), 'active/inactive/closing', len(act))
print('active w/ rem_cap', sum(1 for r in act if r['rem_cap'] is not None), 'w/ FRS', sum(1 for r in act if r['frs_id']))
print('UoM among active with rem_cap', Counter(r['cap_uom'] for r in act if r['rem_cap'] is not None).most_common())
print('rem_cap_date year dist (active)', sorted(Counter(int(r['rem_cap_date_yr']) for r in act if r['rem_cap_date_yr']).items()))
print('classification (active)', Counter(r['classification'] for r in act).most_common(8))
