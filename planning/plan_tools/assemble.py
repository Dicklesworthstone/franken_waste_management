import re, glob, json, os
from collections import Counter

S = os.path.dirname(os.path.abspath(__file__)) + '/'
ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..')) + '/'
P = ROOT + 'planning/plan_parts/'
cfg = json.load(open(S + 'part0_fill.json'))

defs = {}
for f in sorted(glob.glob(P + '[1-9]*.md')):
    sec = '?'
    for l in open(f):
        m = re.match(r'^##+ (\d+)(?:\.\d+)?', l)
        if m:
            sec = m.group(1)
        m = re.match(r'^\s*- \*\*(ADR-[A-Z]+-\d+)\b([^*]*)\*\*', l)
        if m:
            t = re.sub(r'^\([^)]*\)\.?\s*', '', m.group(2).strip(' .')).strip(' .')
            defs.setdefault(m.group(1), (sec, t or '(see section)'))


def key(k):
    _, b, c = k.split('-')
    return (b, int(c))


idx = '\n'.join(f'| {k} | §{v[0]} | {v[1]} |' for k, v in sorted(defs.items(), key=lambda x: key(x[0])))
p0 = open(S + 'part0_template.md').read().replace('{{ADR_INDEX}}', idx)
for k, v in cfg.items():
    p0 = p0.replace('{{' + k + '}}', v)
assert '{{' not in p0, re.findall(r'\{\{\w+\}\}', p0)
open(P + '00_part_0.md', 'w').write(p0)

parts = [P + '00_part_0.md'] + sorted(glob.glob(P + '[1-9]*.md'))
doc = '\n\n'.join(open(f).read().rstrip('\n') for f in parts) + '\n'
doc = doc.replace(os.path.expanduser('~') + '/', '~/')
doc = re.sub(r'\n{3,}', '\n\n', doc)
open(ROOT + 'COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md', 'w').write(doc)

L = doc.split('\n')
code = False
longp, longc = [], []
for i, l in enumerate(L, 1):
    if l.startswith('```'):
        code = not code
        continue
    if len(l) > 118 and not l.startswith('|'):
        (longc if code else longp).append((i, len(l)))
print('bytes', len(doc.encode()), 'lines', len(L), 'ADRs', len(defs))
print('long prose', longp[:12])
print('long code', longc[:12])
for pat in [r'^\s*- \*\*((?:ADR|GATE|KILL|OPEN|INV)-[A-Z0-9-]+?)[ .(*]',
            r'^\| ((?:OPEN|RISK|PM|BD|WP)-[A-Z0-9-]+b?) \|']:
    ids = re.findall(pat, doc, re.M)
    print('dup defs', pat[:24], [k for k, c in Counter(ids).items() if c > 1])
print('personal/paths:', len(re.findall(r'sarapicchiotti|jemanuel', doc)))
print('headings:', len(re.findall(r'^## ', doc, re.M)))
