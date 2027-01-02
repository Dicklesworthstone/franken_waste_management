#!/usr/bin/env python3
"""BD-000 / GATE-DATA-01: the capture report, computed from the WARC bytes only (never by re-fetching).

    python3 -I tools/week1_capture/report.py <run-id> [--bundle evidence/bootstrap/BD-000]

For every inventory family it compares what the WARCs hold with what the inventory and the captured row counts
say should be there:
- Envirofacts tables: the server's COUNT, rows received across pages, distinct rows, failed pages, and the counts
  the plan states (checked against the captured rows themselves);
- ArcGIS layers: the server's count against features received;
- files and pages: HTTP status, bytes, SHA-256 and served file name.
A URL whose capture is missing, non-200 or empty is a failed fetch, never zero rows (INV-TWIN-8). Each failure names
the family's authorized alternate. Writes report.json and report.md into the bundle directory.
"""
import argparse
import collections
import datetime
import hashlib
import json
import os
import re
import sys
import tomllib
import zlib

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import warcread  # noqa: E402

ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))


class InvalidArchive(ValueError):
    """Name the archive in the refusal without logging any raw response data."""


def checked_responses(path):
    seen = False
    try:
        for response in warcread.responses(path):
            stamp = datetime.datetime.strptime(response['date'], '%Y-%m-%dT%H:%M:%SZ')
            if not response['url'] or stamp.isoformat() + 'Z' != response['date']:
                raise ValueError('missing response identity')
            seen = True
            yield response
    except (EOFError, OSError, ValueError, zlib.error) as exc:
        raise InvalidArchive(os.path.basename(path)) from exc
    if not seen:
        raise InvalidArchive(os.path.basename(path))


def load_run(run_dir, capture_root=ROOT):
    """url -> last response (wget retries append; the last attempt is the capture), plus attempt counts."""
    by_url, attempts, warcs = {}, collections.Counter(), []
    for sub in ('warc', 'warc-t3-isolated'):
        d = os.path.join(run_dir, sub)
        if not os.path.isdir(d):
            continue
        for name in sorted(os.listdir(d)):
            if not name.endswith('.warc.gz'):
                continue
            path = os.path.join(d, name)
            warcs.append(path)
            for r in checked_responses(path):
                r['warc'] = os.path.relpath(path, capture_root)
                attempts[r['url']] += 1
                by_url[r['url']] = r
    if not warcs:
        raise InvalidArchive('the requested WARC directories')
    return by_url, attempts, warcs


def fetched(r):
    return r is not None and r['status'] == 200 and r['bytes'] > 0


def follow(url, by_url, limit=10):
    """The final response for `url`, following 3xx Location headers through responses the WARC holds."""
    import urllib.parse
    chain, r = [url], by_url.get(url)
    while r is not None and 300 <= r['status'] < 400 and r['headers'].get('location') and len(chain) <= limit:
        nxt = urllib.parse.urljoin(chain[-1], r['headers']['location'])
        chain.append(nxt)
        r = by_url.get(nxt)
    return r, chain


FILE_SUFFIXES = ('.zip', '.xlsx', '.xls', '.pdf', '.csv')


def expects_file(url):
    import urllib.parse
    u = urllib.parse.urlsplit(url)
    return (u.path.lower().endswith(FILE_SUFFIXES) or u.path.endswith('/data') or u.path.endswith('/download')
            or 'Exports' in u.path)


def file_row(url, by_url, attempts):
    r, chain = follow(url, by_url)
    disp = (r or {}).get('headers', {}).get('content-disposition', '')
    m = re.search(r'filename\*?=(?:UTF-8\'\')?"?([^";]+)', disp)
    ctype = (r and r['headers'].get('content-type')) or ''
    # A download that comes back as an HTML page (a consent interstitial, a portal error served with 200) is a
    # failed fetch, not a file.
    html_for_file = expects_file(url) and ctype.lower().startswith('text/html')
    return {
        'url': url,
        'ok': fetched(r) and not html_for_file,
        'html_where_a_file_was_expected': html_for_file,
        'status': r and r['status'],
        'bytes': r and r['bytes'],
        'sha256': r and r['sha256'],
        'served_name': m.group(1) if m else None,
        'content_type': r and r['headers'].get('content-type'),
        'last_modified': r and r['headers'].get('last-modified'),
        'captured_at': r and r['date'],
        'attempts': attempts[url],
        'redirects': chain[1:],
        'warc': r and r['warc'],
    }


def json_of(r):
    if not fetched(r) or r['body'] is None:
        return None
    try:
        return json.loads(r['body'])
    except ValueError:
        return None


def complete_pages(lengths, count, page, url):
    """Match capture.py's exact offsets and sizes, including its one empty page for zero."""
    if type(count) is not int or count < 0 or len(lengths) != max(1, (count + page - 1) // page):
        return False
    return all(lengths.get(url(start)) == min(page, count - start)
               for start in range(0, max(count, 1), page))


def envirofacts_count(data):
    if not isinstance(data, list) or len(data) != 1 or not isinstance(data[0], dict):
        return None
    value = str(data[0].get('TOTALQUERYRESULTS'))
    return int(value) if re.fullmatch('[0-9]{1,18}', value) else None


def envirofacts(fam, by_url, attempts):
    base, page = fam['base'], int(fam['page_rows'])
    tables, failures = [], []
    rows_by_table = {}
    for t in fam['tables']:
        cu = '%s/%s/COUNT/JSON' % (base, t)
        cj = json_of(by_url.get(cu))
        count = envirofacts_count(cj)
        prefix = '%s/%s/ROWS/' % (base, t)
        page_urls = sorted(u for u in by_url if u.startswith(prefix))
        lengths = {}
        received, first_page, bad_pages, rows, cross = 0, {}, [], [], 0
        for u in page_urls:
            body = json_of(by_url[u])
            if not isinstance(body, list):
                bad_pages.append({'url': u, 'status': by_url[u]['status'], 'bytes': by_url[u]['bytes']})
                continue
            received += len(body)
            lengths[u] = len(body)
            for row in body:
                d = hashlib.sha256(json.dumps(row, sort_keys=True).encode()).digest()
                if first_page.setdefault(d, u) != u:
                    cross += 1
            if any(c['table'] == t for c in fam.get('plan_checks', [])):
                rows.extend(body)
        coverage = complete_pages(lengths, count, page, lambda start: f'{prefix}{start}:{start+page-1}/JSON')
        # Paging integrity, not uniqueness: some tables hold identical rows (no key column), so a duplicate inside
        # one page is the source's. A row seen on two pages means overlapping pages, which hides a missed row.
        complete = (count is not None and not bad_pages and received == count and cross == 0
                    and coverage)
        tables.append({
            'table': t, 'server_count': count, 'rows_received': received, 'distinct_rows': len(first_page),
            'source_duplicate_rows': received - len(first_page) - cross, 'cross_page_duplicates': cross,
            'pages': len(page_urls), 'failed_pages': bad_pages, 'complete': complete,
        })
        rows_by_table[t] = rows
        if not complete:
            failures.append({'what': 'table %s' % t, 'why': 'count %s, received %d, rows on two pages %d, failed '
                             'pages %d, exact page coverage %s' % (count, received, cross, len(bad_pages), coverage)})
    checks = []
    for c in fam.get('plan_checks', []):
        k, v = c['where'].split('=')
        captured = sum(1 for row in rows_by_table.get(c['table'], []) if str(row.get(k)) == v)
        su = '%s/%s/%s/%s/COUNT/JSON' % (base, c['table'], k, v)
        sj = json_of(by_url.get(su))
        server = envirofacts_count(sj)
        checks.append({'check': '%s where %s' % (c['table'], c['where']), 'plan_states': c['rows'],
                       'source': c['source'], 'server_count': server, 'captured_rows': captured,
                       'agrees': captured == c['rows']})
    return {'tables': tables, 'plan_checks': checks}, failures


def arcgis(fam, by_url, attempts):
    svc = fam['service']
    page = fam['page_rows']
    layers, failures = [], []
    for l in fam['layers']:
        cj = json_of(by_url.get('%s/%d/query?where=1%%3D1&returnCountOnly=true&f=json' % (svc, l)))
        count = cj.get('count') if isinstance(cj, dict) else None
        meta = json_of(by_url.get('%s/%d?f=json' % (svc, l)))
        if not isinstance(meta, dict):
            meta = {}
        prefix = '%s/%d/query?where=1%%3D1&outFields=*' % (svc, l)
        feats, ids, bad, lengths = 0, set(), [], {}
        oid = meta.get('objectIdField') or 'OBJECTID'
        if not isinstance(oid, str):
            bad.append('%s/%d?f=json' % (svc, l))
            oid = 'OBJECTID'
        for u in (u for u in by_url if u.startswith(prefix)):
            body = json_of(by_url[u])
            if not isinstance(body, dict) or not isinstance(body.get('features'), list):
                bad.append(u)
                continue
            lengths[u] = len(body['features'])
            for f in body['features']:
                feats += 1
                if not isinstance(f, dict):
                    continue
                props = f.get('properties')
                key = props.get(oid, f.get('id')) if isinstance(props, dict) else f.get('id')
                if type(key) is int or (isinstance(key, str) and key and key == key.strip()):
                    ids.add(str(key))
        coverage = complete_pages(lengths, count, page, lambda start:
                                  f'{prefix}&orderByFields={oid}&resultOffset={start}&resultRecordCount={page}&f=geojson')
        complete = coverage and not bad and feats == count and len(ids) == count
        check = next((c for c in fam.get('plan_checks', []) if c['layer'] == l), None)
        layers.append({'layer': l, 'name': meta.get('name'), 'server_count': count, 'features': feats,
                       'distinct_ids': len(ids), 'failed_pages': bad, 'complete': complete,
                       'plan_states': check and check['rows'], 'plan_source': check and check['source']})
        if not complete:
            failures.append({'what': 'layer %d %s' % (l, meta.get('name')), 'why': 'count %s, features %d, failed '
                             'pages %d, exact page coverage %s' % (count, feats, len(bad), coverage)})
    return {'layers': layers}, failures


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('run_id')
    ap.add_argument('--bundle', default=os.path.join(ROOT, 'evidence', 'bootstrap', 'BD-000'))
    ap.add_argument('--capture-root', default=ROOT,
                    help='root containing retained data/week1 (read only, never written into the report)')
    a = ap.parse_args()
    if not re.fullmatch(r'[A-Za-z0-9][A-Za-z0-9_.-]*', a.run_id):
        ap.error('run_id must name one capture directory under data/week1')
    run_dir = os.path.join(a.capture_root, 'data', 'week1', a.run_id)
    with open(os.path.join(HERE, 'inventory.toml'), 'rb') as f:
        inv = tomllib.load(f)
    try:
        by_url, attempts, warcs = load_run(run_dir, a.capture_root)
    except InvalidArchive as exc:
        print(json.dumps({
            'refusals': [{'code': 'FWASTE-REF-531', 'why': f'Incomplete or invalid capture in {exc}'}],
            'next_actions': [{'kind': 'human', 'argv': [],
                              'why': 'Restore the original archive and verify its digest before retrying.'}],
        }))
        return 8
    families, gate_ok = [], True
    for fam in sorted(inv['family'], key=lambda x: x['order']):
        detail, failures = {}, []
        if fam['kind'] == 'envirofacts':
            detail, failures = envirofacts(fam, by_url, attempts)
        elif fam['kind'] == 'arcgis':
            detail, failures = arcgis(fam, by_url, attempts)
            detail['pages'] = [file_row(u, by_url, attempts) for u in fam.get('pages', [])]
        else:
            rows = [file_row(u, by_url, attempts) for u in fam['urls']]
            detail = {'files': rows}
            failures = [{'what': r['url'], 'why': 'status %s, %s bytes, %s%s (a failed fetch, never zero rows)'
                         % (r['status'], r['bytes'], r['content_type'],
                            '; an HTML page where a file was expected' if r['html_where_a_file_was_expected'] else '')}
                        for r in rows if not r['ok']]
        complete = not failures
        if fam.get('in_gate') and not complete:
            gate_ok = False
        families.append({'order': fam['order'], 'id': fam['id'], 'tier': fam['tier'], 'in_gate': fam['in_gate'],
                         'isolated': fam.get('isolated', False), 'title': fam['title'], 'complete': complete,
                         'failures': failures, 'alternate': fam['alternate'], 'at_risk': fam['at_risk'],
                         'not_captured': fam.get('not_captured'), **detail})
    dates = sorted(r['date'] for r in by_url.values() if r['date'])
    report = {
        'report': 'GATE-DATA-01 capture report (BD-000)', 'run_id': a.run_id,
        'verified_from': 'WARC bytes only; no re-fetch',
        'warcs': [os.path.relpath(w, a.capture_root) for w in warcs], 'responses': len(by_url),
        'first_capture': dates[0] if dates else None, 'last_capture': dates[-1] if dates else None,
        'deadline': inv['deadline'],
        'within_deadline': bool(dates) and dates[-1][:10] <= inv['deadline'],
        'gate_families_complete': gate_ok, 'families': families,
    }
    os.makedirs(a.bundle, exist_ok=True)
    with open(os.path.join(a.bundle, 'report.json'), 'w') as f:
        json.dump(report, f, indent=1)
    with open(os.path.join(a.bundle, 'report.md'), 'w') as f:
        f.write(markdown(report))
    print(json.dumps({k: report[k] for k in ('run_id', 'responses', 'first_capture', 'last_capture',
                                             'within_deadline', 'gate_families_complete')}))
    for fam in families:
        print('%-22s %-9s %s' % (fam['id'], 'complete' if fam['complete'] else 'INCOMPLETE',
                                 '; '.join(x['what'] for x in fam['failures'])[:150]))
    return 0 if gate_ok and report['within_deadline'] else 1


def markdown(rep):
    out = ['# GATE-DATA-01 capture report (BD-000)', '',
           '- Run: `%s`; %d captured responses, %s to %s (deadline %s: %s).' % (
               rep['run_id'], rep['responses'], rep['first_capture'], rep['last_capture'], rep['deadline'],
               'met' if rep['within_deadline'] else 'MISSED'),
           '- Verified from the WARC bytes only; nothing was re-fetched.',
           '- Families in the gate list complete: **%s**.' % ('yes' if rep['gate_families_complete'] else 'NO'), '']
    for fam in rep['families']:
        out += ['## %d. %s (`%s`, %s%s%s)' % (fam['order'], fam['title'], fam['id'], fam['tier'],
                                              ', isolated' if fam['isolated'] else '',
                                              ', in the gate list' if fam['in_gate'] else ''), '',
                '- Status: **%s**. At risk: %s. Alternate: %s.' % (
                    'complete' if fam['complete'] else 'INCOMPLETE', fam['at_risk'], fam['alternate'])]
        if fam.get('not_captured'):
            out.append('- Not captured: %s.' % fam['not_captured'])
        for x in fam['failures']:
            out.append('- FAILED: %s: %s. Use the alternate above.' % (x['what'], x['why']))
        if 'tables' in fam:
            out += ['', '| Table | Server count | Rows received | Identical rows in source | Rows on two pages | Pages | Complete |',
                    '|---|---|---|---|---|---|---|']
            out += ['| `%s` | %s | %d | %d | %d | %d | %s |' % (
                        t['table'], t['server_count'], t['rows_received'], t['source_duplicate_rows'],
                        t['cross_page_duplicates'], t['pages'], 'yes' if t['complete'] else 'NO')
                    for t in fam['tables']]
            out += ['', '| Plan check | Plan states | Server count | Captured rows | Agrees |', '|---|---|---|---|---|']
            out += ['| %s (%s) | %d | %s | %d | %s |' % (c['check'], c['source'], c['plan_states'], c['server_count'],
                                                        c['captured_rows'], 'yes' if c['agrees'] else 'NO')
                    for c in fam['plan_checks']]
        if 'layers' in fam:
            out += ['', '| Layer | Server count | Features | Distinct ids | Plan states | Complete |', '|---|---|---|---|---|---|']
            out += ['| %d %s | %s | %d | %d | %s | %s |' % (l['layer'], l['name'], l['server_count'], l['features'],
                                                           l['distinct_ids'], l['plan_states'] or '',
                                                           'yes' if l['complete'] else 'NO') for l in fam['layers']]
        files = fam.get('files') or fam.get('pages') or []
        if files:
            out += ['', '| URL | Status | Bytes | SHA-256 (first 16) | Served name |', '|---|---|---|---|---|']
            out += ['| %s | %s | %s | %s | %s |' % (r['url'], r['status'], r['bytes'], (r['sha256'] or '')[:16],
                                                   r['served_name'] or '') for r in files]
        out.append('')
    return '\n'.join(out)


if __name__ == '__main__':
    sys.exit(main())
