import os
import re
import glob
import sys

P = os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'plan_parts') + '/'
files = sorted(glob.glob(P + '[1-9]*.md'))
txt = {f.split('/')[-1]: open(f).read() for f in files}

beads = {}
done = {}
for l in txt['80_part_VIII.md'].split('\n'):
    m = re.match(r'\| (BD-\d{3}[a-z]?) \| (.*?) \| (.*?) \| (.*) \|$', l)
    if m:
        if m.group(1) in beads:
            print('DUP BEAD', m.group(1))
        beads[m.group(1)] = re.findall(r'BD-\d{3}[a-z]?', m.group(3))
        done[m.group(1)] = m.group(4)
missing = [(b, d) for b, ds in beads.items() for d in ds if d not in beads]
print('beads', len(beads), 'missing deps', missing)

sys.setrecursionlimit(10000)
state = {}


def dfs(b, path):
    if state.get(b) == 1:
        print('CYCLE', path + [b])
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
alldone = ' '.join(done.values())
print('registered gates with no closing bead', sorted(g for g in reg if g not in alldone))
refs = set()
for t in txt.values():
    refs |= set(re.findall(r'GATE-[A-Z0-9]+(?:-[A-Z0-9]+)*', t))
print('referenced, never defined or registered', sorted(refs - defs - reg))
for f, t in txt.items():
    for i, l in enumerate(t.split('\n')):
        if len(l) > 118 and not l.startswith('|'):
            print('LONG', f, i + 1, len(l))
