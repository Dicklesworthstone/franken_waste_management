"""Structural polish checks on the plan DAG (spec.json + extra edges)."""
import json
import os
import re

HERE = os.path.dirname(os.path.abspath(__file__)) + '/'
spec = json.load(open(HERE + 'spec.json'))
extra = json.load(open(HERE + 'extra_edges.json')) if os.path.exists(HERE + 'extra_edges.json') else []
B = {b['id']: b for b in spec['beads']}
deps = {k: set(v['deps']) for k, v in B.items()}
for a, d in extra:
    deps[a].add(d)


def anc(x, memo={}):
    if x in memo:
        return memo[x]
    s = set()
    for d in deps[x]:
        s |= {d} | anc(d)
    memo[x] = s
    return s


desc = {k: open(HERE + 'desc/%s.md' % k).read() for k in B}
FOUND = {'BD-028': 'fwaste-gaterun', 'BD-023': 'e2e harness', 'BD-024': 'KA registry', 'BD-014': 'refusal registry',
         'BD-012': 'fwaste-core', 'BD-011': 'fwaste-wire'}
for f, name in FOUND.items():
    print('==', f, name, B[f]['title'][:60], '| its ancestors:', sorted(anc(f)))
for f, name in FOUND.items():
    need = []
    for k in B:
        if k == f or f in anc(k) or k in anc(f):
            continue
        t = desc[k]
        if f == 'BD-024' and '## Known answers' not in t:
            continue
        if f == 'BD-014' and '## Refusals' not in t:
            continue
        need.append(k)
    print(f, name, 'NOT reaching (%d):' % len(need), ' '.join(need))
# shared-gate siblings with no path either way
gate_beads = {}
for k, b in B.items():
    for g in b['gates']:
        gate_beads.setdefault(g, []).append(k)
print('== beads sharing a gate, no path between them')
for g, ks in sorted(gate_beads.items()):
    if len(ks) > 1:
        for i in range(len(ks)):
            for j in range(i + 1, len(ks)):
                a, c = ks[i], ks[j]
                if a not in anc(c) and c not in anc(a):
                    print(g, a, c)
