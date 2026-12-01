"""Milestone = when closing evidence is due, pulled earlier by earlier dependents (gate milestones are deadlines)."""
p = 'gen.py'
s = open(p).read()


def rep(old, new, cnt=1):
    global s
    assert s.count(old) == cnt, (s.count(old), old[:90])
    s = s.replace(old, new)


start = s.index("    # milestone = when the bead's closing evidence is due:")
end = s.index("        ms = base\n", start) + len("        ms = base\n")
s = s[:start] + """    ms = MS[b['id']]
""" + s[end:]

rep("""for _x in list(_DEPS):
    _anc(_x)
""", """for _x in list(_DEPS):
    _anc(_x)

# ---- milestone assignment (pre-pass over all beads)
# 1. explicit "(Mx)" / "at Mx" in the done-when text: the earliest one, fixed;
# 2. else the closing gates' milestone when the done-when text closes whole gates (not an arm, harness, dry run,
#    first pass or checkpoint), never earlier than the §57 table the bead is listed in;
# 3. else the table's milestone.
# A gate's milestone is a deadline: a gate-derived milestone is pulled earlier, never below the table, when a
# bead scheduled earlier depends on this one.
_BASE = {'57.2': 'M0', '57.3': 'M1', '57.4': 'M2', '57.5': 'M3', '57.6': 'M2'}
MS, HOW, PULLED = {}, {}, {}
for _b in BEADS:
    _k, _base = _b['id'], _BASE[_b['group']]
    _ann = [x or y for x, y in re.findall(r'\\((M\\d(?:\\.5)?)\\)|\\bat (M\\d(?:\\.5)?)\\b', _b['done'])]
    _gm = [x for x in (gate_milestone(g)[0] for g in
                       closing_gates(_k, refs(_b['title'] + ' ' + _b['done'])['GATE'])) if x in ORDER]
    _q = re.search(r'\\barms?\\b|harness|dry run|first pass|checkpoint|on the M\\d|decision recorded', _b['done'])
    if _ann:
        MS[_k], HOW[_k] = min(_ann, key=ORDER.index), 'explicit'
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
""")

rep("""    out.append('## Done when (closing evidence)')
    out.append(b['done'])
    out.append('')""", """    out.append('## Done when (closing evidence)')
    out.append(b['done'])
    out.append('')
    if b['id'] in PULLED:
        early = sorted(x for x in _DEPENDENTS[b['id']] if ORDER.index(MS[x]) <= ORDER.index(ms))
        out.append('**Scheduled ahead of its gate.** The closing gate is due at %s, but %s, scheduled for %s, '
                   'depends on this bead, so the gate must pass by %s. A gate\\'s milestone is a deadline, not a '
                   'start date.' % (PULLED[b['id']], ', '.join(early), ms, ms))
        out.append('')""")
rep("""print('ms dist',""", """print('pulled earlier', PULLED)
print('remaining milestone inversions', INVERSIONS)
print('ms dist',""")
open(p, 'w').write(s)
print('patched')
