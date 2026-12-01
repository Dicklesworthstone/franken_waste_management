"""Every section invariant gets one owning bead (bead review round 2: 76 of 86 invariants reached no bead)."""
p = 'gen.py'
s = open(p).read()


def rep(old, new, cnt=1):
    global s
    assert s.count(old) == cnt, (s.count(old), old[:100])
    s = s.replace(old, new)


_anchor = [l for l in open('gen.py').read().split('\n') if l.startswith('INVERSIONS = sorted(')][0] + '\n'
rep(_anchor, _anchor + '''
# ------------------------------------------------------------------ invariant owners
def _topsecs(text):
    out = set()
    for a, z in re.findall(r'§(\\d+)(?:\\.\\d+[a-z]?)?(?:\\s*[–-]\\s*§?(\\d+))?', text):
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
        if _n not in _secs:
            continue
        _txt = _b['title'] + ' ' + _b['done'] + ' ' + ' '.join(DEF.get(g, (0, ''))[1] for g in _gs)
        _score = (len(_st & _stems(_txt)) + (3 if _k in _txt else 0)
                  + (2 if any(REG.get(g, {}).get('sec', '').split('.')[0] == str(_n) for g in _gs) else 0))
        _key = (-_score, _ORDER_MS[MS[_b['id']]], _b['id'])
        if _best is None or _key < _best[0]:
            _best = (_key, _b['id'])
    if _best:
        INV_OWNER[_k] = _best[1]
INV_OWNED = {}
for _k, _o in INV_OWNER.items():
    INV_OWNED.setdefault(_o, set()).add(_k)
''')
rep('''    r['INV'] |= r1['INV']
''', '''    r['INV'] |= r1['INV'] | INV_OWNED.get(b['id'], set())
''')
rep('''    invs = sorted(x for x in r['INV'] if x in DEF)
    if invs:
        out.append('## Invariants')''', '''    invs = sorted(x for x in r['INV'] if x in DEF)
    if invs:
        own = sorted(x for x in invs if INV_OWNER.get(x) == b['id'])
        out.append('## Invariants')
        if own:
            out.append('This bead owns the property tests for %s (the plan states each once, in its section\\'s '
                       'invariants list); the others below are cited by its decisions and must not be broken.'
                       % ', '.join(own) if len(own) < len(invs) else
                       'This bead owns the property tests for these invariants (the plan states each once, in its '
                       'section\\'s invariants list).')''')
rep('''print('pulled earlier', PULLED)''', '''print('invariants without an owner', sorted(k for k in DEF if k.startswith('INV-') and k not in INV_OWNER))
print('pulled earlier', PULLED)''')
open(p, 'w').write(s)
print('patched')
