import os
import re
import glob
import sys
from pathlib import Path

P = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'plan_parts') + '/'
files = sorted(glob.glob(P + '[1-9]*.md'))
txt = {Path(f).name: Path(f).read_text(encoding='utf-8') for f in files}

beads = {}
done = {}
errors = []
for l in txt['80_part_VIII.md'].split('\n'):
    m = re.match(r'\| (BD-\d{3}[a-z]?) \| (.*?) \| (.*?) \| (.*) \|$', l)
    if m:
        if m.group(1) in beads:
            print('DUP BEAD', m.group(1))
            errors.append('duplicate')
        beads[m.group(1)] = re.findall(r'BD-\d{3}[a-z]?', m.group(3))
        done[m.group(1)] = m.group(4)
missing = [(b, d) for b, ds in beads.items() for d in ds if d not in beads]
print('beads', len(beads), 'missing deps', missing)

sys.setrecursionlimit(10000)
state = {}


def dfs(b, path):
    if state.get(b) == 1:
        print('CYCLE', path + [b])
        errors.append('cycle')
        return
    if state.get(b) == 2:
        return
    state[b] = 1
    for d in beads.get(b, []):
        dfs(d, path + [b])
    state[b] = 2


for b in beads:
    dfs(b, [])

reg = set(re.findall(r'^\| (GATE-[A-Z0-9-]+?)(?: \([^|]*\))? \|', txt['70_part_VII.md'], re.M))
defs = set()
for f, t in txt.items():
    if f.startswith('70'):
        continue
    for m in re.finditer(r'\*\*(GATE-[A-Z0-9]+(?:-[A-Z0-9]+)*)', t):
        defs.add(m.group(1))
# gates defined in Part VII prose (e.g. GATE-VERIFY-02, GATE-KILL-01, GATE-REPRO-01)
for m in re.finditer(r'\*\*(GATE-[A-Z0-9]+(?:-[A-Z0-9]+)*)', txt['70_part_VII.md']):
    defs.add(m.group(1))
print('defined not registered', sorted(defs - reg))
print('registered not defined', sorted(reg - defs))
gate = r'GATE-[A-Z0-9]+(?:-[A-Z0-9]+)*'
uncovered = reg - set(re.findall(gate, ' '.join(done.values())))
print('registered gates with no closing bead', sorted(uncovered))
refs = set()
for t in txt.values():
    refs.update(re.findall(gate + r'(?:-\*)?', t))
# A wildcard references a family only when at least one registered gate matches.
unknown = {g for g in refs - defs - reg
           if not g.endswith('-*') or not any(k.startswith(g[:-1]) for k in reg)}
print('referenced, never defined or registered', sorted(unknown))
for f, t in txt.items():
    for i, l in enumerate(t.split('\n')):
        if len(l) > 118 and not l.startswith('|'):
            print('LONG', f, i + 1, len(l))
if errors or missing or defs != reg or uncovered or unknown:
    sys.exit(1)
