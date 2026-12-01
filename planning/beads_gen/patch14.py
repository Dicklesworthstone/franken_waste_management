"""Coverage fixes (bead review round 2): refusal codes and OPEN items get owning beads, kill definitions are shown
in full, milestone beads list the OPEN items due at them, two orphan ADRs are attached."""
p = 'gen.py'
s = open(p).read()


def rep(old, new, cnt=1):
    global s
    assert s.count(old) == cnt, (s.count(old), old[:100])
    s = s.replace(old, new)


# 1. orphan ADRs
rep('''CURATED_DIRECT_REF = {'BD-012': {101, 141}}''', '''CURATED_DIRECT_REF = {'BD-012': {101, 141}}
for _k, _v in {'BD-099': ['ADR-GYM-10'], 'BD-103': ['ADR-GYM-10'], 'BD-128': ['ADR-MKT-03']}.items():
    CURATED_ADD.setdefault(_k, []).extend(_v)''')

# 2. generic section owner; refusal codes and OPEN items
rep('''# reviewed by hand where word overlap picked a weaker owner''', '''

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
            if _b['id'] in NOCODE and not allow_nocode:
                continue
            _s, _gs = _bead_secs(_b)
            insec = bool(secs & _s)
            if not insec and pool == [True]:
                continue
            _txt = _b['title'] + ' ' + _b['done'] + ' ' + ' '.join(DEF.get(g, (0, ''))[1] for g in _gs)
            score = len(st & _stems(_txt)) + (3 if ident in _txt else 0) + (2 if insec else 0)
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
    _m = re.match(r'^\\| (\\d{3}) \\| \\d \\| (.*?) \\|', _l)
    if _m and sec_of[_i][0].isdigit():
        REF_SECS.setdefault(int(_m.group(1)), set()).add(int(sec_of[_i][0]))
        REF_TXT[int(_m.group(1))] = _m.group(2)
REF_OWNED = {}
for _c in sorted(set(REFUSAL) | set(REF_SECS)):
    _o = section_owner('REF-%d' % _c, REF_SECS.get(_c, set()), REF_TXT.get(_c) or str(REFUSAL.get(_c, '')),
                       fallback=True)
    if _o:
        REF_OWNED.setdefault(_o, set()).add(_c)
OPEN_REG = {}
for _l in L:
    _m = re.match(r'^\\| (OPEN-[A-Z0-9]+-\\d+) \\| ([\\d.]+) \\| (.*?) \\| (.*?) \\| (.*?) \\| (.*?) \\|$', _l)
    if _m:
        OPEN_REG[_m.group(1)] = _m.groups()
OPEN_OWNED = {}
for _k, _g in OPEN_REG.items():
    _o = section_owner(_k, {int(_g[1].split('.')[0])}, _g[2] + ' ' + _g[5], allow_nocode=True, fallback=True)
    if _o:
        OPEN_OWNED.setdefault(_o, set()).add(_k)

# reviewed by hand where word overlap picked a weaker owner''')
rep('''    r['INV'] |= r1['INV'] | INV_OWNED.get(b['id'], set())
''', '''    r['INV'] |= r1['INV'] | INV_OWNED.get(b['id'], set())
    r['REF'] |= REF_OWNED.get(b['id'], set())
    r['OPEN'] |= OPEN_OWNED.get(b['id'], set())
''')
rep('''    direct_ref |= CURATED_DIRECT_REF.get(b['id'], set())''',
    '''    direct_ref |= CURATED_DIRECT_REF.get(b['id'], set()) | REF_OWNED.get(b['id'], set())''')

# 3. kill definitions in full
rep('''        for x in ids:
            for sec, h, row in ROWS[x]:
                out.append('- §%s `%s`' % (sec, h.strip('| ')))
                out.append('  ' + row)
        out.append('')''', '''        for x in ids:
            for sec, h, row in ROWS[x]:
                out.append('- §%s `%s`' % (sec, h.strip('| ')))
                out.append('  ' + row)
            if fam == 'KILL' and x in DEF:
                out.append('')
                out.append(DEF[x][1])
                out.append('')
        out.append('')''')

# 4. milestone beads list the OPEN items due at them
rep('''    body += ['', '## How to close this bead',''', '''    due = sorted(k for k, g in OPEN_REG.items() if (re.findall(r'\\bM\\d(?:\\.5)?\\b', g[4]) or [''])[0] == msn)
    if due:
        body += ['', '## OPEN items due at this milestone (§54; resolve, or re-date with a reason and the degraded '
                 'behaviour)']
        body += ['- %s (§%s, owner %s): %s Degraded behaviour: %s. Bead: %s.' % (
            k, OPEN_REG[k][1], OPEN_REG[k][3], OPEN_REG[k][2].rstrip('?.') + ('?' if OPEN_REG[k][2].endswith('?')
                                                                              else '.'),
            OPEN_REG[k][5].rstrip('.'), ', '.join(o for o, v in OPEN_OWNED.items() if k in v) or 'none') for k in due]
    body += ['', '## How to close this bead',''')
rep('''print('pulled earlier', PULLED)''', '''print('refusal codes without an owner', sorted(c for c in set(REFUSAL) | set(REF_SECS)
                                               if not any(c in v for v in REF_OWNED.values())))
print('OPEN items without an owner', sorted(k for k in OPEN_REG if not any(k in v for v in OPEN_OWNED.values())))
print('pulled earlier', PULLED)''')
open(p, 'w').write(s)
print('patched')
