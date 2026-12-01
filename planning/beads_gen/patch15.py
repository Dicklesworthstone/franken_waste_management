"""Refusal rows tagged by review id (not a Part numeral) were dropped; kills reach the beads whose gates fail into
them, else a section owner."""
p = 'gen.py'
s = open(p).read()


def rep(old, new, cnt=1):
    global s
    assert s.count(old) == cnt, (s.count(old), old[:100])
    s = s.replace(old, new)


rep(r"""    m = re.match(r'^\| (\d{3}) \| (\d) \| (.*) \| ([IVX]+) \|$', l)""",
    r"""    m = re.match(r'^\| (\d{3}) \| (\d) \| (.*) \| ([IVX]+|review|[A-Z]\d+|[A-Z]-[A-Z]\d+) \|$', l)""")
rep('''# reviewed by hand where word overlap picked a weaker owner''', '''KILL_OWNED = {}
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

# reviewed by hand where word overlap picked a weaker owner''')
rep('''    r['OPEN'] |= OPEN_OWNED.get(b['id'], set())
''', '''    r['OPEN'] |= OPEN_OWNED.get(b['id'], set())
    r['KILL'] |= KILL_OWNED.get(b['id'], set())
''')
rep('''print('OPEN items without an owner',''', '''print('kills without an owner', sorted(k for k in DEF if k.startswith('KILL-')
                                     and not any(k in v for v in KILL_OWNED.values())))
print('OPEN items without an owner',''')
open(p, 'w').write(s)
print('patched')
