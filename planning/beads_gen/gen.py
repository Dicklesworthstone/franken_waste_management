"""Generate br bead specs from the FrankenWaste plan (v1.2).

Every bead body is compiled from the plan's own text: the bead row, its work package, the definitions of the
gates that close it, and the decisions, invariants, refusals, known answers, exploits, kills and OPEN items those
reference. Output: spec.json (beads, epics, milestones, deps) and desc/<id>.md bodies.
"""
import json
import os
import re
import sys
from pathlib import Path

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', '..')) + '/'
PLAN = ROOT + 'COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md'
OUT = os.path.dirname(os.path.abspath(__file__)) + '/'
os.makedirs(OUT + 'desc', exist_ok=True)
L = Path(PLAN).read_text(encoding="utf-8").split('\n')

# ------------------------------------------------------------------ section tracking
def _ishead(line):
    """A markdown heading; a Rust attribute such as `#[derive(...)]` inside a code block is not one."""
    return re.match(r'^#{1,6} ', line) is not None


sec_of = []          # per line: (top section number or appendix letter, subsection label)
top, subsec = '', ''
for l in L:
    m = re.match(r'^## (\d+)\. ', l)
    if m:
        top, subsec = m.group(1), m.group(1)
    m = re.match(r'^### (\d+\.\d+[a-z]?) ', l)
    if m:
        subsec = m.group(1)
    m = re.match(r'^## Appendix ([A-L])', l)
    if m:
        top, subsec = 'App. ' + m.group(1), 'App. ' + m.group(1)
    m = re.match(r'^### ([A-L]\.\d+) ', l)
    if m:
        subsec = 'App. ' + m.group(1)
    sec_of.append((top, subsec))


def block(i):
    """A bullet definition and its continuation lines (indented deeper than the bullet)."""
    ind = len(L[i]) - len(L[i].lstrip(' '))
    out = [L[i][ind:]]
    j = i + 1
    while True:
        j = _cont(i, ind, j, out)
        k = j + 1 if j < len(L) and not L[j].strip() else j
        if not (ind == 0 and k < len(L) and L[k].startswith('|')):
            return '\n'.join(out)
        out.append('')
        while k < len(L) and L[k].startswith('|'):
            out.append(L[k])
            k += 1
        m = k
        while m < len(L) and not L[m].strip():
            m += 1
        if not (m < len(L) and len(L[m]) - len(L[m].lstrip(' ')) > ind and not _ishead(L[m])):
            return '\n'.join(out)
        out.extend('' for _ in range(m - k))
        out.append(L[m][ind:])
        j = m + 1


def _cont(i, ind, j, out):
    """Append continuation lines (indented deeper than the bullet, across blank lines); return the stop index."""
    while j < len(L):
        if L[j].strip() and len(L[j]) - len(L[j].lstrip(' ')) > ind:
            out.append(L[j][ind:])
            j += 1
            continue
        if not L[j].strip():
            k = j
            while k < len(L) and not L[k].strip():
                k += 1
            if k < len(L) and len(L[k]) - len(L[k].lstrip(' ')) > ind:
                out.extend('' for _ in range(k - j))
                j = k
                continue
        break
    return j


def para_block(i, cap=40):
    out = [L[i]]
    j = i + 1
    while j < len(L) and not _ishead(L[j]) and len(out) < cap:
        if re.match(r'\*\*(GATE|INV|KILL)-', L[j]) or (L[j].startswith('- **') and not L[i].startswith('**')):
            break
        out.append(L[j])
        j += 1
    while out and not out[-1].strip():
        out.pop()
    return '\n'.join(out)


# ------------------------------------------------------------------ definitions
DEF = {}
for i, l in enumerate(L):
    m = re.match(r'^ *- \*\*((?:ADR|GATE|INV|KILL|G)-[A-Z0-9]+(?:-[A-Z0-9]+)*)[ .(*]', l)
    if m and (not l.startswith(' ') or m.group(1).startswith('GATE-')):
        k = m.group(1)
        if k not in DEF or sec_of[DEF[k][0]][0] in ('50', '51', '52', '53', '54'):
            DEF[k] = (i, block(i))
        continue
    m = re.match(r'^\*\*((?:GATE|INV|KILL)-[A-Z0-9]+(?:-[A-Z0-9]+)*)[ .(*]', l)
    if m and m.group(1) not in DEF:
        DEF[m.group(1)] = (i, para_block(i))

# gate register (§51)
REG, REGARM = {}, {}
for i, l in enumerate(L):
    m = re.match(r'^\| (GATE-[A-Z0-9-]+)(?: \(([^|]*)\))? \| ([\d.]+) \| (exit|cap|review|monitor) \| (\w+) \| (.*) \| (.*) \|$', l)
    if m:
        row = dict(label=m.group(2), sec=m.group(3), cls=m.group(4), rung=m.group(5), arith=m.group(6),
                   onfail=m.group(7), group=sec_of[i][1])
        REGARM.setdefault(m.group(1), []).append(row)
        REG.setdefault(m.group(1), row)

# tables with ids in first column: kills, OPEN, risks, PM, baselines
ROWS = {}
hdr = None
for i, l in enumerate(L):
    if l.startswith('| ') and i + 1 < len(L) and L[i + 1].startswith('|---'):
        hdr = l
    m = re.match(r'^\| ((?:KILL|OPEN|RISK|PM)-[A-Z0-9-]+|BL-\d[a-z]?[^|]*?) \|', l)
    if m:
        ROWS.setdefault(m.group(1).split(' ')[0], []).append((sec_of[i][1], hdr, l))

# refusals (Appendix I)
REFUSAL = {}
for l in L:
    m = re.match(r'^\| (\d{3}) \| (\d) \| (.*) \| ([IVX]+|review|[A-Z]\d+|[A-Z]-[A-Z]\d+) \|$', l)
    if m:
        REFUSAL[int(m.group(1))] = (m.group(2), m.group(3), m.group(4))

# known answers, exploits, oracles, positive baselines (Appendix K)
KA, PX, ORC, PB = {}, {}, {}, {}
for i, l in enumerate(L):
    m = re.match(r'^- \*\*KA-WST-(\d\d[a-z]?)( rev \d| scope)?\*\*', l)
    if m:
        KA.setdefault(m.group(1), []).append(block(i))
    m = re.match(r'^- \*\*KA-WST-(\d\d), (\d\d)', l)
    if m:
        for k in m.groups():
            KA.setdefault(k, []).append(block(i))
    m = re.match(r'^- \*\*KA-WST-(\d\d) and KA-WST-(\d\d) rev', l)
    if m:
        for k in m.groups():
            KA.setdefault(k, []).append(block(i))
    m = re.match(r'^- \*\*PX-WST-(\d\d)\*\*', l)
    if m:
        PX[m.group(1)] = block(i)
    m = re.match(r'^- \*\*OR-WST-(\d\d) ', l)
    if m:
        ORC[m.group(1)] = block(i)
    m = re.match(r'^- \*\*PB-(\d\d) ', l)
    if m:
        PB[m.group(1)] = block(i)
# KA-01/02/03 style bullets in K.1 use "- **KA-WST-01** (B1)."; KAT rows live in §33
for i, l in enumerate(L):
    m = re.match(r'^- \*\*KA-WST-(\d\d)/(\d\d)\.?\*\*', l)
    if m:
        for k in m.groups():
            KA.setdefault(k, []).append(block(i))

# gates defined inline inside another bullet (e.g. GATE-KILL-01 inside ADR-KILL-04)
for g in REG:
    if g not in DEF:
        for i, l in enumerate(L):
            if '**' + g in l:
                DEF[g] = (i, block(i))
                break

# review disposition (Appendix L) and idea-wizard rows (Appendix B)
REVIEW, IW = {}, {}
for l in L:
    m = re.match(r'^\| ([RXEPA]\d\d) \| (.*?) \| (.*?) \| (.*?) \| (.*?) \|$', l)
    if m:
        REVIEW[m.group(1)] = m.groups()
    m = re.match(r'^\| (IW-\d\d) \| (.*?) \| (.*?) \| (.*?) \| (.*?) \|$', l)
    if m:
        IW[m.group(1)] = m.groups()

# ADR index (Part 0)
ADRIDX = {}
for l in L:
    m = re.match(r'^\| (ADR-[A-Z0-9]+-\d+) \| §(\S+) \| (.*) \|$', l)
    if m:
        ADRIDX[m.group(1)] = (m.group(2), m.group(3))

# Rust type sketches: top-level items inside fenced rust blocks
SKETCH = []
inb = False
cur = []
for i, l in enumerate(L):
    if l.startswith('```rust'):
        inb, cur = True, []
        continue
    if inb and l.startswith('```'):
        if cur:
            SKETCH.append('\n'.join(cur))
        inb = False
        continue
    if inb:
        if re.match(r'^(pub |#\[|impl |trait |enum |struct |type )', l) and cur \
                and not cur[-1].rstrip().endswith((',', '{', '(')):
            SKETCH.append('\n'.join(cur))
            cur = []
        cur.append(l)
STOP = {'fwaste', 'gate', 'with', 'from', 'into', 'and', 'the', 'for', 'per', 'set', 'sets', 'rev', 'run',
        'test', 'tests', 'toml', 'json', 'card', 'cards', 'world', 'worlds', 'policy', 'value', 'values'}


def keywords(title):
    ks = set()
    for t in re.findall(r'`([^`]+)`', title):
        for w in re.findall(r'[A-Za-z_][A-Za-z0-9_]*(?:-v\d)?', t):
            if len(w) >= 3 and w.lower() not in STOP and not w.startswith('fwaste'):
                ks.add(w)
    ks |= set(re.findall(r'\b[A-Z][a-z]+(?:[A-Z][a-z0-9]+)+\b', title))
    return ks


# coded subsections (Part IX journeys X01..X12, extensions E37..P31, infrastructure A24/A25/R03)
CODESEC = {}
for i, l in enumerate(L):
    m = re.match(r'^### ([\d.]+) (?:Journey )?([XEPAR]\d\d|J\d+) — (.*)$', l)
    if m:
        j = i + 1
        while j < len(L) and not _ishead(L[j]):
            j += 1
        CODESEC[m.group(2)] = (m.group(1), '\n'.join(L[i + 1:j]).strip())


SUBSEC = {}
for i, l in enumerate(L):
    m = re.match(r'^### (\d+\.\d+[a-z]?) (.*)$', l)
    if m:
        j = i + 1
        while j < len(L) and not _ishead(L[j]):
            j += 1
        SUBSEC[m.group(1)] = (m.group(2), '\n'.join(L[i + 1:j]).strip())
PURPOSE = {}
for i, l in enumerate(L):
    m = re.match(r'^### (\d+)\.1 What it owns', l)
    if m:
        j = i + 1
        while j < len(L) and not _ishead(L[j]):
            j += 1
        PURPOSE[m.group(1)] = (l[4:], '\n'.join(L[i + 1:j]).strip())


# ------------------------------------------------------------------ work packages and beads
WP, WPA = {}, {}
for l in L:
    m = re.match(r'^\| (WP-\d\d) \| (.*?) \| (.*?) \| (.*?) \| (.*?) \| (.*?) \| (.*?) \|$', l)
    if m and not re.match(r'^\d', m.group(2).strip()) and m.group(2).strip() not in ('–',):
        if m.group(1) not in WP:
            WP[m.group(1)] = dict(title=m.group(2), sections=m.group(3), crates=m.group(4), when=m.group(5),
                                  beads=m.group(6), sw=m.group(7))
    m = re.match(r'^\| (WP-\d\d) \| ([\d–-]+) \| ([\d–-]+) \| ([\d–-]+) \| ([\d–-]+) \| ([\d–-]+) \| (\d+) \| (.*) \|$', l)
    if m:
        WPA[m.group(1)] = dict(m0=m.group(2), m1=m.group(3), m2=m.group(4), m3=m.group(5), m4=m.group(6),
                               total=m.group(7), delta=m.group(8))

BEADS = []
group = ''
for i, l in enumerate(L):
    m = re.match(r'^### (57\.\d+) (.*)$', l)
    if m:
        group = m.group(1)
    m = re.match(r'^\| (BD-\d{3}[a-z]?) \| (.*?) \| (.*?) \| (.*) \|$', l)
    if m and group:
        BEADS.append(dict(id=m.group(1), title=m.group(2), deps=re.findall(r'BD-\d{3}[a-z]?', m.group(3)),
                          done=m.group(4), group=group))
BID = {b['id']: b for b in BEADS}


def expand_bd_list(s):
    ids = set()
    for a, b in re.findall(r'BD-(\d{3})\.\.(\d{3})', s):
        for n in range(int(a), int(b) + 1):
            for k in BID:
                if k[3:6] == '%03d' % n and (len(k) == 6):
                    ids.add(k)
    for k in re.findall(r'BD-\d{3}[a-z]?', s):
        if k in BID:
            ids.add(k)
    return ids


WP_OF = {}
for w, d in WP.items():
    for k in expand_bd_list(d['beads']):
        WP_OF.setdefault(k, []).append(w)

# The explicit reserve rows have a home package but do not dilute its implementation estimates.
INTEGRATION = {}
for b in BEADS:
    if b['group'] != '57.21':
        continue
    wp, hours, role = re.search(r'(WP-\d\d) · integration budget (\d+) h · (?:P[0-4] · )?(implementation|companion test)',
                                b['done']).groups()
    if b['id'] in WP_OF or wp not in WP or not int(hours):
        raise ValueError('invalid reserve row ' + b['id'])
    WP_OF[b['id']] = [wp]
    INTEGRATION[b['id']] = (int(hours), role)


# ------------------------------------------------------------------ reference extraction
def refs(text):
    r = dict(GATE=set(), ADR=set(), INV=set(), REF=set(), KA=set(), PX=set(), OR=set(), PB=set(), OPEN=set(),
             KILL=set(), BL=set())
    for pre, a, b in re.findall(r'(GATE-[A-Z0-9]+(?:-[A-Z]+)*-)(\d\d)\.\.(\d\d)', text):
        for n in range(int(a), int(b) + 1):
            r['GATE'].add(pre + '%02d' % n)
    for pre, first, rest in re.findall(r'(GATE-[A-Z0-9]+(?:-[A-Z]+)*-)(\d\d)((?:/\d\d)+)', text):
        for n in [first] + rest.strip('/').split('/'):
            r['GATE'].add(pre + n)
    for g in re.findall(r'GATE-[A-Z0-9]+(?:-[A-Z0-9]+)*(?![-*A-Z0-9])', text):
        r['GATE'].add(g)
    for pre, first, rest in re.findall(r'(ADR-[A-Z0-9]+-)(\d\d)((?:/\d\d)+)', text):
        for n in [first] + rest.strip('/').split('/'):
            r['ADR'].add(pre + n)
    r['ADR'] |= set(re.findall(r'ADR-[A-Z0-9]+-\d\d', text))
    r['INV'] |= set(re.findall(r'INV-[A-Z0-9]+-\d+|INV-P\d+', text))
    r['REF'] |= {int(x) for x in re.findall(r'REF-(\d{3})', text)}
    r['OPEN'] |= set(re.findall(r'OPEN-[A-Z0-9]+-\d+', text))
    r['KILL'] |= set(k.rstrip('-') for k in re.findall(r'KILL-[A-Z0-9]+(?:-[A-Z0-9]+)*', text))
    r['BL'] |= set(re.findall(r'\bBL-\d[a-z]?\b', text))
    # KA lists: KA-01/02/03, 60–66, 76 and 92 ; KA-WST-64/64b/64c/65 ; KA-60..62 ; KA-46..50
    for m in re.finditer(r'\bKA(?:-WST)?-(\d\d[a-z]?(?:(?:\.\.|–)\d\d)?(?:(?:/|, | and )\d\d[a-z]?(?:(?:\.\.|–)\d\d)?)*)', text):
        for item in re.split(r'/|, | and ', m.group(1)):
            mm = re.match(r'(\d\d)(?:\.\.|–)(\d\d)$', item)
            if mm:
                for n in range(int(mm.group(1)), int(mm.group(2)) + 1):
                    r['KA'].add('%02d' % n)
            else:
                r['KA'].add(item)
    for m in re.finditer(r'PX-WST-(\d\d)(?:\.\.(\d\d))?((?: and \d\d\.\.\d\d)?)', text):
        a = int(m.group(1))
        b = int(m.group(2) or a)
        for n in range(a, b + 1):
            r['PX'].add('%02d' % n)
        for x, y in re.findall(r'(\d\d)\.\.(\d\d)', m.group(3)):
            for n in range(int(x), int(y) + 1):
                r['PX'].add('%02d' % n)
    for m in re.finditer(r'OR-WST-(\d\d)(?:\.\.(\d\d))?', text):
        for n in range(int(m.group(1)), int(m.group(2) or m.group(1)) + 1):
            r['OR'].add('%02d' % n)
    for m in re.finditer(r'PB-(\d\d)(?:\.\.(\d\d))?', text):
        for n in range(int(m.group(1)), int(m.group(2) or m.group(1)) + 1):
            r['PB'].add('%02d' % n)
    return r


for i, l in enumerate(L):
    m = re.match(r'^- \*\*Units restatement: (.*?)\*\*', l)
    if m:
        for k in refs(m.group(1))['KA']:
            KA.setdefault(k, []).append(block(i))


def merge(a, b):
    for k in a:
        a[k] |= b[k]


def gate_milestone(g):
    d = DEF.get(g, (None, ''))[1]
    m = re.search(r'\*\*GATE-[A-Z0-9-]+ \(([^;,)]*)', d)
    t = m.group(1) if m else ''
    full = re.search(r'\*\*GATE-[A-Z0-9-]+ \(([^)]*)\)', d)
    ex = re.search(r'\b(M\d(?:\.5)?) exit\b', full.group(1)) if full else None
    if ex:
        return ex.group(1), full.group(1)
    for pat, ms in [(r'M1\.5', 'M1.5'), (r'^Week 1|week 1', 'Week 1'), (r'^M0|M0 \+', 'M0'), (r'^M1\b', 'M1'),
                    (r'^M2', 'M2'), (r'^M3|≥ M3', 'M3'), (r'^M4', 'M4')]:
        if re.search(pat, t):
            return ms, t
    grp = REG.get(g, {}).get('group', '')
    return {'51.1': 'M0', '51.2': 'M1', '51.3': 'M2', '51.4': 'M3'}.get(grp, '?'), t


def arm_ms(g, a):
    lab = (a or {}).get('label') or ''
    m = re.search(r'\b(M\d(?:\.5)?)\b', lab)
    if m:
        return m.group(1)
    if lab:
        full = re.search(r'\*\*GATE-[A-Z0-9-]+ \(([^)]*)\)', DEF.get(g, (0, ''))[1])
        m = re.search(r'\b(M\d(?:\.5)?) ' + re.escape(lab), full.group(1)) if full else None
        if m:
            return m.group(1)
    return gate_milestone(g)[0]


def cap_fail(reg):
    """(kill id or None, kill trigger text or None) for a cap arm's on-fail column."""
    m = re.search(r'KILL-[A-Z0-9-]+', reg['onfail'])
    if not m:
        return None, None
    t = re.search(r'Trigger: (.*?)\. Fallback', DEF.get(m.group(0), (0, ''))[1], re.S)
    return m.group(0), (re.sub(r'\s+', ' ', t.group(1)) if t else None)


def arm_slug(reg):
    return re.sub(r'[^a-z0-9]+', '-', ((reg or {}).get('label', '') or '').lower()).strip('-')


def due(b, g):
    """(register arm, milestone) for gate g as closed by bead b."""
    arms = REGARM.get(g, [None])
    d = b['done']
    i = d.find(g)
    clause = d[i:] if i >= 0 else ''
    nxt = re.search(r';|GATE-', clause[len(g):]) if clause else None
    clause = clause[:len(g) + nxt.start()] if nxt else clause
    m = re.search(r'\b(M\d(?:\.5)?)(?: arm|\))', clause)
    if m:
        for a in arms:
            if a and arm_ms(g, a) == m.group(1):
                return a, m.group(1)
        return arms[0], m.group(1)
    if len(arms) > 1:
        for a in arms:
            if a and a['label'] and re.search(r'\b' + re.escape(a['label']) + r'\b', clause, re.I):
                return a, arm_ms(g, a)
    return arms[0], arm_ms(g, arms[0])


# hand-curated during bead polishing (round 2): decisions the automatic matching could not find
_TWIN_SRC = ['ADR-DATA-03', 'ADR-DATA-05', 'ADR-TWIN-10', 'ADR-TWIN-11', 'ADR-TWIN-12', 'ADR-TWIN-15']
CURATED_ADD = {
    'BD-022': ['ADR-VER-02', 'ADR-VER-05', 'ADR-AUTH-05'],
    'BD-027': ['ADR-CORE-02', 'ADR-AIR-01', 'ADR-AIR-05', 'ADR-LEDGER-01'],
    'BD-043': _TWIN_SRC,
    'BD-114': ['ADR-VER-01', 'ADR-VER-02', 'ADR-VER-06', 'ADR-VER-08'],
    'BD-125': ['ADR-MKT-01', 'ADR-MKT-07', 'ADR-MKT-11'],
    'BD-126': ['ADR-WALL-01', 'ADR-WALL-02', 'ADR-WALL-03', 'ADR-VER-07'],
    'BD-140': _TWIN_SRC,
    'BD-140a': _TWIN_SRC + ['ADR-TWIN-03'],
    'BD-147': ['ADR-MKT-01', 'ADR-WALL-03', 'ADR-TWIN-09'],
    'BD-152': ['ADR-FA-01', 'ADR-FA-02', 'ADR-FA-06'],
    'BD-023': ['ADR-VER-03', 'ADR-VER-04'],
    'BD-024': ['ADR-VER-06'],
    'BD-010a': ['ADR-VER-03', 'ADR-VER-04', 'ADR-VER-05'],
    'BD-012': ['ADR-CORE-02', 'ADR-CORE-03', 'ADR-CORE-04', 'ADR-CORE-05'],
}
CURATED_DIRECT_REF = {'BD-012': {101, 141}}
for _k, _v in {'BD-099': ['ADR-GYM-10'], 'BD-103': ['ADR-GYM-10'], 'BD-128': ['ADR-MKT-03']}.items():
    CURATED_ADD.setdefault(_k, []).extend(_v)
CURATED_NOTES = {
    'BD-002': 'Test the repeat obligation: a scheduled run lands each source in the mirror CAS with a per-source '
              'receipt (URL, headers, SHA-256, tier, parser, valid_from/known_from); a second run against a later '
              'vintage adds new snapshots and never replaces or rewrites the day-1 BD-000 record, which stays the '
              'GATE-DATA-01 evidence.',
    'BD-045': 'GATE-TWIN-03 has two parts. This bead owns registration: each top-100 set is registered with an '
              'external timestamp before the first TX or MI release after M0, and the test rejects a registration '
              'timestamped after that release even if everything else passes. The M2 scoring of the registered '
              'sets is BD-045b, under a separate record.',
    'BD-017': 'Subprocess supervision signals only its own children: each child is spawned in a process group the '
              'runtime records, signals go to that recorded group, and every child run is bounded by a timeout. '
              'Nothing is ever signalled by name or pattern (ADR-VER-04 as amended; workspace AGENTS.md). Test it: '
              'a fault-injection case kills one supervised child and asserts no other process received a signal.',
    'BD-151': 'The killed-Worker fault injection kills the stub Worker by its recorded PID only (ADR-VER-04 as '
              'amended); the test asserts the PID it signalled is the one it spawned.',
    'BD-023': 'The harness owns process hygiene for every e2e script: it spawns each step in its own process group, '
              'bounds it with a timeout, and on failure or timeout signals only that group (ADR-VER-04 as amended).',
    'BD-010a': 'Content the files must carry: the cargo fmt, clippy (-D warnings) and test commands per crate; how '
               'to run a gate and an e2e suite through fwaste-gaterun; the br/bv workflow (never bare bv; br sync '
               '--flush-only before a commit); the ADR-VER-04 log schema; ADR-VER-05 bead-closure evidence; the '
               'process-signal rule; and where the plan lives. Keep both files short and link to the plan.',
}

CURATED_DROP = {'BD-011': ['ADR-SUB-06']}
for _k, _v in {'BD-000': ['ADR-DATA-06'], 'BD-045b': ['ADR-FCST-01', 'ADR-FCST-02'], 'BD-103b': ['ADR-GYM-02'],
               'BD-112b': ['ADR-GYM-10', 'ADR-AUTH-06'], 'BD-125': ['ADR-MKT-02']}.items():
    CURATED_ADD.setdefault(_k, []).extend(_v)
CURATED_DROP.update({'BD-000': ['ADR-TWIN-07', 'ADR-TWIN-08', 'ADR-TWIN-09'],
                     'BD-024': ['ADR-LEDGER-0%d' % i for i in range(1, 9)]})
CURATED_DIRECT_REF.update({'BD-083b': {165}, 'BD-045b': {215}})
# home sections that the automatic choice got wrong: BD-024's content is Appendix K, not §42
CURATED_HOME = {'BD-024': set()}
CURATED_NO_KINDS = {'BD-010': {'Fault injection'}, 'BD-024': {'Fault injection'}}
# known answers that belong to another arm's bead (BD-125 is the M2 arm of GATE-MKT-01; KA-49 is the M1 arm's)
CURATED_KA_DROP = {'BD-125': {'49'}}
CURATED_ADD.setdefault('BD-125', []).append('ADR-VER-07')
CURATED_NOTES.update({
    'BD-000': 'Before the capture starts, commit an inventory manifest: one row per source family in ADR-DATA-06\'s '
              'order, giving the endpoint or query (the Envirofacts/FLIGHT path, the ArcGIS layers, the SWIS export), '
              'the expected row count where the plan states one (the HH/TT tables), and, for each at-risk series, '
              'its authorized alternate. Hash the manifest and anchor it with the capture. The capture report then '
              'compares what was fetched with the manifest and names every unavailable series and its alternate '
              '(ADR-DATA-06, review R10). A source that returns nothing is recorded as a failed fetch, never as zero '
              'rows (INV-TWIN-8).',
    'BD-010': 'The check enforces the §45.2 dependency-closure rules as well as the per-milestone crate, verb and '
              'dependency allowlists (quoted below). Test each rule by planting a violation and asserting a '
              'rejection: a forbidden crate in the closure, a verb outside the milestone allowlist, a runtime '
              'dependency taken outside main\'s ownership, ingest linked into the core, an MCP crate before M2, and '
              'an oracle crate outside dev-dependencies. Until BD-009 registers the dsr runner, the check runs on '
              'the bootstrap route (ADR-VER-05); the dsr-runner rerun is part of this bead\'s later `GateRecord`.',
    'BD-024': 'Scope at M0 is the registry, not the domain arithmetic. Every row and revision of Appendix K loads '
              'and validates, a revision is immutable (REF-538 on any edit), and the smoke subset named in "Done '
              'when" runs exactly. Each other row is executed by the module bead the K.5 matrix assigns it to, at '
              'that bead\'s milestone; this bead does not close on rows whose modules do not exist yet. KA-05 is '
              'read at rev 4: the gross volume is computed from unrounded inputs and a printed AUF is a display '
              'assertion.',
    'BD-045b': 'Scoring reads everything from the frozen registration (ADR-FCST-01/02): the registered rule (CRPS '
               'for continuous targets, log score for categorical ones), the resolution source and the target '
               'vintage. First-release and revised-truth scores are recorded separately; unresolved or censored '
               'outcomes follow the registered rule; a forecast re-run or recalibrated on later information and '
               'scored as the original is refused (REF-215). Tests: one forecast of each kind scored against a '
               'hand-computed value, a revised-truth case that changes the score, a censored case, and a REF-215 '
               'case.',
    'BD-083b': 'Zone state is five independent axes (authorization, construction acceptance, placement activity, '
               'cover state, remaining geometry), never an ordered status (review P06, INV-AIR-3). Usable capacity '
               'is the conjunction of the applicable predicates. Test an unbuilt zone and a covered zone that an '
               'ordered status would admit; both are refused. Test REF-165: settlement beneath final cover used as '
               'reusable airspace without a refill authorization goes to the physical account only.',
    'BD-103b': 'The bridge contract (ADR-GYM-02) names the support variables, the integer truck, driver and dump '
               'transitions, full route-day resimulation at or outside support, and separate conservation and '
               'economic checks. Test near-breakpoint cases (one truck or one dump short of a transition) as well as '
               'out-of-support ones: a ranking that reverses near a breakpoint must be caught. This bead closes the '
               'M1.5 arm of GATE-GYM-04 (OR-WST-06..08) under its own record; the M1 arm (01..05) is BD-103\'s.',
    'BD-112b': 'Recovery states carry the deadlines of ADR-GYM-10 and ADR-AUTH-06. Test a supported response made '
               'on time and the same response after its deadline: the late one does not count as recovery, and the '
               'missed duty and its cost survive the state transition.',
    'BD-125': 'Comparable bundles use ADR-MKT-02\'s fields: applicability, included and excluded charges, class, '
              'effective dates and enforceability; only same-bundle fees enter the benchmark. Sources: the OH 2025 '
              'FDR and NC FY24-25 files (Appendix E). M2 tests: same-bundle normalization, the market-cluster '
              'bootstrap, both held-out forecast comparisons (out-of-region and out-of-time against the state '
              'median and nearest posted fee), and the constructed confounding case that must fail.',
    'BD-099b': 'The closing record binds two results: (a) one frozen `wasm-v1` artifact runs twice on each of two '
               'pinned worlds and each pair of runs has identical output digests (a positive run; an interpreter '
               'that refuses every artifact fails it); (b) an artifact that requests a host import is refused with '
               'REF-601. The e2e script runs both and logs the four output digests.',
    'BD-152': 'The filing check requires all 18 asks UA-FA-WM-01..18, each exactly once, the filing reference '
              '(the upstream issue or ticket id), and the cross-references to mining FD-FA-nn and aggregates '
              'UA-FA-n/UA-AGG-n. A generic response or checkpoint is not a filing record. The check is a registered '
              'command (ADR-VER-05, Records) that `fwaste-gaterun` runs.',
})
for _k, _v in {'BD-115b': ['ADR-OBL-06'], 'BD-174': ['ADR-TWIN-16']}.items():
    CURATED_ADD.setdefault(_k, []).extend(_v)
CURATED_NOTES.update({
    'BD-013': 'G-CLAIM-1: a point request against a set-only quantity returns the set with REF-230 (exit 3); a '
              'caller that asks for a member by method is exempt. Test both the returned set with its code and the '
              'exempt member request. REF-904 is shared: this bead builds contradiction sets in the claim core and '
              'refuses a point read of one; the twin compiler\'s refusal and its empty-set fixture KA-64c belong to '
              'BD-042. GATE-CLAIM-01 runs `xtask check-envelopes` over the whole KA corpus, which BD-024 registers: '
              'until BD-024 closes the check runs over this bead\'s own fixtures, and the full-corpus run is part of '
              'the gate rerun that M0 requires.',
    'BD-026': 'The record shows, for each of the three architectures and each of the four reference decisions (a '
              'marginal stop that changes dump trips; a special-waste commitment that crosses an airspace '
              'constraint; internalization competing with third-party demand; revenue assurance that changes actual '
              'collections), the executable path or the task disabled by name, and the declared error budget with '
              'its evidence. At M0 + 6 weeks the executable evidence is BD-025\'s KA matrix and the E124 trace. '
              'Where a module is not built yet (the marginal-stop witness in BD-073, the lift ledger in BD-071, the '
              'conditional limit price in BD-123), the record names that bead and the check it will run, and the '
              'budget is re-verified when it closes. Tests: a record whose scores are entered by hand, with neither '
              'an executable path nor a named provider, fails verification; a candidate that seals an omitted '
              'control without disabling the task fails; the losers keep their Appendix A.1 verdicts, and a '
              'non-default winner supersedes ADJ-27\'s default with a dated record.',
    'BD-051': 'The three candidate cards (paper/OCC, food waste, ferrous scrap) are gate fixtures authored here; '
              'they do not wait for the W2 organics pack (BD-054). Bundle binding and its mutation refusals come from '
              'BD-055 (REF-513), a dependency. GATE-MAT-01 is a `cap` gate: if FrankenSim pin skew makes it fail, '
              'this bead closes with OPEN-MAT-2\'s fail-closed default recorded (no parity claims) instead of a '
              'passing parity record.',
    'BD-084': 'This bead closes the λ-certified M1 arm of GATE-DECIDE-01; BD-084a closed the closed-form M0 arm '
              'under its own record. Test that the quote consumes a certified λ: under the J2 annual tonnage cap '
              '(Contemporaneous regime, §4.3) λ is recomputed and the robust-accept band moves, which the closed-form '
              'card cannot reproduce. The duplicate-lift refusal is raised through BD-071\'s lift ledger, a '
              'dependency. KA rows compare at their stated digits (T* = 13.18 yr against 13.1771766869…).',
    'BD-115b': 'Recovery is lexicographic inside the applicable constraints: life safety and containment, then legal '
               'duties, then service, then cost (ADR-OBL-06). Test a storm case in which a cash-cheaper recovery '
               'loses to a safer one, and a no-op or abandonment that leaves the breach and its liabilities in place '
               '(REF-132). The check that refusing remediation scores worse than the best feasible recovery uses '
               'BD-103\'s scorer, a dependency.',
    'BD-119b': 'This bead owns the independent exact references OR-WST-06..08; they verify on their own, before '
               'BD-103b compares the scorer with them. The planted-exploit suite belongs to BD-105 and the incident '
               'drills to BD-112; neither is a closing condition here. The 7% real reruns use the dated cash flows '
               'in Appendix K.6 ("Timing for the 7% real reruns").',
    'BD-136a': 'Check both signed outcomes separately from the M1 JoinReport. A pass requires a sent request '
               'by 2027-01-15 and receipt of a consented, minimized sample with real join multiplicities by '
               '2027-04-11. Record each missed checkpoint as a miss with its actual date. BD-136 can then '
               'decide KILL-WEDGE-DATA at M1. Keep proof of a miss separate from authorization or a pass.',
    'BD-136': 'Two closing routes. Success: the JoinReport, the decision-specific data contract and a first useful '
              'decision result (ADR-FIELD-02). No consented sample by M1: the KILL-WEDGE-DATA disposition is recorded '
              '(FL-1 Shadow to M3; real-world claims narrow to synthetic + public) and the bead closes on that '
              'record, so the synthetic Shadow work (BD-138, GATE-FIELD-04) and M2 are never blocked on the sample.',
    'BD-140a': 'Pin a dated source contract before reading data: MI EGLE "Report of Solid Waste Landfilled" '
               '(`mi.rswl`, FY2025, published 2026-03-11; facility versus EGLE years) or NC DEQ Solid Waste Annual '
               'Report (`nc.swar`, FY24-25; remaining permitted and constructed capacity, last survey date) '
               '(Appendix E). Declare the holdout cut before the data are read (GATE-TWIN-01). The dialect fixture '
               'asserts the state-specific fields, and the card bench reproduces that state\'s own capacity table. '
               'BD-140 reuses this adapter for the holdout state.',
    'BD-147': 'Positive fixtures as well as the refusal: a dated SEC event and a dated DOJ decree, each with valid and '
              'known dates and release rights, and a positive `fwaste market legal --decree <id>` lookup returning '
              'a `LegalMarketDefinition`. REF-402 (catchment HHI stated as a legal market) is a shared guard: BD-047 '
              'tests it in the F3 rankings, this bead at the legal-market read.',
    'BD-155': 'Plant each kill\'s trigger as the §52.1 register states it, not a generic failure (for example '
              'KILL-STREAM-TRUTH at > 2x gym runtime, KILL-ACCT-FOLD at > 10% of gym CPU, KILL-AIR-LAMBDA when λ '
              'intervals flip > 50% of the cards). Only kills whose capability exists by M1.5 join the gate; later '
              'ones join at their own milestone. Positive tasks run on the real implementations: the wedge runner-up '
              'from BD-026\'s record, the E124 card from BD-084 and GATE-ACCT-02 from BD-118, all dependencies. The '
              'twin positive ranking uses the holdout state BD-140a chose (MI or NC).',
    'BD-161': 'Next actions are `{kind: cmd | human, argv, why}` (ADR-SURF-02 item 12; the envelope example and the '
              '`NextAction` type match it). The e2e script renders each of the five views from a real envelope: '
              'triage (BD-031), the DecisionCard (BD-084), lift (BD-071), twin market (BD-121) and a gym receipt '
              '(BD-103), all dependencies. It checks that the cockpit dispatches only read-only verbs and that a '
              '`human` next action is shown, never run.',
    'BD-174': 'Invalidation runs over the typed `IdentityRelation`s from BD-040b (a dependency) and over '
              'contradiction-procurement results: each task\'s resolving evidence feeds the graph (ADR-TWIN-16). '
              'REF-915 is this gate\'s refusal; REF-712 and REF-713 belong to the M3 capacity-rights and resilience '
              'gates and are only propagated here.',
})
NOCODE = {'BD-010a': 'docs', 'BD-000': 'capture', 'BD-136a': 'owner', 'BD-152': 'owner', 'BD-026': 'decision', 'BD-162': 'decision'}
# plan subsections a bead needs but does not cite by number (fresh-eyes review): the W0–W4 pack phases
CURATED_SUBSEC = {'BD-050': ['47.4'], 'BD-052': ['47.4'], 'BD-054': ['47.4'], 'BD-152': ['49.4'],
                  'BD-150': ['49.3']}
CURATED_SUBSEC['BD-155'] = ['52.1']
# gates named in a bead's done-when text that the bead feeds but does not close (fresh-eyes review)
NONCLOSING = {'BD-002': {'GATE-DATA-01'}, 'BD-111': {'GATE-GYM-05'}}
ORDER = ['Week 1', 'M0', 'M1', 'M1.5', 'M2', 'M3', 'M4']
TOOLS = {'BD-028': '`fwaste-gaterun`', 'BD-021': '`fwaste-verify`',
         'BD-023': 'the e2e harness and ADR-VER-04 log schema', 'BD-022': 'the bead-closure audit'}


def closing_gates(bid, gates):
    return sorted(g for g in gates if g not in NONCLOSING.get(bid, ()))


KINTRO_EARLY = {}
for _i, _l in enumerate(L):
    _m = re.match(r'^### (K\.[136]) ', _l)
    if _m:
        _j = _i + 1
        while _j < len(L) and not L[_j].startswith('- **') and not _ishead(L[_j]) and not L[_j].startswith('|'):
            _j += 1
        KINTRO_EARLY[_m.group(1)] = '\n'.join(L[_i + 1:_j]).strip() + '\n'

# ------------------------------------------------------------------ bead body
_DEPS = {x['id']: set(x['deps']) for x in BEADS}
ANC = {}


def _anc(x):
    if x not in ANC:
        ANC[x] = set()
        acc = set()
        for d in _DEPS.get(x, ()):
            acc |= {d} | _anc(d)
        ANC[x] = acc
    return ANC[x]


for _x in list(_DEPS):
    _anc(_x)
BOOT = {k for k in _DEPS if any(k == t or k in ANC[t] for t in TOOLS)} | {'BD-000'}

# ---- milestone assignment (pre-pass over all beads)
# 1. explicit "(Mx)" / "at Mx" in the done-when text: the earliest one, fixed;
# 2. else the closing gates' milestone when the done-when text closes whole gates (not an arm, harness, dry run,
#    first pass or checkpoint), never earlier than the §57 table the bead is listed in;
# 3. else the table's milestone.
# A gate's milestone is a deadline: a gate-derived milestone is pulled earlier, never below the table, when a
# bead scheduled earlier depends on this one.
_BASE = {'57.2': 'M0', '57.3': 'M1', '57.4': 'M2', '57.5': 'M3', '57.6': 'M2', '57.21': 'M0'}
MS, HOW, PULLED = {}, {}, {}
for _b in BEADS:
    _k, _base = _b['id'], _BASE[_b['group']]
    _ann = [x or y for x, y in re.findall(r'\((M\d(?:\.5)?)\)|\bat (M\d(?:\.5)?)\b', _b['done'])]
    _gm = [x for x in (due(_b, g)[1] for g in
                       closing_gates(_k, refs(_b['title'] + ' ' + _b['done'])['GATE'])) if x in ORDER]
    _q = re.search(r'\barms?\b|harness|dry run|first pass|checkpoint|on the M\d|decision recorded', _b['done'])
    if _ann:
        MS[_k], HOW[_k] = min(_ann, key=ORDER.index), 'explicit'
        # An explicit early date does not cancel §55.3. Keep both checks,
        # including the rerun at the register date. A fixture is not a gate.
        if _gm and not _q and ORDER.index(MS[_k]) < min(map(ORDER.index, _gm)):
            PULLED[_k] = min(_gm, key=ORDER.index)
    elif _gm and all(x == 'Week 1' for x in _gm):
        MS[_k], HOW[_k] = 'Week 1', 'gate'
    elif _gm and not _q:
        MS[_k], HOW[_k] = max(_base, min(_gm, key=ORDER.index), key=ORDER.index), 'gate'
    else:
        MS[_k], HOW[_k] = _base, 'table'
_DEPENDENTS = {}
for _k, _ds in _DEPS.items():
    for _d in _ds:
        _DEPENDENTS.setdefault(_d, set()).add(_k)
_changed = True
while _changed:
    _changed = False
    for _b in BEADS:
        _k = _b['id']
        if HOW[_k] != 'gate' or not _DEPENDENTS.get(_k):
            continue
        _low = min((MS[x] for x in _DEPENDENTS[_k]), key=ORDER.index)
        _new = max(_BASE[_b['group']], _low, key=ORDER.index)
        if ORDER.index(_new) < ORDER.index(MS[_k]):
            PULLED.setdefault(_k, MS[_k])
            MS[_k] = _new
            _changed = True
INVERSIONS = sorted((k, d) for k, ds in _DEPS.items() for d in ds if ORDER.index(MS[d]) > ORDER.index(MS[k]))

# ------------------------------------------------------------------ invariant owners
def _topsecs(text):
    out = set()
    for a, z in re.findall(r'§(\d+)(?:\.\d+[a-z]?)?(?:\s*[–-]\s*§?(\d+))?', text):
        out |= set(range(int(a), int(z) + 1)) if z else {int(a)}
    return out


def _stems(text):
    return {w[:6] for w in re.findall(r'[a-z]{5,}', text.lower())} - {
        'every', 'never', 'which', 'their', 'there', 'where', 'without', 'within', 'state', 'stated', 'carri'}


_ORDER_MS = {m: i for i, m in enumerate(ORDER)}
INV_OWNER = {}
for _k, (_i, _t) in DEF.items():
    if not _k.startswith('INV-') or not sec_of[_i][0].isdigit():
        continue
    _n = int(sec_of[_i][0])
    _st = _stems(re.sub(r'INV-[A-Z0-9-]+', '', _t))
    _best = None
    for _b in BEADS:
        _wps = WP_OF.get(_b['id'], [])
        _secs = set()
        for _w in _wps:
            _secs |= _topsecs(WP[_w]['sections'])
        _gs = refs(_b['title'] + ' ' + _b['done'])['GATE']
        _secs |= {int(REG[g]['sec'].split('.')[0]) for g in _gs if g in REG}
        if _n not in _secs or _b['id'] in NOCODE or _b['id'] in INTEGRATION:
            continue
        _txt = _b['title'] + ' ' + _b['done'] + ' ' + ' '.join(DEF.get(g, (0, ''))[1] for g in _gs)
        _score = (len(_st & _stems(_txt)) + (3 if _k in _txt else 0)
                  + (2 if any(REG.get(g, {}).get('sec', '').split('.')[0] == str(_n) for g in _gs) else 0))
        _key = (-_score, _ORDER_MS[MS[_b['id']]], _b['id'])
        if _best is None or _key < _best[0]:
            _best = (_key, _b['id'])
    if _best:
        INV_OWNER[_k] = _best[1]


def _bead_secs(_b):
    _secs = set()
    for _w in WP_OF.get(_b['id'], []):
        _secs |= _topsecs(WP[_w]['sections'])
    _gs = refs(_b['title'] + ' ' + _b['done'])['GATE']
    return _secs | {int(REG[g]['sec'].split('.')[0]) for g in _gs if g in REG}, _gs


def section_owner(ident, secs, text, allow_nocode=False, fallback=False):
    """Best bead for an item stated in plan sections `secs`: word overlap with the bead's title, done-when text and
    closing gates; ties go to the earliest milestone. With fallback, any bead may own it if overlap >= 2."""
    st = _stems(text)
    best = None
    for pool in ([True], [True, False]) if fallback else ([True],):
        for _b in BEADS:
            if _b['id'] in INTEGRATION or (_b['id'] in NOCODE and not allow_nocode):
                continue
            _s, _gs = _bead_secs(_b)
            insec = bool(secs & _s)
            if not insec and pool == [True]:
                continue
            _txt = _b['title'] + ' ' + _b['done'] + ' ' + ' '.join(DEF.get(g, (0, ''))[1] for g in _gs)
            gsec = {int(REG[g]['sec'].split('.')[0]) for g in _gs if g in REG}
            score = len(st & _stems(_txt)) + (3 if ident in _txt else 0) + (2 if insec else 0) \
                + (3 if secs & gsec else 0)
            if not insec and score < 2:
                continue
            key = (-score, _ORDER_MS[MS[_b['id']]], _b['id'])
            if best is None or key < best[0]:
                best = (key, _b['id'])
        if best:
            break
    return best[1] if best else None


REF_SECS, REF_TXT = {}, {}
for _i, _l in enumerate(L):
    _m = re.match(r'^\| (\d{3}) \| \d \| (.*?) \|', _l)
    if _m and sec_of[_i][0].isdigit():
        REF_SECS.setdefault(int(_m.group(1)), set()).add(int(sec_of[_i][0]))
        REF_TXT[int(_m.group(1))] = _m.group(2)
REF_OWNED = {}
for _c in sorted(set(REFUSAL) | set(REF_SECS)):
    _o = section_owner('REF-%d' % _c, REF_SECS.get(_c, set()), REF_TXT.get(_c) or str(REFUSAL.get(_c, '')),
                       fallback=True)
    if _o:
        REF_OWNED.setdefault(_o, set()).add(_c)
# Curated owners where the word match picks the crate a refusal's next action names rather than the bead that
# raises it (found while building BD-021, 2026-12-02): `fwaste-verify plan check` is BD-008's deliverable (plan
# §57.2 row BD-008), terminal-mark tables are BD-020's ("seeds, truth, mark tables"), and outcome release is BD-108's
# (release coarsening; `gym release` is an M1 verb).
REF_OWNER_OVERRIDE = {540: 'BD-008', 603: 'BD-108', 605: 'BD-020'}
for _c, _o in REF_OWNER_OVERRIDE.items():
    for _owned in REF_OWNED.values():
        _owned.discard(_c)
    REF_OWNED.setdefault(_o, set()).add(_c)
OPEN_REG = {}
for _l in L:
    _m = re.match(r'^\| (OPEN-[A-Z0-9]+-\d+) \| ([\d.]+) \| (.*?) \| (.*?) \| (.*?) \| (.*?) \|$', _l)
    if _m:
        OPEN_REG[_m.group(1)] = _m.groups()
OPEN_OWNED = {}
for _k, _g in OPEN_REG.items():
    _o = section_owner(_k, {int(_g[1].split('.')[0])}, _g[2] + ' ' + _g[5], allow_nocode=True, fallback=True)
    if _o:
        OPEN_OWNED.setdefault(_o, set()).add(_k)

KILL_OWNED = {}
for _k, (_i, _t) in DEF.items():
    if not _k.startswith('KILL-'):
        continue
    _own = set()
    for _b in BEADS:
        for _g in closing_gates(_b['id'], refs(_b['title'] + ' ' + _b['done'])['GATE']):
            _a = due(_b, _g)[0]
            if _a and _k in _a['onfail']:
                _own.add(_b['id'])
    if not _own and sec_of[_i][0].isdigit():
        _o = section_owner(_k, {int(sec_of[_i][0])}, _t, fallback=True)
        _own = {_o} if _o else set()
    for _o in _own:
        KILL_OWNED.setdefault(_o, set()).add(_k)

for _k, _new in {'OPEN-WALL-1': 'BD-122', 'OPEN-WALL-2': 'BD-122'}.items():
    for _v in OPEN_OWNED.values():
        _v.discard(_k)
    OPEN_OWNED.setdefault(_new, set()).add(_k)

# refusal owners reviewed by hand (cod3 review): the gate that defines the refusal owns its implementation
for _c, _new in {712: 'BD-184', 713: 'BD-176'}.items():
    for _v in REF_OWNED.values():
        _v.discard(_c)
    REF_OWNED.setdefault(_new, set()).add(_c)
# reviewed by hand where word overlap picked a weaker owner
for _k, (_old, _new) in {'KILL-MRF-PARTITION': ('BD-090', 'BD-092')}.items():
    if _k in KILL_OWNED.get(_old, set()):
        KILL_OWNED[_old].discard(_k)
        KILL_OWNED.setdefault(_new, set()).add(_k)
INV_OWNER.update({'INV-TWIN-6': 'BD-001', 'INV-TWIN-8': 'BD-004', 'INV-PHYS-1': 'BD-013', 'INV-CELL-1': 'BD-080'})
INV_OWNED = {}
for _k, _o in INV_OWNER.items():
    INV_OWNED.setdefault(_o, set()).add(_k)

GROUP_MS = {'57.2': 'M0', '57.3': 'M1', '57.4': 'M2', '57.5': 'M3/M4', '57.6': 'Part IX'}
dependents = {}
for b in BEADS:
    for d in b['deps']:
        dependents.setdefault(d, []).append(b['id'])
KA_CAP, PX_CAP = 10 ** 6, 10 ** 6


def fence(s):
    return s


def integration_body(b):
    key = b['id']
    slug = key.lower()
    wp = WP_OF[key][0]
    scenario, = re.findall(r'§(57\.\d+)', b['done'].split('§57.22, ')[1])
    if not SUBSEC[scenario][0].startswith(key + ' '):
        raise ValueError('wrong acceptance scenario for ' + key)
    lines = [f"**Plan ID:** {key} · **Milestone:** {MS[key]} · **Work package:** {wp} {WP[wp]['title']}",
             '', '## Deliverable', b['title'], '', '## Done when (closing evidence)', b['done'],
             '', '## Dependencies and the evidence each supplies']
    for dep in b['deps']:
        row = BID[dep]
        lines.append(f"- {dep} {row['title']} — {row['done']}")
    lines += ['', '## Tests (required before closing)', SUBSEC[scenario][1], '',
              f"Register `tests/e2e/{slug}/run.sh` as `e2e:{slug}`. Run `fwaste-gaterun e2e {slug}`.",
              '', SUBSEC['57.22'][1], '', '## Consumers']
    for child in sorted(dependents.get(key, [])):
        lines.append(f"- {child} {BID[child]['title']}")
    if key == 'BD-242':
        lines.append('The release owner checks public and private reproducibility claims separately from milestones.')
    elif key not in dependents:
        lines.append('Dated review only.' if 'nonblocking follow-up' in b['done'] else MS[key] + ' exit review.')
    return '\n'.join(lines) + '\n', refs(''), refs(''), MS[key], [wp], [], []


def bead_body(b):
    row_text = b['title'] + ' ' + b['done']
    r0 = refs(row_text)
    r = refs(row_text)
    gate_text = ''
    for g in sorted(r0['GATE']):
        gate_text += DEF.get(g, (0, ''))[1] + ' ' + REG.get(g, {}).get('arith', '') + ' ' + \
            REG.get(g, {}).get('onfail', '')
    merge(r, refs(gate_text))
    direct_ref = set(r['REF'])
    kws = keywords(b['title'])
    wp_tops = set()
    for w in WP_OF.get(b['id'], []):
        for a_, b_ in re.findall(r'§(\d+)(?:–§?(\d+))?', WP[w]['sections']):
            for n in range(int(a_), int(b_ or a_) + 1):
                wp_tops.add(str(n))
    kw_adrs = []
    for kw in sorted(kws):
        pat = re.compile(r'(?<![A-Za-z0-9_])' + re.escape(kw) + r'(?![A-Za-z0-9_])')
        for a, (li, txt) in DEF.items():
            if not a.startswith('ADR-') or a in r['ADR']:
                continue
            in_scope = sec_of[li][0] in wp_tops
            if pat.search(txt.split('\n')[0]) or (in_scope and pat.search(txt[:600])):
                kw_adrs.append(a)
    for a in sorted(set(kw_adrs))[:10]:
        r['ADR'].add(a)
    # decisions that cite one of this bead's gates
    for a, (li, txt) in DEF.items():
        if a.startswith('ADR-') and any(g in txt for g in r0['GATE']):
            r['ADR'].add(a)
    # the gates' own sections: all decisions when the section is small, else title-word overlap
    gtops = {REG[g]['sec'].split('.')[0] for g in r0['GATE'] if g in REG}
    fallback = not gtops
    if fallback:
        gtops = set(wp_tops)
    words = {w.lower() for w in re.findall(r'[A-Za-z]{5,}', re.sub(r'`[^`]*`', ' ', b['title']))} - {
        'fwaste', 'plus', 'every', 'which', 'their', 'review', 'first', 'stubbed', 'until', 'state', 'tests',
        'fixture', 'fixtures', 'pilot', 'phase', 'level', 'levels', 'model', 'models', 'rules', 'records'}
    stems = {w[:6] for w in words}
    best = set()
    if fallback:
        tot = {}
        for t in gtops:
            for a, (li, txt) in DEF.items():
                if a.startswith('ADR-') and sec_of[li][0] == t:
                    tot[t] = tot.get(t, 0) + sum(1 for w in stems if w in txt.split('\n')[0].lower())
        mx = max(tot.values() or [0])
        best = {t for t, v in tot.items() if v == mx and mx > 0}
    for t in gtops:
        sec_adrs = [a for a, (li, txt) in DEF.items() if a.startswith('ADR-') and sec_of[li][0] == t]
        for a in sec_adrs:
            head = DEF[a][1].split('\n')[0].lower()
            score = sum(1 for w in stems if w in head)
            need = (2 if len(stems) > 3 else 1) if fallback and t not in best else (0 if len(sec_adrs) <= 8 else 1)
            if score >= need:
                r['ADR'].add(a)
    for a in CURATED_ADD.get(b['id'], []):
        r['ADR'].add(a)
    for a in CURATED_DROP.get(b['id'], []):
        r['ADR'].discard(a)
    adr_text = ' '.join(DEF.get(a, (0, ''))[1] for a in r['ADR'])
    r1 = refs(adr_text)
    r['REF'] |= r1['REF']
    r['INV'] |= r1['INV'] | INV_OWNED.get(b['id'], set())
    r['REF'] |= REF_OWNED.get(b['id'], set())
    r['OPEN'] |= OPEN_OWNED.get(b['id'], set())
    r['KILL'] |= KILL_OWNED.get(b['id'], set())
    wps = WP_OF.get(b['id'], [])
    ms = MS[b['id']]
    tags_rev = re.findall(r'[RXEPA]\d\d', ' '.join(re.findall(r'v1\.2 ([^)]*)', b['title'])))
    for x in re.findall(r'\b([XEPA]\d\d)\b', b['title']):
        if b['group'] == '57.6':
            tags_rev.append(x)
    tags_iw = re.findall(r'IW-\d\d', b['title'])
    out = []
    out.append('**Plan ID:** %s · **Milestone:** %s · **Work package:** %s' % (
        b['id'], ms, ', '.join('%s %s' % (w, WP[w]['title']) for w in wps) or '—'))
    secs = sorted({WP[w]['sections'] for w in wps} | {'§' + REG[g]['sec'] for g in r0['GATE'] if g in REG})
    out.append('**Plan sections:** %s · **Source:** COMPREHENSIVE_PLAN_FOR_FRANKEN_WASTE_MANAGEMENT.md v1.2 §57.%s'
               % ('; '.join(secs) or '—', b['group'][-1]))
    out.append('')
    out.append('## Deliverable')
    out.append(b['title'])
    out.append('')
    out.append('## Done when (closing evidence)')
    out.append(b['done'])
    out.append('')
    if b['id'] in PULLED:
        early = sorted(x for x in _DEPENDENTS[b['id']] if ORDER.index(MS[x]) <= ORDER.index(ms))
        out.append('**Scheduled ahead of its gate.** The closing gate is due at %s, but %s, scheduled for %s, '
                   'depends on this bead, so the gate must pass by %s. A gate\'s milestone is a deadline, not a '
                   'start date.' % (PULLED[b['id']], ', '.join(early), ms, ms))
        out.append('')
    out.append('A bead closes only with a `GateRecord` id or KA run id produced by `fwaste-gaterun` and checked '
               'offline by `fwaste-verify` (ADR-VER-05). `fwaste-verify beads audit` reopens closures without one.')
    boot = [t for t in TOOLS if t == b['id'] or b['id'] in ANC[t]]
    pre = [t for t in TOOLS if t not in boot]
    bundle = ('It closes on a hash-addressed evidence bundle under `evidence/bootstrap/%s/`: the exact command, its '
              'ADR-VER-04 log, the source revision and a SHA-256 manifest of those files. When BD-015 closes, the '
              'bundle is imported into the CAS. When BD-028 and BD-021 close, `fwaste-gaterun` reruns the tests from '
              'a clean checkout and issues the `GateRecord`; the BD-022 audit reopens the bead if the rerun fails. '
              'M0 cannot close until every bootstrap closure has its `GateRecord`.' % b['id'])
    if b['id'] == 'BD-000':
        out.append('')
        out.append('**Bootstrap closure (ADR-VER-05 as amended).** The day-1 capture needs no Rust code and must not '
                   'wait for the evidence tools: the mirror chain (BD-001, BD-002) is blocked on it. ' + bundle +
                   ' The rerun verifies the stored bytes against the manifest and the inventory; it never re-fetches.')
        pre = []
    elif boot:
        out.append('')
        out.append('**Bootstrap closure (ADR-VER-05 as amended).** This bead is, or is a prerequisite of, %s, so '
                   'it cannot wait for %s before closing. If BD-028 and BD-021 have already closed when this bead is '
                   'ready, close it through them as usual. Otherwise: ' % (
                       ', '.join('%s (%s)' % (t, TOOLS[t]) for t in boot),
                       'that tool' if len(boot) == 1 else 'those tools') + bundle)
    elif b['id'] in NOCODE:
        out.append('')
        out.append('**Records (ADR-VER-05).** Verify the dated, signed record with its registered command. '
                   'Before BD-028 and BD-021 close, the provisional route also requires the bootstrap bundle '
                   'and a later independent rerun. Do not close on an unsigned record, a self-check or a '
                   'manifest alone. Keep private evidence in the authorized compartment.')
    elif pre:
        out.append('')
        out.append('Closing prerequisites outside the blocking graph: %s. Work may start before they close; this '
                   'bead cannot close until they have. Write tests to the ADR-VER-04 schema from the start so no '
                   'rework is needed.' % ', '.join('%s (%s)' % (t, TOOLS[t]) for t in pre))
    out.append('')
    # context
    out.append('## Why this exists')
    for w in wps:
        d = WP[w]
        a = WPA.get(w)
        out.append('- **%s %s** (%s; crates %s; %s; staff-weeks %s).' % (w, d['title'], d['sections'], d['crates'],
                                                                        d['when'], d['sw']))
        if a and a['delta'].strip() not in ('–', '-', ''):
            out.append('  v1.2 change: %s' % a['delta'])
    for x in tags_rev:
        if x in REVIEW:
            t = REVIEW[x]
            out.append('- **External review %s** — %s. Disposition: %s. %s' % (x, t[1], t[2], t[4]))
    for x in tags_iw:
        if x in IW:
            t = IW[x]
            out.append('- **%s** — %s (lands in %s; proof %s).' % (x, t[1], t[2], t[4]))
    out.append('')
    ptops = sorted({REG[g]['sec'].split('.')[0] for g in r0['GATE'] if g in REG}, key=int)
    if not ptops:
        # Most ADRs first; a tie goes to the section of the bead's first ADR by id. (`r['ADR']` is a set, whose order
        # varies with the hash seed, so without the sort and the second key a tie regenerated differently per run.)
        adr_secs = [sec_of[DEF[a][0]][0] for a in sorted(r['ADR']) if a in DEF and sec_of[DEF[a][0]][0].isdigit()]
        ptops = sorted(set(adr_secs), key=lambda t: (-adr_secs.count(t), adr_secs.index(t)))[:1]
    for t in [t for t in ptops if t in PURPOSE][:2]:
        head, txt = PURPOSE[t]
        out.append('### Section purpose: %s (§%s, verbatim)' % (head.split(' ', 1)[1], t))
        out.append(txt if len(txt) < 2600 else txt[:2600].rsplit('\n', 1)[0] + '\n[…see §%s.1]' % t)
        out.append('')
    codes = []
    for c in re.findall(r'\b([XEPAR]\d\d|J\d+)\b', b['title']):
        if c in CODESEC and c not in codes:
            codes.append(c)
    cited = []
    for n in re.findall(r'§(\d+\.\d+[a-z]?)', b['title'] + ' ' + b['done']) + CURATED_SUBSEC.get(b['id'], []) \
            + (['60.5'] if b['group'] == '57.6' else []):
        if n in SUBSEC and n not in cited and n not in [CODESEC[c][0] for c in codes]:
            cited.append(n)
    for n in cited:
        head, txt = SUBSEC[n]
        out.append('## Plan text cited by this bead: §%s %s (verbatim)' % (n, head))
        out.append(txt if len(txt) < 9000 else txt[:9000].rsplit('\n', 1)[0] + '\n[…continues in §%s]' % n)
        out.append('')
        merge(r, refs(txt))
    for c in codes:
        num, txt = CODESEC[c]
        out.append('## Plan text: §%s %s (verbatim)' % (num, c))
        out.append(txt if len(txt) < 9000 else txt[:9000].rsplit('\n', 1)[0] + '\n[…truncated; see §%s]' % num)
        out.append('')
        merge(r, refs(txt))
        direct_ref |= {c for c in refs(txt)['REF']
                       if not any(c in v for k, v in REF_OWNED.items() if k != b['id'])}
    if b['id'] == 'BD-024':
        r['KA'] |= set(KA)
    r['KA'] -= CURATED_KA_DROP.get(b['id'], set())
    direct_ref |= CURATED_DIRECT_REF.get(b['id'], set()) | REF_OWNED.get(b['id'], set())
    for k in r['KA']:
        for t in KA.get(k, []):
            direct_ref |= refs(t)['REF']
    # gates
    if r0['GATE']:
        out.append('## Closing gates (verbatim from the plan)')
        for g in sorted(r0['GATE']):
            reg, ms_g = due(b, g)
            fed = g in NONCLOSING.get(b['id'], ())
            if fed:
                out.append('### %s — fed by this bead; closed by %s' % (
                    g, ', '.join(x['id'] for x in BEADS if g in refs(x['title'] + ' ' + x['done'])['GATE']
                                 and g not in NONCLOSING.get(x['id'], ()))))
            if reg and arm_ms(g, reg) != ms_g:
                out.append('### %s — this bead\'s part is due at %s; register row: class `%s`, due at %s, rung %s, '
                           '§%s' % (g, ms_g, reg['cls'], arm_ms(g, reg), reg['rung'], reg['sec']))
                out.append('- Pass arithmetic: %s' % reg['arith'])
                out.append('- On fail: %s' % reg['onfail'])
            elif reg:
                out.append('### %s — class `%s`, milestone %s, rung %s, §%s' % (g, reg['cls'], ms_g, reg['rung'],
                                                                              reg['sec']))
                out.append('- Pass arithmetic: %s' % reg['arith'])
                out.append('- On fail: %s' % reg['onfail'])
            else:
                out.append('### %s' % g)
            others = [a for a in REGARM.get(g, []) if a is not reg]
            for a in others:
                out.append('- Other arm (%s; class `%s`, milestone %s): %s' % (a['label'], a['cls'], arm_ms(g, a),
                                                                           a['arith']))
            if reg and reg['cls'] == 'cap' and g not in NONCLOSING.get(b['id'], ()):
                kill, trig = cap_fail(reg)
                if kill:
                    out.append('- **If this cap gate fails** (ADR-VER-08: a cap gate never blocks its milestone): '
                               'store the failing `GateRecord`. If the failure also meets %s\'s own trigger (%s), apply '
                               'its fallback with the preserved and withdrawn outputs (ADR-KILL-04). A failure short of '
                               'that trigger is a failed cap: the capability does not ship as passed and the kill is '
                               'not invoked. Either way the milestone record states the outcome and this bead may close '
                               'on that record. Both paths are tested below.' % (kill, trig or 'see its definition'))
                else:
                    out.append('- **If this cap gate fails** (ADR-VER-08: a cap gate never blocks its milestone): '
                               'the register\'s on-fail behaviour applies (%s). Store the failing `GateRecord` and '
                               'state that behaviour in the milestone record; this bead may close on that record. The '
                               'failure path is tested below.' % reg['onfail'])
            if g in DEF:
                out.append('')
                out.append(DEF[g][1])
            out.append('')
    other_gates = sorted(r['GATE'] - r0['GATE'])
    if other_gates:
        out.append('Related gates mentioned by these definitions: ' + ', '.join(other_gates) + '.')
        out.append('')
    # decisions
    adrs = sorted(a for a in r['ADR'] if a in DEF)
    if adrs:
        out.append('## Governing decisions (verbatim)')
        for a in adrs:
            out.append('*(%s, §%s)*' % (a, sec_of[DEF[a][0]][1]))
            out.append(DEF[a][1])
            out.append('')
    invs = sorted(x for x in r['INV'] if x in DEF)
    if invs:
        own = sorted(x for x in invs if INV_OWNER.get(x) == b['id'])
        out.append('## Invariants')
        if own:
            out.append('This bead owns the property tests for %s (the plan states each once, in its section\'s '
                       'invariants list); the others below are cited by its decisions and must not be broken.'
                       % ', '.join(own) if len(own) < len(invs) else
                       'This bead owns the property tests for these invariants (the plan states each once, in its '
                       'section\'s invariants list).')
        for x in invs:
            out.append(DEF[x][1])
        out.append('')
    refs_ = sorted(x for x in r['REF'] if x in REFUSAL)
    d_refs = [c for c in refs_ if c in direct_ref]
    c_refs = [c for c in refs_ if c not in direct_ref]
    r['REF_DIRECT'] = set(d_refs)
    for lst, head in [(d_refs, '## Refusals this bead implements (named by its gates, known answers or plan text)'),
                      (c_refs, '## Refusals in its governing decisions (respect at this boundary; '
                               'raised where the decision is implemented)')]:
        if lst:
            out.append(head)
            out.append('| Code | Exit | Condition → next action |')
            out.append('|---|---|---|')
            for c in lst:
                out.append('| FWASTE-REF-%d | %s | %s |' % (c, REFUSAL[c][0], REFUSAL[c][1]))
            out.append('')
        out.append('Exit codes: 2 usage, 3 refused by rule, 4 evidence insufficient, 5 missing input or snapshot, '
                   '6 infeasible, 7 not authorized, 8 verification failure, 9 outcome unknown.')
        out.append('')
    kas = sorted(x for x in r['KA'] if x in KA)
    if kas:
        out.append('## Known answers (exact fixtures; a correction is a new revision, ADR-VER-06)')
        out.append(KINTRO_EARLY.get('K.1', ''))
        if len(kas) > KA_CAP and b['id'] != 'BD-024':
            kas = kas[:KA_CAP]
        notes = []
        for k in kas:
            for t in KA[k]:
                if t.startswith('- **Units restatement') and t not in notes:
                    notes.append(t)
        out += notes
        for k in kas:
            for t in KA[k]:
                if not t.startswith('- **Units restatement'):
                    out.append(t)
        out.append('')
    pxs = sorted(x for x in r['PX'] if x in PX)
    if pxs:
        out.append('## Planted exploits (each needs a matched positive control)')
        out.append(KINTRO_EARLY.get('K.3', ''))
        for k in pxs[:PX_CAP]:
            out.append(PX[k])
        out.append('')
    ors = sorted(x for x in (r0['OR'] or r['OR']) if x in ORC)
    if ors:
        out.append('## Exact oracles (Appendix K.6)')
        out.append(KINTRO_EARLY.get('K.6', ''))
        for k in ors:
            out.append(ORC[k])
        out.append('')
    pbs = sorted(x for x in r['PB'] if x in PB)
    if pbs or b['id'] == 'BD-104':
        out.append('## Positive-baseline fixtures (Appendix K.6)')
        for k in sorted(PB):
            out.append(PB[k])
        out.append('')
    for fam, title in [('KILL', 'Kills and fallbacks'), ('OPEN', 'Open items (owner, due, degraded behaviour)'),
                       ('BL', 'Baselines')]:
        ids = sorted(x for x in r[fam] if x in ROWS)
        if not ids:
            continue
        out.append('## ' + title)
        for x in ids:
            for sec, h, row in ROWS[x]:
                out.append('- §%s `%s`' % (sec, h.strip('| ')))
                out.append('  ' + row)
            if fam == 'KILL' and x in DEF:
                out.append('')
                out.append(DEF[x][1])
                out.append('')
        out.append('')
    sk = []
    for kw in sorted(kws):
        pat = re.compile(r'(?<![A-Za-z0-9_])' + re.escape(kw) + r'(?![A-Za-z0-9_])')
        for item in SKETCH:
            names = re.findall(r'(?:struct|enum|trait|type)\s+([A-Za-z0-9_]+)', item.split('\n')[0])
            if kw in names and item not in sk:
                sk.append(item)
    if sk:
        out.append('## Type sketches (DESIGN, from the plan)')
        out.append('```rust')
        tot = 0
        for item in sk:
            if tot > 6000:
                break
            out.append(item)
            tot += len(item)
        out.append('```')
        out.append('')
    # neighbours
    nearby = []
    tops = {re.sub(r'[§ ]', '', s).split('.')[0].split(',')[0] for s in secs}
    for a, (sec, t) in ADRIDX.items():
        if sec.split('.')[0] in tops and a not in adrs:
            nearby.append('%s (§%s): %s' % (a, sec, t))
    if nearby:
        out.append('## Neighbouring decisions in the same sections (titles only)')
        for x in nearby[:25]:
            out.append('- ' + x)
        out.append('')
    if b['id'] in CURATED_NOTES:
        out.append('## Polishing notes (bead review, 2026-12-01)')
        out.append(CURATED_NOTES[b['id']])
        out.append('')
    # deps
    out.append('## Dependencies')
    if b['deps']:
        out.append('Blocked by:')
        for d in b['deps']:
            out.append('- %s — %s' % (d, BID[d]['title'][:160]))
    else:
        out.append('Blocked by: nothing (startable).')
    if dependents.get(b['id']):
        out.append('Unblocks:')
        for d in dependents[b['id']]:
            out.append('- %s — %s' % (d, BID[d]['title'][:160]))
    out.append('')
    return '\n'.join(out), r, r0, ms, wps, tags_rev, tags_iw


# ------------------------------------------------------------------ tests section


TEST_KINDS = [
    ('Property', r'INV-|round-trip|round trip|conserv|residual', 'conservation and round-trip properties over generated '
     'inputs with shrinking'),
    ('Metamorphic', r'metamorphic|invarian|changes cash by \$0|relabel', 'invariance under the transforms the gate '
     'names'),
    ('Golden artifact', r'envelope|robot-docs|schema|receipt|FMT-|golden|card', 'goldens for envelopes, schemas, '
     'cards and receipts this bead emits'),
    ('Fuzz', r'parser|dialect|adapter|UTF-16|cp1252|import|ingest', 'parsers and dialect rules fuzzed with the known '
     'defect corpus as seeds'),
    ('Compile-fail', r'compile-fail|Compile-fail|cannot be set|no setter|type-level', 'type-level prohibitions '
     'proved by trybuild-style tests'),
    ('Fault injection', r'crash|idempot|retry|lost ACK|partial|exactly-once|killed', 'lost ACK, killed worker and '
     'partial-write cases'),
    ('Determinism', r'replay|determinis|bitwise|LabRuntime|seed', 'replay at the declared determinism class'),
]


def tests_section(b, r, r0, body=''):
    out = ['## Tests (required before closing)']
    kind = NOCODE.get(b['id'])
    slug = b['id'].lower()
    if kind == 'capture':
        out += ['- An independent inventory, `tools/week1_capture/inventory.toml`, is committed before the capture runs: '
                'every source and query on the enumerated list, every GHGRP HH/TT table-year 2010–2023 with its '
                'expected row count, LMOP files and history, EIP RY2024, EFOM, RIMOM, SWIS and ECHO. Compare the '
                'capture revision with the pinned `evidence/bootstrap/BD-000/inventory.toml`.',
                '- `bash tests/e2e/gate-data-01/bd-000.sh week1-20261201` must check the capture against that '
                'inventory, not against its own '
                'file list: every inventory item is present; every WARC re-hashes to the SHA-256 manifest; every '
                'response parses offline with a success status, its declared length and the expected row count; '
                'the external anchor (signed tag or RFC 3161 token) verifies; every timestamp is ≤ 2026-12-31. It '
                'never re-fetches.',
                '- Negative controls that must fail: an omitted table-year, a truncated response, a manifest entry '
                'whose hash does not match, and a timestamp after 2026-12-31.',
                '- Logs: each step emits the ADR-VER-04 fields (run id, step, command, exit code, envelope digest, '
                'duration, refusal codes, next actions), with per-file details (path, expected and actual SHA-256, '
                'size, timestamp, verdict) added; a missing or mismatched item prints its inventory row.']
    elif kind == 'owner':
        out += [('- Owner work, no product code. Evidence is the filing itself: a dated, signed record with the '
                 'upstream filing reference, committed beside the plan; a response or checkpoint alone does not '
                 'close this bead.' if b['id'] == 'BD-152' else
                 '- Owner work, no product code. Verify both signed checkpoint outcomes with `fwaste-verify` '
                 'under authorization. Keep each private record out of git and build syncs.'),
                *(['- The filing record lists UA-FA-WM-01..18, all 18 present exactly once, each with its '
                   'upstream cross-reference (mining FD-FA-nn, aggregates UA-FA-n/UA-AGG-n); a check fails on a '
                   'missing, duplicated or unreferenced ask.'] if b['id'] == 'BD-152' else []),
                '- Any code it triggers lands in the dependent beads with their own tests.']
    elif kind == 'docs':
        out += ['- `xtask check-agents-md` parses AGENTS.md and README.md and runs all `sh check` commands on a '
                'clean checkout under `fwaste-gaterun`. Exercise the other commands through the tests in §57.71. '
                'Log one ADR-VER-04 line per command.',
                '- A planted broken command, or a command missing from a crate that exists, must fail the check '
                'with a runnable next action.']
    elif kind == 'decision':
        out += ['- The decision record is a registry entry with its inputs, scores, criterion and date; '
                '`fwaste-verify` checks that every input it cites resolves to a stored artifact.',
                '- A planted record citing a missing artifact must fail verification.']
    else:
        if r['KA']:
            ks = sorted(x for x in r['KA'] if x in KA)
            if b['id'] == 'BD-024':
                out.append('- **Unit (registry):** every row and revision of Appendix K (quoted above) loads and validates against '
                           'the Appendix H registry schema; editing a stored revision is refused (REF-538); the smoke '
                           'subset in "Done when" runs exactly. Other rows run in the beads that own their modules '
                           '(K.5 matrix).')
            else:
                out.append('- **Unit (known answers):** one test per KA row (%s). Compute in integer or rational '
                           'arithmetic from the unrounded inputs and compare at the precision the row states: to the '
                           'µg, the cent or the printed digit (§50, rung KA). An identity stated as exact is asserted '
                           'exactly; a stated tolerance (for example ±$0.01) or typed verdict (for example '
                           '`ScreenOnly`) is asserted as stated; full-precision behaviour is tested separately. Every '
                           'corrected revision also runs its rev-1 negative fixture and must reject it.'
                           % ', '.join('KA-WST-' + k for k in ks))
            st = [k for k in ks if any(t.startswith('- **Units restatement') for t in KA.get(k, []))]
            if st:
                out.append('- **Unit (units and revision):** for %s the amount assertion carries its unit explicitly: '
                           '"/t" and "t/cy" are short tons under the Units restatement rev 2, so a reading in metric '
                           'tonnes fails. Selecting the active revision is a separate assertion: a stale revision '
                           'is refused even when its amount matches.' % ', '.join('KA-WST-' + k for k in st))
        cs = sorted(r.get('REF_DIRECT', set()))
        if cs:
            out.append('- **Unit (refusals):** for each code (%s) a test that triggers it and asserts the exit code, '
                       'the refusal code in the envelope and a runnable next action.'
                       % ', '.join('REF-%d' % c for c in cs))
        cx = sorted(x for x in r['REF'] if x in REFUSAL and x not in r.get('REF_DIRECT', set()))
        if cx:
            out.append('- **Boundary (context refusals):** where this bead\'s inputs or outputs can reach a context '
                       'refusal (%s), a test shows the refusal propagates unchanged with its next action, never '
                       'swallowed or rewritten.' % ', '.join('REF-%d' % c for c in cx))
        if r['INV']:
            out.append('- **Property tests (invariants):** %s, each over generated inputs with shrinking; a planted '
                       'violation must be caught.' % ', '.join(sorted(r['INV'])))
        if r['PX'] or r['OR'] or r['PB']:
            _px = sorted('PX-WST-' + x for x in r['PX'])
            _or = sorted('OR-WST-' + x if not str(x).startswith('OR-') else x for x in r['OR'])
            out.append('- **Scorer fixtures:** %s.' % '; '.join(
                ([('the planted exploits this bead carries (%s) are refused or lose, each with its matched positive '
                   'control promoted' % ', '.join(_px))] if _px else []) +
                ([('the exact oracles it carries (%s) are matched exactly or within their certified error'
                   % ', '.join(_or))] if _or else []) +
                (['the positive-baseline fixtures it carries win where the plan says they should'] if r['PB'] else [])))
        out.append('- **Unit (types and edge cases):** constructors reject invalid states; serialization round-trips '
                   'are byte-identical; exact values cross the wire as decimal strings.')
        kinds = [(k, why) for k, pat, why in TEST_KINDS if re.search(pat, body)
                 and not (k == 'Property' and r['INV']) and k not in CURATED_NO_KINDS.get(b['id'], ())]
        if kinds:
            out.append('- **Further test kinds that apply (ADR-VER-03 taxonomy):** ' + '; '.join(
                '%s — %s' % kw for kw in kinds) + '.')
        cg = closing_gates(b['id'], r0['GATE'])
        _sl = [('tests/e2e/%s%s/%s.sh' % (g.lower(), ('-' + arm_slug(due(b, g)[0])) if len(REGARM.get(g, [])) > 1
                                          and arm_slug(due(b, g)[0]) else '', slug)) for g in cg]
        suite = '`, `'.join(_sl) if _sl else 'tests/e2e/%s/run.sh' % slug
        if len(_sl) > 1:
            out.append('- **e2e suites:** one script per closing gate (%s), each with that gate\'s own fixtures and '
                       'pass line; a pass of one gate\'s script never stands in for another\'s.' % ', '.join(cg))
        _cmds = sorted({c for g in cg for c in re.findall(r'Command: `([^`]+)`', DEF.get(g, (0, ''))[1])})
        if b['id'] in BOOT and b['id'] != 'BD-030' and 'BD-030' not in ANC.get(b['id'], set()):
            out.append('- **Before the verb registry:** no `fwaste` verb exists until BD-030 generates the CLI, so '
                       'this bead\'s e2e script drives the crate through its library and test entry points%s. The '
                       'CLI adapter checks join the gate suite once BD-030 lands.' % (
                           (' (the gate command: `%s`)' % '`, `'.join(_cmds)) if _cmds else ''))
        out.append('- **e2e:** `%s` drives the real verbs end to end (no mocks for components that exist; '
                   'stubs only at an out-of-process boundary, labelled). Each step logs one JSON line per ADR-VER-04: '
                   'run id, step, command, exit code, envelope digest, duration, refusal codes, next actions. A failing '
                   'step prints its last envelope and the refusal\'s next action. Logs are stored as CAS artifacts. '
                   '%s Scripts signal only processes they started (ADR-VER-04).' % (suite, (
                       'Until BD-028 closes, this bootstrap bead runs the script directly (`bash %s`) and keeps the '
                       'run in its evidence bundle; afterwards the script joins its gate\'s suite under '
                       '`fwaste-gaterun e2e`.' % suite) if b['id'] in BOOT else (
                       'Gate suites run under `fwaste-gaterun e2e`; when several beads close one gate arm, each adds '
                       'its own script to that arm\'s suite.')))
    gs = closing_gates(b['id'], r0['GATE'])
    for g in gs:
        reg = due(b, g)[0]
        if not reg or reg['cls'] != 'cap':
            continue
        kill, trig = cap_fail(reg)
        if kill and b['id'] in BOOT:
            out.append('- **Cap failure paths (%s):** a planted failure that meets %s\'s trigger (%s) is recorded '
                       'in the evidence bundle as a failed cap naming the kill, and one between the trigger and the '
                       'pass line (where they differ) is recorded as a failed cap without the kill. The full drill '
                       '(the fallback runs, preserved outputs verify offline, withdrawn outputs are refused) needs '
                       'components built by later beads; it runs in GATE-KILL-01\'s suite once they exist, not '
                       'before this bootstrap bead closes.' % (g, kill, trig or 'see its definition'))
        elif kill:
            out.append('- **Cap failure paths (%s):** (a) plant a failure that meets %s\'s trigger (%s): its fallback '
                       'runs, its preserved outputs verify offline, its withdrawn outputs are refused with their '
                       'refusal code, and the outcome is written to the milestone record (ADR-KILL-04, GATE-KILL-01); '
                       '(b) where the trigger is narrower than the pass line, plant a failure between the two: it is '
                       'recorded as a failed cap and the kill is not invoked.' % (g, kill, trig or 'see its definition'))
        else:
            out.append('- **Cap failure path (%s):** plant a failure: the on-fail behaviour (%s) is applied and '
                       'written to the milestone record, and the milestone is not blocked (ADR-VER-08).'
                       % (g, reg['onfail']))
    if b['id'] in BOOT:
        out.append('- **Bootstrap evidence:** the bundle under `evidence/bootstrap/%s/` (command, ADR-VER-04 log, '
                   'source revision, SHA-256 manifest) verifies with `shasum -a 256 -c` in a workspace that has '
                   'neither `fwaste-gaterun` nor the ledger; a tampered log or a missing file fails it.' % b['id'])
    if gs:
        out.append('- **Gate run:** %s on a clean checkout, then `fwaste-verify` offline on each resulting '
                   '`GateRecord`%s.' % (', '.join(
                       '`fwaste-gaterun gate %s --arm %s`' % (g, arm_slug(due(b, g)[0]))
                       if len(REGARM.get(g, [])) > 1 and arm_slug(due(b, g)[0]) else '`fwaste-gaterun gate %s`' % g
                       for g in gs), '. For this bootstrap bead the run is deferred until BD-028 and BD-021 close; '
                       'M0 requires it, this bead\'s closure does not' if b['id'] in BOOT else ''))
    out.append('')
    return '\n'.join(out)


# ------------------------------------------------------------------ context blocks (bead review round 3)
def _norm(t):
    return re.sub(r'\s+', ' ', t).strip()


def _probes(lines):
    return [_norm(x)[:70] for x in lines if len(_norm(x)) >= 40]


def _strip_refusal_tables(lines):
    """Drop refusal tables (their codes are rendered per bead from Appendix I); keep everything else."""
    out, i = [], 0
    while i < len(lines):
        if lines[i].startswith('|'):
            j = i
            while j < len(lines) and lines[j].startswith('|'):
                j += 1
            block = lines[i:j]
            data = [x for x in block[2:]] if len(block) > 2 else []
            if data and all(re.match(r'^\| \d{3} \| \d \|', x) for x in data):
                i = j
                continue
            out += block
            i = j
            continue
        out.append(lines[i])
        i += 1
    return out


SUBS_BY_TOP = {}
for _i, _l in enumerate(L):
    _m = re.match(r'^### ((\d+)\.(\d+[a-z]?)) (.*)$', _l)
    if _m and 8 <= int(_m.group(2)) <= 49 and _m.group(3) != '1':
        _j = _i + 1
        while _j < len(L) and not _ishead(L[_j]):
            _j += 1
        _t = _m.group(4)
        if re.match(r'(Decisions|Known answers)', _t) or (_t.startswith('Gates') and 'does not claim' not in _t):
            continue
        SUBS_BY_TOP.setdefault(int(_m.group(2)), []).append((_m.group(1), _t, L[_i + 1:_j]))

HOME = {}
for _b in BEADS:
    _k = _b['id']
    _h = set()
    for _g in closing_gates(_k, refs(_b['title'] + ' ' + _b['done'])['GATE']):
        _a = due(_b, _g)[0]
        if _a:
            _h.add(int(_a['sec'].split('.')[0]))
    for _x in INV_OWNED.get(_k, set()) | KILL_OWNED.get(_k, set()):
        if _x in DEF and sec_of[DEF[_x][0]][0].isdigit():
            _h.add(int(sec_of[DEF[_x][0]][0]))
    for _x in OPEN_OWNED.get(_k, set()):
        _h.add(int(OPEN_REG[_x][1].split('.')[0]))
    _h |= {int(x) for x in re.findall(r'§(\d+)', _b['title'] + ' ' + _b['done'])}
    _gated = bool(closing_gates(_k, refs(_b['title'] + ' ' + _b['done'])['GATE']))
    _h = {x for x in _h if 8 <= x <= 49}
    if not _h and not _gated:
        _ws = set()
        for _w in WP_OF.get(_k, []):
            _ws |= {x for x in _topsecs(WP[_w]['sections']) if 8 <= x <= 49}
        if len(_ws) == 1:
            _h = _ws
        elif _ws:
            _st = _stems(_b['title'] + ' ' + _b['done'])
            _sc = sorted(((len(_st & _stems(' '.join(t + ' ' + ' '.join(body) for n, t, body in SUBS_BY_TOP.get(x, [])))),
                           -x), x) for x in _ws)
            _h = {_sc[-1][1]}
    HOME[_k] = CURATED_HOME.get(_k, _h)

APPX_D = []
_start = [i for i, l in enumerate(L) if l.startswith('## Appendix D')][0]
_i = _start + 1
while _i < len(L) and not L[_i].startswith('## '):
    _m = re.match(r'^\*\*(D\.\d+) (.*?)\*\*', L[_i])
    if _m:
        _j = _i + 1
        while _j < len(L) and not L[_j].startswith('## ') and not re.match(r'^\*\*D\.\d+ ', L[_j]):
            _j += 1
        _blk = '\n'.join(L[_i:_j]).strip()
        APPX_D.append((_m.group(1), refs(_m.group(2))['KA'], {int(x) for x in re.findall(r'§(\d+)', _m.group(2))},
                       _blk))
        _i = _j
        continue
    _i += 1
EROW = {}
for _l in L:
    _m = re.match(r'^\| (E\d{3}) \| (.*) \|$', _l)
    if _m:
        EROW[_m.group(1)] = _m.group(2)
APPX_H = {}
_start = [i for i, l in enumerate(L) if l.startswith('## Appendix H')][0]
_i = _start + 1
while _i < len(L) and not L[_i].startswith('## '):
    _m = re.match(r'^\*\*(H\.\d+) ', L[_i])
    if _m:
        _j = _i + 1
        while _j < len(L) and not L[_j].startswith('## ') and not re.match(r'^\*\*H\.\d+ ', L[_j]):
            _j += 1
        APPX_H[_m.group(1)] = '\n'.join(L[_i:_j]).strip()
        _i = _j
        continue
    _i += 1
CURATED_H = {'BD-008': sorted(APPX_H), 'BD-030': ['H.1'], 'BD-001': ['H.2'], 'BD-014': ['H.3'], 'BD-024': ['H.4'],
             'BD-028': ['H.5'], 'BD-009': ['H.6']}
KINTRO = {}
for _i, _l in enumerate(L):
    _m = re.match(r'^### (K\.\d) ', _l)
    if _m:
        _j = _i + 1
        while _j < len(L) and not L[_j].startswith('- **') and not _ishead(L[_j]) \
                and not (L[_j].startswith('|') and _m.group(1) != 'K.5'):
            _j += 1
        if _m.group(1) == 'K.5':
            while _j < len(L) and not _ishead(L[_j]):
                _j += 1
        KINTRO[_m.group(1)] = '\n'.join(L[_i + 1:_j]).strip()


def context_blocks(b, r, body):
    out = []
    have = _norm(body)
    for n in sorted(HOME.get(b['id'], ())):
        add = []
        for num, t, lines in SUBS_BY_TOP.get(n, []):
            lines = _strip_refusal_tables(lines)
            pr = _probes(lines)
            if not pr or sum(1 for x in pr if x in have) / len(pr) >= 0.5:
                continue
            add += ['### §%s %s' % (num, t), '\n'.join(lines).strip(), '']
        if add:
            out += ['## Home section §%d: design text not quoted above (verbatim; DESIGN where marked)' % n, ''] + add
    ds = [(d, blk) for d, kas, secs, blk in APPX_D
          if b['id'] != 'BD-024' and ((kas & r['KA']) or (secs & HOME.get(b['id'], set())))]
    ds = [(d, blk) for d, blk in ds if _norm(blk)[:70] not in have]
    if ds:
        out += ['## Math (Appendix D, verbatim)'] + [blk for d, blk in ds] + ['']
    es = sorted(e for e in set(re.findall(r'\b(E\d{3})\b', body)) if e in EROW)
    if es:
        out += ['## Evidence rows cited (Appendix J; truncated as in the plan, full rows in `MOR_CASE.md`)']
        out += ['- **%s** %s' % (e, EROW[e]) for e in es] + ['']
    hs = [h for h in CURATED_H.get(b['id'], []) if h in APPX_H]
    if hs:
        out += ['## Registry schema (Appendix H, DESIGN)'] + [APPX_H[h] for h in hs] + ['']
    if b['id'] in {'BD-024', 'BD-025', 'BD-114'} and 'K.5' in KINTRO:
        out += ['## The M1 KA-to-module matrix (Appendix K.5)', KINTRO['K.5'], '']
    return ('\n'.join(out) + '\n') if out else ''


# ------------------------------------------------------------------ assemble spec
PRI = {'Week 1': 0, 'M0': 1, 'M1': 1, 'M1.5': 2, 'M2': 2, 'M3': 3, 'M4': 4}
spec = dict(beads=[], epics=[], milestones=[])
gate_closer = {}
for b in BEADS:
    if b['id'] in INTEGRATION:
        body, r, r0, ms, wps, tr, ti = integration_body(b)
    else:
        body, r, r0, ms, wps, tr, ti = bead_body(b)
        body += '\n' + context_blocks(b, r, body)
        body += '\n' + tests_section(b, r, r0, body)
    body += ('\n## Provenance\nCompiled from plan v1.2 (2026-11-30). The plan text governs: if this bead and the '
             'plan disagree, fix the bead. IDs (BD-, GATE-, ADR-, REF-, KA-) are the plan\'s and never reused.\n')
    cg = closing_gates(b['id'], r0['GATE'])
    for g in cg:
        gate_closer.setdefault((g, due(b, g)[1]), []).append(b['id'])
    acc = []
    for g in cg:
        reg = due(b, g)[0]
        acc.append('%s%s%s' % (g, (' (%s)' % reg['label']) if reg and reg['label'] else '',
                               (': ' + reg['arith']) if reg else ''))
        if reg and reg['cls'] == 'cap':
            kill, trig = cap_fail(reg)
            acc.append(('Or, if %s fails (ADR-VER-08): the failing GateRecord is stored; %s\'s fallback is applied '
                        'with preserved and withdrawn outputs only if its trigger is met (%s), otherwise the failed cap '
                        'is recorded without the kill' % (g, kill, trig or 'see its definition')) if kill else
                       ('Or, if %s fails (ADR-VER-08): the failing GateRecord and the on-fail behaviour (%s) are '
                        'recorded in the milestone record' % (g, reg['onfail'])))
    acc.append('Done when: ' + b['done'])
    kind = NOCODE.get(b['id'])
    acc.append({
        'capture': 'verify_manifest passes against the independently pinned inventory, negative controls fail, and '
                   'the anchored manifest verifies offline; fwaste-gaterun reruns it before M0 closes',
        'owner': 'A dated, signed-off owner record exists and fwaste-verify resolves it' + (
            '; UA-FA-WM-01..18 each present once with its cross-reference' if b['id'] == 'BD-152' else ''),
        'decision': 'The decision record cites only stored artifacts and fwaste-verify resolves every citation',
        'docs': 'xtask check-agents-md passes on a clean checkout and fails on a planted broken command',
    }.get(kind) or ('Tests above pass with ADR-VER-04 logs; the bootstrap evidence bundle verifies offline; the '
                    'fwaste-gaterun rerun GateRecord is required before M0 closes' if b['id'] in BOOT else
                    'Unit, property and e2e tests above pass with ADR-VER-04 logs; GateRecord verified by '
                    'fwaste-verify'))
    exitg = any(a and a['cls'] == 'exit' and arm_ms(g, a) == m for g in cg for a, m in [due(b, g)])
    pri = PRI.get(ms, 2)
    if ms in ('M1', 'M2') and not exitg and b['group'] != '57.6':
        pri += 1
    labels = ['ms-' + ms.lower().replace(' ', '').replace('.', '_')] + [w.lower() for w in wps]
    labels += ['review-' + x.lower() for x in tr] + [x.lower() for x in ti]
    if b['id'] in INTEGRATION:
        labels.append('integration-test' if INTEGRATION[b['id']][1] == 'companion test' else 'integration')
        if priority := re.search(r' · P([0-4]) · ', b['done']):
            pri = int(priority[1])
    if b['group'] == '57.6':
        labels.append('part-ix')
    if exitg:
        labels.append('exit-gate')
    title = re.sub(r'`', '', b['title'])
    title = re.sub(r' \((?:v1\.2 [^()]*|IW-\d\d[^()]*)\)', '', title).strip()
    if len(title) > 190:
        title = title[:187].rsplit(' ', 1)[0] + '…'
    title = '%s %s' % (b['id'], title)
    Path(OUT + 'desc/%s.md' % b['id']).write_text(body, encoding="utf-8")
    spec['beads'].append(dict(id=b['id'], title=title, priority=min(pri, 4), labels=labels, wps=wps, ms=ms,
                              deps=b['deps'], acceptance=acc, gates=cg, size=len(body),
                              est=int(round(sum(float(x) for x in re.findall(r'\d+(?:\.\d+)?', WP[wps[0]]['sw']))
                                            * 2400 / max(1, sum(1 for v in WP_OF.values() if wps[0] in v))))))

# estimates: each package's §56.1a total (staff-weeks x 2400 min) split over its beads, remainders spread so the
# package sums exactly (reserve weeks stay outside)
for w in WP:
    mine = sorted((x for x in spec['beads'] if x['wps'][0] == w and x['id'] not in INTEGRATION), key=lambda x: x['id'])
    tot = int(round(float(WPA[w]['total']) * 2400))
    q, r = divmod(tot, max(1, len(mine)))
    for i, x in enumerate(mine):
        x['est'] = q + (1 if i < r else 0)

reserve = next(line for line in L if line.startswith('| Integration and review reserve '))
available = dict(zip(('M0', 'M1', 'M2', 'M3', 'M4'), (40 * int(n) for n in reserve.split('|')[2:7])))
for x in spec['beads']:
    if x['id'] in INTEGRATION:
        hours, _ = INTEGRATION[x['id']]
        x['est'] = hours * 60
        available['M1' if x['ms'] == 'M1.5' else x['ms']] -= hours
if min(available.values()) < 0:
    raise ValueError(f'integration reserve overrun in hours {available}')
print('remaining integration hours', available)
print('estimate minutes', sum(x['est'] for x in spec['beads']), '= staff-weeks',
      sum(x['est'] for x in spec['beads']) / 2400)

# epics (work packages)
for w, d in WP.items():
    a = WPA.get(w, {})
    kids = sorted(k for k, v in WP_OF.items() if w in v)
    body = ['**Work package:** %s — %s' % (w, d['title']), '',
            '- Sections: %s' % d['sections'], '- Crates: %s' % d['crates'], '- When: %s' % d['when'],
            '- Staff-weeks (plan §56.1): %s' % d['sw']]
    if a:
        body.append('- Allocation by stage (§56.1a): M0 %s · M1–M1.5 %s · M2 %s · M3 %s · M4 %s · total %s'
                    % (a['m0'], a['m1'], a['m2'], a['m3'], a['m4'], a['total']))
        body.append('- v1.2 delta: %s' % a['delta'])
    hours = sum(INTEGRATION[k][0] for k in kids if k in INTEGRATION)
    if hours:
        body.append(f'- Additional work charged to the §56.1a integration reserve in §57.21 totals {hours} h.')
    body += ['', '## Child beads'] + ['- %s — %s' % (k, BID[k]['title'][:150]) for k in kids]
    body += ['', 'The epic closes when every child bead is closed with verified evidence. Budget rule (§56.1a): '
             'every staff-week is counted once; 22 reserve weeks sit outside the work packages.']
    Path(OUT + 'desc/%s.md' % w).write_text('\n'.join(body) + '\n', encoding="utf-8")
    spec['epics'].append(dict(id=w, title='%s %s' % (w, re.sub(r'`', '', d['title'])), kids=kids))

# milestones
ms_text = {}
cur = None
for i, l in enumerate(L):
    if l.startswith('### 55.2'):
        cur = 'start'
        continue
    if cur and l.startswith('### 55.3'):
        break
    if cur:
        m = re.match(r'^\*\*(Week 1|M0|M1\.5|M1|M2|M3|M4)\b', l)
        if m:
            cur = m.group(1)
        ms_text.setdefault(cur, []).append(l)
rules = []
on = False
for l in L:
    if l.startswith('### 55.3'):
        on = True
        continue
    if on and l.startswith('## '):
        break
    if on:
        rules.append(l)
MS_ACCEPT = [
    'Every exit gate listed has a GateRecord from an independent fwaste-gaterun rerun, verified offline by '
    'fwaste-verify',
    'Every cap gate has a passing GateRecord, or a failing GateRecord with its disposition recorded in the milestone '
    'record: the invoked kill (preserved and withdrawn outputs) or the on-fail behaviour listed',
    'Every OPEN item due at this milestone is resolved, or re-dated with a reason and its degraded behaviour',
    'fwaste-verify beads audit reports no closed bead without evidence']
prev = None
SMS = {b['id']: b['ms'] for b in spec['beads']}
PULLED_AT = {}
for msn, date in [('M0', '2027-02-28'), ('M1', '2027-05-31'), ('M1.5', '2027-08-31'), ('M2', '2027-11-30'),
                  ('M3', '2028-05-31'), ('M4', '2028-11-30')]:
    mss = (msn, 'Week 1') if msn == 'M0' else (msn,)
    arms = [(g, a, arm_ms(g, a)) for g, al in REGARM.items() for a in al if arm_ms(g, a) in mss]
    exits = sorted(g + (' (%s)' % a['label'] if a['label'] else '') for g, a, m in arms if a['cls'] == 'exit')
    caps = sorted(g + (' (%s)' % a['label'] if a['label'] else '') for g, a, m in arms if a['cls'] == 'cap')
    AR = {g + (' (%s)' % a['label'] if a['label'] else ''): (g, a, m) for g, a, m in arms}
    who = (lambda x: gate_closer.get((AR[x][0], AR[x][2]), []))
    pulls = []
    for g, al in sorted(REGARM.items()):
        for a in al:
            m = arm_ms(g, a)
            if a['cls'] != 'exit' or m not in ORDER or ORDER.index(m) <= ORDER.index(msn):
                continue
            _all = gate_closer.get((g, m), [])
            cl = [c for c in _all if c in PULLED and SMS.get(c) in mss]
            if cl and all(ORDER.index(SMS.get(c, 'M4')) <= ORDER.index(msn) for c in _all):
                x = g + (' (%s)' % a['label'] if a['label'] else '')
                pulls.append((x, a, m, cl))
                PULLED_AT[x] = msn
    closers = sorted({c for x in exits + caps for c in who(x)} | {c for p in pulls for c in p[3]})
    own = sorted(b['id'] for b in spec['beads'] if (b['ms'] == msn or (msn == 'M0' and b['ms'] == 'Week 1'))
                 and b['id'] not in closers
                 and 'nonblocking follow-up' not in BID[b['id']]['done']
                 and not (b['gates'] and all((due(BID[b['id']], g)[0] or {}).get('cls') in ('review', 'monitor')
                                             for g in b['gates'])))
    body = ['**Milestone %s exit** (TARGET date %s).' % (msn, date), '', '## What the milestone delivers (§55.2)']
    body += ms_text.get(msn, ['(see §55.2)'])
    body += ['', '## Exit gates (every one needs a GateRecord from an independent fwaste-gaterun rerun)']
    for g in exits:
        body.append('- %s — %s (closed by %s)%s' % (g, AR[g][1]['arith'], ', '.join(who(g) or ['NO BEAD']), (
            '; already required at %s by the §55.3 deadline rule, rerun here' % PULLED_AT[g]) if g in PULLED_AT else ''))
    for x, a, m, cl in pulls:
        body.append('- %s — %s (closed by %s; the register milestone is %s, but beads due here depend on %s, so '
                    'the gate must pass by this milestone: §55.3 deadline rule)' % (
                        x, a['arith'], ', '.join(cl), m, ', '.join(cl)))
    if not exits and not pulls:
        body.append('No §51 exit rows. The §55.2 decision still requires evidence.')
    acceptance = MS_ACCEPT.copy()
    if msn == 'M4':
        books = ('Verify the pinned posting and receipts, or the recorded KILL-FA-BRIDGE decision with '
                 'signed workpaper bundles. Only the first supports a posting claim.')
        body.append(books)
        acceptance.append(books)
    if caps:
        body += ['', '## Cap gates (ADR-VER-08: evaluated at this milestone and never blocking it; a failure '
                 'invokes the named kill when the kill\'s own trigger is met, or the register\'s degraded behaviour, '
                 'and is announced in the milestone record)']
        for g in caps:
            body.append('- %s — %s (closed by %s). On fail: %s.' % (g, AR[g][1]['arith'],
                                                                  ', '.join(who(g) or ['NO BEAD']),
                                                                  AR[g][1]['onfail'].rstrip('.')))
    revs = sorted((g, a['arith']) for g, a, m in arms if a['cls'] in ('review', 'monitor'))
    if revs:
        body += ['', '## Review and monitor entries measured from this milestone (never prerequisites; '
                 'FWASTE-REF-540)'] + ['- %s — %s' % x for x in revs]
    due_open = sorted(k for k, g in OPEN_REG.items() if (re.findall(r'\bM\d(?:\.5)?\b', g[4]) or [''])[0] == msn)
    if due_open:
        body += ['', '## OPEN items due at this milestone (§54; resolve, or re-date with a reason and the degraded '
                 'behaviour)']
        body += ['- %s (§%s, owner %s): %s Degraded behaviour: %s. Bead: %s.' % (
            k, OPEN_REG[k][1], OPEN_REG[k][3], OPEN_REG[k][2].rstrip('?.') + ('?' if OPEN_REG[k][2].endswith('?')
                                                                              else '.'),
            OPEN_REG[k][5].rstrip('.'), ', '.join(o for o, v in OPEN_OWNED.items() if k in v) or 'none') for k in due_open]
    body += ['', '## How to close this bead',
             '1. Every exit gate above has a GateRecord from an independent `fwaste-gaterun` rerun on a clean '
             'checkout; `fwaste-verify` passes on each offline.',
             '2. Every cap gate has been evaluated: a passing GateRecord, or a failing one with the invoked kill '
             '(preserved and withdrawn outputs) or degraded behaviour recorded.',
             '3. Every OPEN item due at this milestone is resolved or re-dated with a reason and a degraded '
             'behaviour.',
             '4. `fwaste-verify beads audit` reports no closed bead without evidence.',
             '5. The milestone record (gates, narrowing, OPEN re-dates) is stored as a CAS artifact and cited in '
             'the close reason.'] + (['6. Every bootstrap bead (%s) has its `fwaste-gaterun` rerun `GateRecord` '
                                      '(ADR-VER-05 bootstrap).' % ', '.join(sorted(BOOT))] if msn == 'M0' else [])
    if own:
        body += ['', '## Other beads scheduled for this milestone (closed with their own evidence)']
        body += ['- %s — %s' % (k, BID[k]['title'][:150]) for k in own]
    if msn == 'M1' and 'K.5' in KINTRO:
        body += ['', '## Delivery budget: the M1 KA-to-module matrix (Appendix K.5)', KINTRO['K.5']]
    body += ['', '## Milestone rules (§55.3)'] + rules
    if msn == 'M0':
        body += ['', 'Week 1 work (BD-000, the day-1 capture) precedes M0; the LMOP information-collection approval '
                 'expires 2026-12-31.']
    Path(OUT + 'desc/%s.md' % msn).write_text('\n'.join(body) + '\n', encoding="utf-8")
    spec['milestones'].append(dict(id=msn, title='Milestone %s exit (%s)' % (msn, date), deps=sorted(set(closers) | set(own)),
                                   prev=prev, exits=exits, early_exits=[p[0] for p in pulls], caps=caps,
                                   acceptance=acceptance))
    prev = msn

Path(OUT + 'spec.json').write_text(json.dumps(spec, indent=1), encoding="utf-8")
sizes = sorted(b['size'] for b in spec['beads'])
print('beads', len(spec['beads']), 'epics', len(spec['epics']), 'milestones', len(spec['milestones']))
print('size min/median/max', sizes[0], sizes[len(sizes) // 2], sizes[-1], 'total', sum(sizes))
print('unassigned to WP', [b['id'] for b in spec['beads'] if not b['wps']])
print('multi WP', [(b['id'], b['wps']) for b in spec['beads'] if len(b['wps']) > 1])
print('gates w/o def', sorted({g for g, _ in gate_closer if g not in DEF}))
print('gates w/o reg', sorted({g for g, _ in gate_closer if g not in REG}))
print('exit/cap arms w/o closer', sorted((g, a['label']) for g, al in REGARM.items() for a in al
                                          if a['cls'] in ('exit', 'cap') and not gate_closer.get((g, arm_ms(g, a)))))
print('milestone exits', {m['id']: len(m['exits']) for m in spec['milestones']})
print('additional §55.3 exits', {m['id']: m['early_exits'] for m in spec['milestones'] if m['early_exits']})
print('invariants without an owner', sorted(k for k in DEF if k.startswith('INV-') and k not in INV_OWNER))
print('refusal codes without an owner', sorted(c for c in set(REFUSAL) | set(REF_SECS)
                                               if not any(c in v for v in REF_OWNED.values())))
print('kills without an owner', sorted(k for k in DEF if k.startswith('KILL-')
                                     and not any(k in v for v in KILL_OWNED.values())))
print('OPEN items without an owner', sorted(k for k in OPEN_REG if not any(k in v for v in OPEN_OWNED.values())))
print('pulled earlier', PULLED)
print('remaining milestone inversions', INVERSIONS)
print('ms dist', {m: sum(1 for b in spec['beads'] if b['ms'] == m) for m in PRI})
print('KA keys', len(KA), 'PX', len(PX), 'OR', len(ORC), 'PB', len(PB), 'REF', len(REFUSAL), 'DEF', len(DEF))
for g in ['GATE-FA-01', 'GATE-FA-02', 'GATE-CAP-01', 'GATE-CAP-02', 'GATE-SCOPE-HAZ-01', 'GATE-KILL-01', 'GATE-ACCT-01']:
    print(g, REG.get(g, {}).get('cls'), gate_milestone(g))
