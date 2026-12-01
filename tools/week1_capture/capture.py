#!/usr/bin/env python3
"""BD-000 / GATE-DATA-01: the day-1 `wget --warc` capture of the enumerated at-risk sources.

Reads `inventory.toml`, fetches each family with wget into its own WARC (T3 isolated sources into a separate
directory), and writes one ADR-VER-04 JSON line per wget step. Row-count pre-passes (Envirofacts COUNT, ArcGIS
returnCountOnly) are themselves captured, and the page lists are derived from the captured counts.

    python3 -I tools/week1_capture/capture.py [--run-id ID] [--only FAMILY ...]

Output: data/week1/<run-id>/{warc,warc-t3-isolated,urls,logs}/ and e2e.jsonl. Then run report.py and finalize.sh.
"""
import argparse
import datetime
import hashlib
import json
import os
import shlex
import subprocess
import sys
import time
import tomllib

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import warcread  # noqa: E402

ROOT = os.path.abspath(os.path.join(HERE, '..', '..'))


def sha256_file(path):
    h = hashlib.sha256()
    with open(path, 'rb') as f:
        for b in iter(lambda: f.read(1 << 20), b''):
            h.update(b)
    return h.hexdigest()


class Run:
    def __init__(self, inv, run_id, out):
        self.inv, self.run_id, self.out = inv, run_id, out
        for d in ('warc', 'warc-t3-isolated', 'urls', 'logs', 'tmp'):
            os.makedirs(os.path.join(out, d), exist_ok=True)
        self.log_path = os.path.join(out, 'e2e.jsonl')

    def rel(self, p):
        return os.path.relpath(p, ROOT)

    def step(self, fam, sub, urls, wait=None):
        """One wget invocation over `urls`, written to <family>-<sub>.warc.gz; logs an ADR-VER-04 line."""
        name = '%s-%s' % (fam['id'], sub)
        wdir = os.path.join(self.out, 'warc-t3-isolated' if fam.get('isolated') else 'warc')
        url_file = os.path.join(self.out, 'urls', name + '.txt')
        with open(url_file, 'w') as f:
            f.write('\n'.join(urls) + '\n')
        argv = ['wget', '--input-file=' + url_file, '--warc-file=' + os.path.join(wdir, name), '--warc-cdx',
                '--warc-header=fwaste-run-id: ' + self.run_id, '--warc-header=fwaste-family: ' + fam['id'],
                '--warc-header=fwaste-bead: BD-000 (GATE-DATA-01)', '--user-agent=' + self.inv['user_agent'],
                '--compression=none', '--tries=5', '--waitretry=15', '--timeout=180', '--no-verbose',
                '--delete-after', '--directory-prefix=' + os.path.join(self.out, 'tmp', name),
                '--output-file=' + os.path.join(self.out, 'logs', name + '.log')]
        if wait:
            argv += ['--wait=%s' % wait, '--random-wait']
        t0 = time.monotonic()
        rc = subprocess.run(argv, timeout=6 * 3600).returncode
        ms = int((time.monotonic() - t0) * 1000)
        warc = os.path.join(wdir, name + '.warc.gz')
        ok_warc = os.path.isfile(warc)
        line = {
            'log': 'ADR-VER-04', 'gate': 'GATE-DATA-01', 'bead': 'BD-000', 'run_id': self.run_id,
            'step': '%s/%s' % (fam['id'], sub),
            'command': ' '.join(shlex.quote(a) for a in argv).replace(ROOT + '/', ''),
            'exit_code': rc, 'urls': len(urls),
            'envelope_digest': 'sha256:' + sha256_file(warc) if ok_warc else None,
            'duration_ms': ms,
            'refusal_codes': [] if rc == 0 else ['wget-exit-%d' % rc],
            'next_actions': [] if rc == 0 else
            ['read %s for the failing URL; report.py lists it as a failed fetch with its alternate'
             % self.rel(os.path.join(self.out, 'logs', name + '.log'))],
        }
        with open(self.log_path, 'a') as f:
            f.write(json.dumps(line) + '\n')
        print('%-40s exit %d  %d urls  %.1fs' % (line['step'], rc, len(urls), ms / 1000), flush=True)
        return warc

    @staticmethod
    def json_bodies(warc):
        out = {}
        if not os.path.isfile(warc):
            return out
        for r in warcread.responses(warc):
            if r['status'] == 200 and r['body'] is not None:
                try:
                    out[r['url']] = json.loads(r['body'])
                except ValueError:
                    pass
        return out


def envirofacts(run, fam):
    base, page = fam['base'], int(fam['page_rows'])
    count_url = {t: '%s/%s/COUNT/JSON' % (base, t) for t in fam['tables']}
    check_urls = ['%s/%s/%s/COUNT/JSON' % (base, c['table'], c['where'].replace('=', '/')) for c in fam.get('plan_checks', [])]
    bodies = run.json_bodies(run.step(fam, 'counts', list(count_url.values()) + check_urls))
    pages = []
    for t, u in count_url.items():
        try:
            n = int(bodies[u][0]['TOTALQUERYRESULTS'])
        except (KeyError, IndexError, TypeError, ValueError):
            print('  no count for %s; fetching the first page only so the failure is recorded' % t, flush=True)
            n = 1
        for a in range(0, max(n, 1), page):
            pages.append('%s/%s/ROWS/%d:%d/JSON' % (base, t, a, a + page - 1))
    run.step(fam, 'rows', pages, wait=1)


def arcgis(run, fam):
    svc, page = fam['service'], int(fam['page_rows'])
    meta = {l: '%s/%d?f=json' % (svc, l) for l in fam['layers']}
    cnt = {l: '%s/%d/query?where=1%%3D1&returnCountOnly=true&f=json' % (svc, l) for l in fam['layers']}
    bodies = run.json_bodies(run.step(fam, 'counts', [svc + '?f=json'] + list(meta.values()) + list(cnt.values())
                                      + fam.get('pages', [])))
    urls = []
    for l in fam['layers']:
        oid = (bodies.get(meta[l]) or {}).get('objectIdField') or 'OBJECTID'
        n = (bodies.get(cnt[l]) or {}).get('count', 1)
        for o in range(0, max(int(n), 1), page):
            urls.append('%s/%d/query?where=1%%3D1&outFields=*&orderByFields=%s&resultOffset=%d&resultRecordCount=%d'
                        '&f=geojson' % (svc, l, oid, o, page))
    run.step(fam, 'features', urls)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--run-id')
    ap.add_argument('--only', nargs='*')
    a = ap.parse_args()
    with open(os.path.join(HERE, 'inventory.toml'), 'rb') as f:
        inv = tomllib.load(f)
    run_id = a.run_id or 'week1-' + datetime.datetime.now(datetime.UTC).strftime('%Y%m%dT%H%M%SZ')
    out = os.path.join(ROOT, 'data', 'week1', run_id)
    run = Run(inv, run_id, out)
    with open(os.path.join(out, 'inventory.sha256'), 'w') as f:
        f.write('%s  tools/week1_capture/inventory.toml\n' % sha256_file(os.path.join(HERE, 'inventory.toml')))
    print('run', run_id, '->', run.rel(out), flush=True)
    for fam in sorted(inv['family'], key=lambda x: x['order']):
        if a.only and fam['id'] not in a.only:
            continue
        kind = fam['kind']
        if kind == 'envirofacts':
            envirofacts(run, fam)
        elif kind == 'arcgis':
            arcgis(run, fam)
        else:
            run.step(fam, 'fetch', fam['urls'])
    print('done; next: python3 -I tools/week1_capture/report.py', run_id, flush=True)


if __name__ == '__main__':
    main()
