"""Coverage check: every plan definition reaches at least one bead (run after gen.py). Exit 1 on any gap."""
import glob
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__)) + '/'
plan = open(HERE + '../../COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md').read()
txt = ''.join(open(f).read() for f in glob.glob(HERE + 'desc/*.md'))
gaps = 0
for name, pat in [('ADR', r'^ *- \*\*(ADR-[A-Z0-9]+-\d\d[a-z]?)[ .(*]'),
                  ('INV', r'^(?: *- )?\*\*(INV-[A-Z0-9-]+?)[ .(*]'),
                  ('KILL', r'^(?: *- )?\*\*(KILL-[A-Z0-9-]+?)[ .(*]'),
                  ('GATE', r'^(?: *- )?\*\*(GATE-[A-Z0-9-]+?)[ .(*]'),
                  ('PX', r'^- \*\*(PX-WST-\d+[a-z]?)\*\*'),
                  ('OR', r'^- \*\*(OR-WST-\d+)')]:
    ids = sorted(set(re.findall(pat, plan, re.M)))
    miss = [k for k in ids if not re.search(r'\*\*' + re.escape(k) + r'[ .(*:]', txt)]
    gaps += len(miss)
    print('%-5s %3d defined, full text missing from every bead: %s' % (name, len(ids), miss or 'none'))
codes = sorted({int(x) for x in re.findall(r'^\| (\d{3}) \| \d \|', plan, re.M)})
miss = [c for c in codes if not re.search(r'REF-%d\b' % c, txt)]
gaps += len(miss)
print('REF   %3d codes, named in no bead: %s' % (len(codes), miss or 'none'))
opens = sorted(set(re.findall(r'\bOPEN-[A-Z]+-\d+\b', plan)))
miss = [o for o in opens if o not in txt]
gaps += len(miss)
print('OPEN  %3d items, named in no bead: %s' % (len(opens), miss or 'none'))
# implementation sections (§8–§49, Part IX §58–§60): every subsection at least half present, line by line
L = plan.split('\n')
T = re.sub(r'\s+', ' ', txt)
heads = [i for i, l in enumerate(L) if re.match(r'^#{2,3} ', l)]
thin = []
for a, z in zip(heads, heads[1:] + [len(L)]):
    m = re.match(r'^#{2,3} (\d+)\.', L[a])
    if not m or not (8 <= int(m.group(1)) <= 49 or 58 <= int(m.group(1)) <= 60):
        continue
    body = [l for l in L[a + 1:z] if l.strip() and not re.match(r'^\| \d{3} \| \d \|', l)]
    probes = [re.sub(r'\s+', ' ', l).strip()[:70] for l in body if len(re.sub(r'\s+', ' ', l).strip()) >= 40]
    if probes and sum(len(l) for l in body) > 300 and sum(1 for x in probes if x in T) / len(probes) < 0.5:
        thin.append(L[a][:70])
gaps += len(thin)
print('SUBSECTIONS under half present in the beads: %s' % (thin or 'none'))
sys.exit(1 if gaps else 0)
