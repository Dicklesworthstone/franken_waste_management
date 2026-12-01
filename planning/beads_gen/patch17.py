"""Self-containment (bead review round 3): each bead carries its home section's design text (verdicts on method,
semantics, types, verbs, what it does not claim), the Appendix K introductions, the Appendix D math blocks for its
KAs, the Appendix J evidence rows it cites and the Appendix H registry schema it owns."""
p = 'gen.py'
s = open(p).read()


def rep(old, new, cnt=1):
    global s
    assert s.count(old) == cnt, (s.count(old), old[:100])
    s = s.replace(old, new)


rep('''CURATED_SUBSEC = {'BD-050': ['47.4'], 'BD-052': ['47.4'], 'BD-054': ['47.4']}''',
    '''CURATED_SUBSEC = {'BD-050': ['47.4'], 'BD-052': ['47.4'], 'BD-054': ['47.4'], 'BD-152': ['49.4'],
                  'BD-150': ['49.3']}''')

rep('''# ------------------------------------------------------------------ assemble spec''', '''# ------------------------------------------------------------------ context blocks (bead review round 3)
def _norm(t):
    return re.sub(r'\\s+', ' ', t).strip()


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
            if data and all(re.match(r'^\\| \\d{3} \\| \\d \\|', x) for x in data):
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
    _m = re.match(r'^### ((\\d+)\\.(\\d+[a-z]?)) (.*)$', _l)
    if _m and 8 <= int(_m.group(2)) <= 49 and _m.group(3) != '1':
        _j = _i + 1
        while _j < len(L) and not L[_j].startswith('#'):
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
    _h |= {int(x) for x in re.findall(r'§(\\d+)', _b['title'] + ' ' + _b['done'])}
    _h = {x for x in _h if 8 <= x <= 49}
    if not _h:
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
    HOME[_k] = _h

APPX_D = []
_start = [i for i, l in enumerate(L) if l.startswith('## Appendix D')][0]
_i = _start + 1
while _i < len(L) and not L[_i].startswith('## '):
    _m = re.match(r'^\\*\\*(D\\.\\d+) (.*?)\\*\\*', L[_i])
    if _m:
        _j = _i + 1
        while _j < len(L) and not L[_j].startswith('## ') and not re.match(r'^\\*\\*D\\.\\d+ ', L[_j]):
            _j += 1
        _blk = '\\n'.join(L[_i:_j]).strip()
        APPX_D.append((_m.group(1), refs(_m.group(2))['KA'], {int(x) for x in re.findall(r'§(\\d+)', _m.group(2))},
                       _blk))
        _i = _j
        continue
    _i += 1
EROW = {}
for _l in L:
    _m = re.match(r'^\\| (E\\d{3}) \\| (.*) \\|$', _l)
    if _m:
        EROW[_m.group(1)] = _m.group(2)
APPX_H = {}
_start = [i for i, l in enumerate(L) if l.startswith('## Appendix H')][0]
_i = _start + 1
while _i < len(L) and not L[_i].startswith('## '):
    _m = re.match(r'^\\*\\*(H\\.\\d+) ', L[_i])
    if _m:
        _j = _i + 1
        while _j < len(L) and not L[_j].startswith('## ') and not re.match(r'^\\*\\*H\\.\\d+ ', L[_j]):
            _j += 1
        APPX_H[_m.group(1)] = '\\n'.join(L[_i:_j]).strip()
        _i = _j
        continue
    _i += 1
CURATED_H = {'BD-008': sorted(APPX_H), 'BD-030': ['H.1'], 'BD-001': ['H.2'], 'BD-014': ['H.3'], 'BD-024': ['H.4'],
             'BD-028': ['H.5'], 'BD-009': ['H.6']}
KINTRO = {}
for _i, _l in enumerate(L):
    _m = re.match(r'^### (K\\.\\d) ', _l)
    if _m:
        _j = _i + 1
        while _j < len(L) and not L[_j].startswith('- **') and not L[_j].startswith('#') \\
                and not (L[_j].startswith('|') and _m.group(1) != 'K.5'):
            _j += 1
        if _m.group(1) == 'K.5':
            while _j < len(L) and not L[_j].startswith('#'):
                _j += 1
        KINTRO[_m.group(1)] = '\\n'.join(L[_i + 1:_j]).strip()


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
            add += ['### §%s %s' % (num, t), '\\n'.join(lines).strip(), '']
        if add:
            out += ['## Home section §%d: design text not quoted above (verbatim; DESIGN where marked)' % n, ''] + add
    ds = [(d, blk) for d, kas, secs, blk in APPX_D
          if b['id'] != 'BD-024' and ((kas & r['KA']) or (secs & HOME.get(b['id'], set())))]
    ds = [(d, blk) for d, blk in ds if _norm(blk)[:70] not in have]
    if ds:
        out += ['## Math (Appendix D, verbatim)'] + [blk for d, blk in ds] + ['']
    es = sorted(e for e in set(re.findall(r'\\b(E\\d{3})\\b', body)) if e in EROW)
    if es:
        out += ['## Evidence rows cited (Appendix J; truncated as in the plan, full rows in `MOR_CASE.md`)']
        out += ['- **%s** %s' % (e, EROW[e]) for e in es] + ['']
    hs = [h for h in CURATED_H.get(b['id'], []) if h in APPX_H]
    if hs:
        out += ['## Registry schema (Appendix H, DESIGN)'] + [APPX_H[h] for h in hs] + ['']
    if b['id'] == 'BD-024' and 'K.5' in KINTRO:
        out += ['## The M1 KA-to-module matrix (Appendix K.5)', KINTRO['K.5'], '']
    return ('\\n'.join(out) + '\\n') if out else ''


# ------------------------------------------------------------------ assemble spec''')
rep('''    body, r, r0, ms, wps, tr, ti = bead_body(b)
    body += '\\n' + tests_section(b, r, r0, body)''', '''    body, r, r0, ms, wps, tr, ti = bead_body(b)
    body += '\\n' + context_blocks(b, r, body)
    body += '\\n' + tests_section(b, r, r0, body)''')

# Appendix K introductions in their sections
rep('''        out.append('## Known answers (exact fixtures; a correction is a new revision, ADR-VER-06)')''',
    '''        out.append('## Known answers (exact fixtures; a correction is a new revision, ADR-VER-06)')
        out.append(KINTRO_EARLY.get('K.1', ''))''')
rep('''        out.append('## Planted exploits (each needs a matched positive control)')''',
    '''        out.append('## Planted exploits (each needs a matched positive control)')
        out.append(KINTRO_EARLY.get('K.3', ''))''')
rep('''        out.append('## Exact oracles (Appendix K.6)')''', '''        out.append('## Exact oracles (Appendix K.6)')
        out.append(KINTRO_EARLY.get('K.6', ''))''')
rep('''# ------------------------------------------------------------------ bead body''', '''KINTRO_EARLY = {}
for _i, _l in enumerate(L):
    _m = re.match(r'^### (K\\.[136]) ', _l)
    if _m:
        _j = _i + 1
        while _j < len(L) and not L[_j].startswith('- **') and not L[_j].startswith('#') and not L[_j].startswith('|'):
            _j += 1
        KINTRO_EARLY[_m.group(1)] = '\\n'.join(L[_i + 1:_j]).strip() + '\\n'

# ------------------------------------------------------------------ bead body''')

# M1 milestone carries the K.5 delivery budget
rep('''    body += ['', '## Milestone rules (§55.3)'] + rules''', '''    if msn == 'M1' and 'K.5' in KINTRO:
        body += ['', '## Delivery budget: the M1 KA-to-module matrix (Appendix K.5)', KINTRO['K.5']]
    body += ['', '## Milestone rules (§55.3)'] + rules''')
open(p, 'w').write(s)
print('patched')
