"""Load spec.json into br: epics (work packages), task beads, milestone beads, blocking dependencies."""
import json
import os
import re
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__)) + '/'
PROJ = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..'))
spec = json.load(open(HERE + 'spec.json'))
idmap = json.load(open(HERE + 'idmap.json')) if os.path.exists(HERE + 'idmap.json') else {}
fails = []


def br(*args):
    p = subprocess.run(['br', *args], cwd=PROJ, capture_output=True, text=True)
    if p.returncode != 0:
        fails.append((args[:3], p.stderr.strip()[-300:]))
        return None
    return p.stdout.strip()


def save():
    json.dump(idmap, open(HERE + 'idmap.json', 'w'), indent=1)


PRI_MS = {'Week 1': 0, 'M0': 1, 'M1': 1, 'M1.5': 2, 'M2': 2, 'M3': 3, 'M4': 3}
gen = open(HERE + 'gen.py').read()
WP_SW = {}
for b in spec['epics']:
    t = open(HERE + 'desc/%s.md' % b['id']).read()
    m = re.search(r'Staff-weeks \(plan §56\.1\): ([\d.]+)', t)
    WP_SW[b['id']] = float(m.group(1)) if m else 0.0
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
        idmap[e['id']] = out.split()[-1]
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
        idmap[b['id']] = out.split()[-1]
        save()

# 3. milestone beads
for m in spec['milestones']:
    if m['id'] in idmap:
        continue
    out = br('create', m['title'], '-t', 'task', '-p', str(PRI_MS[m['id']]),
             '--description-file', HERE + 'desc/%s.md' % m['id'],
             '--acceptance-criteria', '- Every exit gate listed has an independent GateRecord verified offline\n'
             '- Every cap gate has a GateRecord or a recorded kill fallback\n'
             '- OPEN items due now resolved or re-dated with degraded behaviour\n'
             '- fwaste-verify beads audit is clean',
             '--external-ref', 'MILESTONE-' + m['id'], '-l', 'milestone,ms-' + m['id'].lower().replace('.', '_'),
             '--silent')
    if out:
        idmap[m['id']] = out.split()[-1]
        save()

# 4. dependencies
done = set(tuple(x) for x in json.load(open(HERE + 'deps_done.json'))) if os.path.exists(HERE + 'deps_done.json') \
    else set()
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
json.dump(sorted(done), open(HERE + 'deps_done.json', 'w'))
print('ids', len(idmap), 'edges', len(done), 'of', len(edges))
print('FAILS', len(fails))
for f in fails[:10]:
    print(f)
