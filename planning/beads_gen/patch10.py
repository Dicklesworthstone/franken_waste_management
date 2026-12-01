"""Fresh-eyes review fixes (2026-12-01): gate milestones, closing vs fed gates, milestone assignment, Week 1 gates
in M0, bootstrap closure, estimates from summed staff-weeks, no truncated lists."""
p = 'gen.py'
s = open(p).read()


def rep(old, new, cnt=1):
    global s
    assert s.count(old) == cnt, (s.count(old), old[:90])
    s = s.replace(old, new)


# 1. "(M1 dry run; M2 exit)" is an M2 exit gate
rep("""    t = m.group(1) if m else ''
    for pat, ms in""", """    t = m.group(1) if m else ''
    full = re.search(r'\\*\\*GATE-[A-Z0-9-]+ \\(([^)]*)\\)', d)
    ex = re.search(r'\\b(M\\d(?:\\.5)?) exit\\b', full.group(1)) if full else None
    if ex:
        return ex.group(1), full.group(1)
    for pat, ms in""")

# 2. gates a bead feeds but does not close
rep("CURATED_DROP = {'BD-011': ['ADR-SUB-06']}", """CURATED_DROP = {'BD-011': ['ADR-SUB-06']}
# gates named in a bead's done-when text that the bead feeds but does not close (fresh-eyes review)
NONCLOSING = {'BD-002': {'GATE-DATA-01'}, 'BD-111': {'GATE-GYM-05'}, 'BD-035': {'GATE-AGENT-01'}}
ORDER = ['Week 1', 'M0', 'M1', 'M1.5', 'M2', 'M3', 'M4']
TOOLS = {'BD-028': '`fwaste-gaterun`', 'BD-021': '`fwaste-verify`',
         'BD-023': 'the e2e harness and ADR-VER-04 log schema', 'BD-022': 'the bead-closure audit'}


def closing_gates(bid, gates):
    return sorted(g for g in gates if g not in NONCLOSING.get(bid, ()))""")

# 3. milestone assignment
rep("""    ms = GROUP_MS[b['group']]
    gm = [gate_milestone(g)[0] for g in r0['GATE']]
    if 'M1.5' in b['done'] or (gm and all(x == 'M1.5' for x in gm)):
        ms = 'M1.5'
    if b['group'] == '57.6':
        m = re.search(r'\\((M\\d)\\)', b['done'])
        ms = m.group(1) if m else 'M2'
    if b['group'] == '57.5':
        ms = 'M4' if b['id'] in ('BD-153',) else 'M3'
    if b['id'] in ('BD-000', 'BD-001', 'BD-002'):
        ms = 'Week 1'
""", """    # milestone = when the bead's closing evidence is due:
    # explicit "(Mx)"/"at Mx" in its done-when text (earliest), else its closing gates' milestone when the
    # done-when text closes whole gates, else the §57 table it is listed in
    base = {'57.2': 'M0', '57.3': 'M1', '57.4': 'M2', '57.5': 'M3', '57.6': 'M2'}[b['group']]
    ann = [x or y for x, y in re.findall(r'\\((M\\d(?:\\.5)?)\\)|\\bat (M\\d(?:\\.5)?)\\b', b['done'])]
    gm = [x for x in (gate_milestone(g)[0] for g in closing_gates(b['id'], r0['GATE'])) if x in ORDER]
    qualified = re.search(r'\\barms?\\b|harness|dry run|first pass|checkpoint|on the M\\d|decision recorded',
                          b['done'])
    if ann:
        ms = min(ann, key=ORDER.index)
    elif gm and all(x == 'Week 1' for x in gm):
        ms = 'Week 1'
    elif gm and not qualified:
        ms = max(base, min(gm, key=ORDER.index), key=ORDER.index)
    else:
        ms = base
""")

# 4. bootstrap closure instead of a circular closing prerequisite
rep("""    if b['id'] not in ('BD-010', 'BD-011', 'BD-012', 'BD-015', 'BD-021', 'BD-028', 'BD-023', 'BD-022'):
        out.append('')
        out.append('Closing prerequisites outside the blocking graph: BD-028 (`fwaste-gaterun`), BD-021 '
                   '(`fwaste-verify`), BD-023 (e2e harness and ADR-VER-04 log schema) and BD-022 (bead-closure '
                   'audit). Work may start before they close; this bead cannot close until they have. Write tests to '
                   'the ADR-VER-04 schema from the start so no rework is needed.')""",
    """    boot = [t for t in TOOLS if t == b['id'] or b['id'] in ANC[t]]
    pre = [t for t in TOOLS if t not in boot]
    if boot:
        out.append('')
        out.append('**Bootstrap closure (ADR-VER-05 as amended).** This bead is, or is a prerequisite of, %s, so '
                   'it cannot wait for that tool before closing. It closes on its own recorded test run: the command, '
                   'its ADR-VER-04 logs and the source revision are stored as CAS artifacts. When BD-028 and BD-021 '
                   'close, `fwaste-gaterun` reruns those tests from a clean checkout and issues its `GateRecord`; the '
                   'BD-022 audit reopens the bead if the rerun fails. M0 cannot close until every bootstrap closure '
                   'has its `GateRecord`.' % ', '.join('%s (%s)' % (t, TOOLS[t]) for t in boot))
    if pre:
        out.append('')
        out.append('Closing prerequisites outside the blocking graph: %s. Work may start before they close; this '
                   'bead cannot close until they have. Write tests to the ADR-VER-04 schema from the start so no '
                   'rework is needed.' % ', '.join('%s (%s)' % (t, TOOLS[t]) for t in pre))""")
rep("""# ------------------------------------------------------------------ bead body""",
    """# ------------------------------------------------------------------ bead body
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
""")

# 5. closing-gates section marks fed gates
rep("""            if reg:
                out.append('### %s — class `%s`, milestone %s, rung %s, §%s' % (g, reg['cls'], ms_g, reg['rung'],
                                                                              reg['sec']))""",
    """            fed = g in NONCLOSING.get(b['id'], ())
            if fed:
                out.append('### %s — fed by this bead; closed by %s' % (
                    g, ', '.join(x['id'] for x in BEADS if g in refs(x['title'] + ' ' + x['done'])['GATE']
                                 and g not in NONCLOSING.get(x['id'], ()))))
            if reg:
                out.append('### %s — class `%s`, milestone %s, rung %s, §%s' % (g, reg['cls'], ms_g, reg['rung'],
                                                                              reg['sec']))""")

# 6. tests and spec use closing gates only; no truncated lists
rep("""        suite = ('tests/e2e/%s/%s.sh' % (sorted(r0['GATE'])[0].lower(), slug)) if r0['GATE'] else \\""",
    """        cg = closing_gates(b['id'], r0['GATE'])
        suite = ('tests/e2e/%s/%s.sh' % (cg[0].lower(), slug)) if cg else \\""")
rep("""    gs = sorted(r0['GATE'])
    if gs:""", """    gs = closing_gates(b['id'], r0['GATE'])
    if gs:""")
rep("""% ', '.join('KA-WST-' + k for k in ks[:20]) + (' …' if len(ks) > 20 else ''))""",
    """% ', '.join('KA-WST-' + k for k in ks))""")
rep("""% ', '.join('REF-%d' % c for c in cs[:24]) + (' …' if len(cs) > 24 else ''))""",
    """% ', '.join('REF-%d' % c for c in cs))""")
rep("""'swallowed or rewritten.' % ', '.join('REF-%d' % c for c in cx[:24]) + (' …' if len(cx) > 24
                                                                                                else ''))""",
    """'swallowed or rewritten.' % ', '.join('REF-%d' % c for c in cx))""")
rep("KA_CAP, PX_CAP = 16, 60", "KA_CAP, PX_CAP = 10 ** 6, 10 ** 6")
rep("""    for g in r0['GATE']:
        gate_closer.setdefault(g, []).append(b['id'])
    acc = []
    for g in sorted(r0['GATE']):""", """    cg = closing_gates(b['id'], r0['GATE'])
    for g in cg:
        gate_closer.setdefault(g, []).append(b['id'])
    acc = []
    for g in cg:""")
rep("""    exitg = any(REG.get(g, {}).get('cls') == 'exit' for g in r0['GATE'])""",
    """    exitg = any(REG.get(g, {}).get('cls') == 'exit' for g in cg)""")
rep("""deps=b['deps'], acceptance=acc, gates=sorted(r0['GATE']), size=len(body)))""",
    """deps=b['deps'], acceptance=acc, gates=cg, size=len(body),
                              est=int(round(sum(float(x) for x in re.findall(r'\\d+(?:\\.\\d+)?', WP[wps[0]]['sw']))
                                            * 2400 / max(1, sum(1 for v in WP_OF.values() if wps[0] in v))))))""")

# 7. Week 1 gates are listed and required by the M0 milestone
rep("""    exits = sorted(g for g, reg in REG.items() if reg['cls'] == 'exit' and gate_milestone(g)[0] == msn)
    caps = sorted(g for g, reg in REG.items() if reg['cls'] == 'cap' and gate_milestone(g)[0] == msn)""",
    """    in_ms = (lambda g: gate_milestone(g)[0] in ((msn, 'Week 1') if msn == 'M0' else (msn,)))
    exits = sorted(g for g, reg in REG.items() if reg['cls'] == 'exit' and in_ms(g))
    caps = sorted(g for g, reg in REG.items() if reg['cls'] == 'cap' and in_ms(g))""")
rep("""    revs = sorted(g for g, reg in REG.items() if reg['cls'] in ('review', 'monitor') and gate_milestone(g)[0] == msn)""",
    """    revs = sorted(g for g, reg in REG.items() if reg['cls'] in ('review', 'monitor') and in_ms(g))""")
open(p, 'w').write(s)
print('patched')
