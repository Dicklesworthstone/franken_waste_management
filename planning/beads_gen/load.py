"""Load spec.json into br: epics (work packages), task beads, milestone beads, blocking dependencies."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__)) + '/'
PROJ = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))
try:
    spec = json.loads(Path(HERE, 'spec.json').read_text(encoding='utf-8'))
    idmap = json.loads(Path(HERE, 'idmap.json').read_text(encoding='utf-8')) if Path(HERE, 'idmap.json').exists() else {}
    cache = Path(HERE, 'deps_done.json')
    done = set(map(tuple, json.loads(cache.read_text(encoding='utf-8')))) if cache.exists() else set()
except json.JSONDecodeError as exc:
    sys.exit(f'Invalid generated Beads data at line {exc.lineno}, column {exc.colno}')
fails = []


def br(*args):
    p = subprocess.run(['br', *args], cwd=PROJ, capture_output=True, text=True, timeout=90)
    if p.returncode != 0:
        if args[0] == 'create':
            sys.exit('br create failed. Check the external reference before retrying. ' + p.stderr.strip()[-300:])
        fails.append((args[:3], p.stderr.strip()[-300:]))
        return None
    result = p.stdout.strip()
    if args[0] == 'create' and (not re.fullmatch(r'[a-zA-Z0-9]+-[a-zA-Z0-9]+(?:\.\d+)*', result)
                                or result in idmap.values()):
        sys.exit('br create returned an invalid or repeated ID. Reconcile the external reference before retrying.')
    return result


def save():
    Path(HERE, 'idmap.json').write_text(json.dumps(idmap, indent=1), encoding='utf-8')


PRI_MS = {'Week 1': 0, 'M0': 1, 'M1': 1, 'M1.5': 2, 'M2': 2, 'M3': 3, 'M4': 3}
kids_of = {e['id']: [b for b in spec['beads'] if e['id'] in b['wps']] for e in spec['epics']}

# 1. epics
for e in spec['epics']:
    if e['id'] in idmap:
        continue
    kids = kids_of[e['id']]
    pri = min([k['priority'] for k in kids] or [2])
    out = br('create', e['title'], '-t', 'epic', '-p', str(pri), '--description-file', HERE + 'desc/%s.md' % e['id'],
             '--external-ref', e['id'], '-l', 'work-package,' + e['id'].lower(), '--silent')
    if out:
        idmap[e['id']] = out
        save()

# 2. task beads
for b in spec['beads']:
    if b['id'] in idmap:
        continue
    wp = b['wps'][0]
    est = b.get('est')  # one estimate for loader and sync: gen.py splits each §56.1a total exactly
    args = ['create', b['title'], '-t', 'task', '-p', str(b['priority']),
            '--description-file', HERE + 'desc/%s.md' % b['id'],
            '--acceptance-criteria', '\n'.join('- ' + a for a in b['acceptance']),
            '--external-ref', b['id'], '-l', ','.join(b['labels']), '--parent', idmap[wp], '--silent']
    if est:
        args += ['-e', str(est)]
    out = br(*args)
    if out:
        idmap[b['id']] = out
        save()

# 3. milestone beads
for m in spec['milestones']:
    if m['id'] in idmap:
        continue
    out = br('create', m['title'], '-t', 'task', '-p', str(PRI_MS[m['id']]),
             '--description-file', HERE + 'desc/%s.md' % m['id'],
             '--acceptance-criteria', '\n'.join('- ' + a for a in m['acceptance']),
             '--external-ref', 'MILESTONE-' + m['id'], '-l', 'milestone,ms-' + m['id'].lower().replace('.', '_'),
             '--silent')
    if out:
        idmap[m['id']] = out
        save()

# 4. dependencies
edges = []
for b in spec['beads']:
    for d in b['deps']:
        edges.append((b['id'], d))
for m in spec['milestones']:
    for d in m['deps']:
        edges.append((m['id'], d))
    if m['prev']:
        edges.append((m['id'], m['prev']))
for a, d in edges:
    if (a, d) in done:
        continue
    if br('dep', 'add', idmap[a], idmap[d]) is not None:
        done.add((a, d))
cache.write_text(json.dumps(sorted(done)), encoding='utf-8')
print('ids', len(idmap), 'edges', len(done), 'of', len(edges))
print('FAILS', len(fails))
for f in fails[:10]:
    print(f)
if fails:
    sys.exit(1)
