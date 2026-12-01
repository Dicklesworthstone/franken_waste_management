"""P02 step 3: parse TCEQ AS-187/25 per-landfill tables (FY2024: 2023-09-01..2024-08-31) from `pdftotext -layout`.

Columns (AS-187 key, p.37): 2024 Tons (tons disposed, short tons), Rem Yds (remaining capacity, cy),
Rate (reported compaction, lb/cy), Rem Tons (= Rem Yds x Rate / 2000, short tons), Rem Yrs (operator estimate).
Also joins the TCEQ weekly facility list (permit 'Additional ID' -> RN, 2-dp lat/long).
Usage: python -I 03_tx_as187.py AS187_TXT LIST_CSV OUT_DIR
"""
import csv, os, re, sys

txt, lst, OUT = sys.argv[1], sys.argv[2], sys.argv[3]
lines = open(txt, encoding='utf-8', errors='replace').read().splitlines()
start = next(i for i, l in enumerate(lines) if 'Facility Data for MSW Landfills' in l)
end = next((i for i, l in enumerate(lines) if i > start and 'represent the MSW processing' in l), len(lines))
TAIL = re.compile(r'\s(\S+)\s+([\d,]+)\s+([\d,]+)\s+([\d,]+)\s+([\d,]+)\s+([\d.,]+|NA|<\d+)\s*$')
HEAD = re.compile(r'^\s*(\d{1,2})\s+(\S+)\s+(.*)$')

def num(s):
    s = s.replace(',', '').replace('<1', '0.5')
    try:
        return float(s)
    except ValueError:
        return None

rows, fails = [], []
for l in lines[start:end]:
    h = HEAD.match(l)
    if not h or 'COG' in l[:6]:
        continue
    t = TAIL.search(l)
    if not t:
        if re.search(r'\d', l[20:]):
            fails.append(l.strip())
        continue
    head = l[:t.start()]
    hm = HEAD.match(head)
    rest = re.split(r'\s{2,}', hm.group(3).strip())
    name = rest[0] if rest else ''
    county = rest[-1] if len(rest) > 1 else ''
    tons, ryd, rate, rton, ryr = (num(t.group(k)) for k in range(2, 7))
    rows.append({'cog': hm.group(1), 'permit': hm.group(2).upper(), 'site_name': name, 'county': county,
                 'type': t.group(1), 'tons_fy2024_st': tons, 'rem_cy': ryd, 'rate_lb_cy': rate,
                 'rem_tons_st': rton, 'rem_yrs': ryr,
                 'check_remtons': round(ryd * rate / 2000 - rton, 0) if None not in (ryd, rate, rton) else ''})

# facility list (permit -> RN, lat/long)
with open(lst, encoding='utf-8', newline='') as f:
    rdr = list(csv.reader(f))
hdr = rdr[0]
ix = {k: hdr.index(k) for k in ('Program', 'Site Name', 'Additional ID', 'Physical Type', 'Legal Status',
                                  'Physical Site Status', 'RN', 'County', 'Latitude', 'Longitude')}
plist = {}
for r in rdr[1:]:
    pid = str(r[ix['Additional ID']]).strip().upper()
    if pid.endswith('.0'):
        pid = pid[:-2]
    plist.setdefault(pid, []).append({k: r[v] for k, v in ix.items()})
base = {}
for pid, v in plist.items():
    b = re.sub(r'[A-Z]+$', '', pid)
    base.setdefault(b, []).extend(v)
for r in rows:
    m = plist.get(r['permit'], [])
    r['list_match'] = 'exact' if m else ''
    if not m:   # amendment letter differs (e.g. 1417C vs 1417B): same base permit number, still a TX-internal key
        m = base.get(re.sub(r'[A-Z]+$', '', r['permit']), [])
        r['list_match'] = 'base_permit' if m else 'none'
    r['rn'] = '|'.join(sorted({x['RN'] for x in m}))
    r['list_lat'] = m[0]['Latitude'] if m else ''
    r['list_lon'] = m[0]['Longitude'] if m else ''
    r['list_status'] = m[0]['Physical Site Status'] if m else ''
    r['list_name'] = m[0]['Site Name'] if m else ''

os.makedirs(OUT, exist_ok=True)
cols = list(rows[0].keys())
with open(os.path.join(OUT, 'tx_as187_fy2024_landfills.csv'), 'w', newline='', encoding='utf-8') as fo:
    w = csv.DictWriter(fo, fieldnames=cols)
    w.writeheader()
    w.writerows(rows)
print('parsed rows', len(rows), 'unparsed numeric lines', len(fails))
for x in fails[:15]:
    print('  FAIL:', x)
bad = [r for r in rows if r['check_remtons'] not in ('', 0.0) and abs(r['check_remtons']) > 2]
print('rows where RemTons != RemYds*Rate/2000 (|diff|>2 t):', len(bad), [(b['permit'], b['check_remtons']) for b in bad[:8]])
print('rows with RN found:', sum(1 for r in rows if r['rn']), '; types:',
      sorted({r['type'] for r in rows}))
print('sum tons', sum(r['tons_fy2024_st'] or 0 for r in rows), 'sum rem tons', sum(r['rem_tons_st'] or 0 for r in rows),
      'sum rem cy', sum(r['rem_cy'] or 0 for r in rows))
