"""Codex recheck fixes (2026-12-01): every cap gate gets an ADR-VER-08 failure path that keeps the kill's own
trigger; bootstrap e2e runs without fwaste-gaterun; per-arm e2e suites and selectors; oracle lists scoped to the
arm a bead closes."""
p = 'gen.py'
s = open(p).read()


def rep(old, new, cnt=1):
    global s
    assert s.count(old) == cnt, (s.count(old), old[:100])
    s = s.replace(old, new)


# helpers
rep('''def due(b, g):''', '''def cap_fail(reg):
    """(kill id or None, kill trigger text or None) for a cap arm's on-fail column."""
    m = re.search(r'KILL-[A-Z0-9-]+', reg['onfail'])
    if not m:
        return None, None
    t = re.search(r'Trigger: (.*?)\\. Fallback', DEF.get(m.group(0), (0, ''))[1], re.S)
    return m.group(0), (re.sub(r'\\s+', ' ', t.group(1)) if t else None)


def arm_slug(reg):
    return re.sub(r'[^a-z0-9]+', '-', (reg or {}).get('label', '') or '').strip('-')


def due(b, g):''')

# closing-gates section
rep('''            if reg and reg['cls'] == 'cap' and 'KILL-' in reg['onfail'] and g not in NONCLOSING.get(b['id'], ()):
                kill = re.search(r'KILL-[A-Z0-9-]+', reg['onfail']).group(0)
                out.append('- **If this cap gate fails:** %s applies. Record its fallback with the preserved and '
                           'withdrawn outputs (ADR-KILL-04) and close this bead on that record; the milestone then '
                           'closes narrowed (§55.3). The kill path is tested below.' % kill)''',
    '''            if reg and reg['cls'] == 'cap' and g not in NONCLOSING.get(b['id'], ()):
                kill, trig = cap_fail(reg)
                if kill:
                    out.append('- **If this cap gate fails** (ADR-VER-08: a cap gate never blocks its milestone): '
                               'store the failing `GateRecord`. If the failure also meets %s\\'s own trigger (%s), apply '
                               'its fallback with the preserved and withdrawn outputs (ADR-KILL-04). A failure short of '
                               'that trigger is a failed cap: the capability does not ship as passed and the kill is '
                               'not invoked. Either way the milestone record states the outcome and this bead may close '
                               'on that record. Both paths are tested below.' % (kill, trig or 'see its definition'))
                else:
                    out.append('- **If this cap gate fails** (ADR-VER-08: a cap gate never blocks its milestone): '
                               'the register\\'s on-fail behaviour applies (%s). Store the failing `GateRecord` and '
                               'state that behaviour in the milestone record; this bead may close on that record. The '
                               'failure path is tested below.' % reg['onfail'])''')

# tests: failure paths for every cap arm
rep('''    kills = sorted({re.search(r'KILL-[A-Z0-9-]+', due(b, g)[0]['onfail']).group(0) for g in gs
                    if due(b, g)[0] and due(b, g)[0]['cls'] == 'cap' and 'KILL-' in due(b, g)[0]['onfail']})
    if kills:
        out.append('- **Kill path:** plant the cap gate\\'s failure; %s\\'s fallback runs, its preserved outputs verify '
                   'offline, its withdrawn outputs are refused with their refusal code, and the narrowing is written '
                   'to the milestone record (ADR-KILL-04, GATE-KILL-01).' % ', '.join(kills))''',
    '''    for g in gs:
        reg = due(b, g)[0]
        if not reg or reg['cls'] != 'cap':
            continue
        kill, trig = cap_fail(reg)
        if kill:
            out.append('- **Cap failure paths (%s):** (a) plant a failure that meets %s\\'s trigger (%s): its fallback '
                       'runs, its preserved outputs verify offline, its withdrawn outputs are refused with their '
                       'refusal code, and the outcome is written to the milestone record (ADR-KILL-04, GATE-KILL-01); '
                       '(b) where the trigger is narrower than the pass line, plant a failure between the two: it is '
                       'recorded as a failed cap and the kill is not invoked.' % (g, kill, trig or 'see its definition'))
        else:
            out.append('- **Cap failure path (%s):** plant a failure: the on-fail behaviour (%s) is applied and '
                       'written to the milestone record, and the milestone is not blocked (ADR-VER-08).'
                       % (g, reg['onfail']))''')

# gate-run selectors per arm
rep('''        out.append('- **Gate run:** %s via `fwaste-gaterun gate <id>` on a clean checkout, then `fwaste-verify` '
                   'offline on the resulting `GateRecord`%s.' % (', '.join(
                       '%s (%s)' % (g, due(b, g)[0]['label']) if due(b, g)[0] and due(b, g)[0]['label'] else g
                       for g in gs), '. For this bootstrap bead the run is deferred until BD-028 and BD-021 close; '
                       'M0 requires it, this bead\\'s closure does not' if b['id'] in BOOT else ''))''',
    '''        out.append('- **Gate run:** %s on a clean checkout, then `fwaste-verify` offline on the resulting '
                   '`GateRecord`%s.' % (', '.join(
                       '`fwaste-gaterun gate %s --arm %s`' % (g, arm_slug(due(b, g)[0]))
                       if len(REGARM.get(g, [])) > 1 and arm_slug(due(b, g)[0]) else '`fwaste-gaterun gate %s`' % g
                       for g in gs), '. For this bootstrap bead the run is deferred until BD-028 and BD-021 close; '
                       'M0 requires it, this bead\\'s closure does not' if b['id'] in BOOT else ''))''')

# e2e suite per arm; bootstrap beads run directly until the runner exists
rep('''        suite = ('tests/e2e/%s/%s.sh' % (cg[0].lower(), slug)) if cg else \\
            ('tests/e2e/%s/run.sh' % slug)''', '''        _a0 = due(b, cg[0])[0] if cg else None
        suite = ('tests/e2e/%s%s/%s.sh' % (cg[0].lower(), ('-' + arm_slug(_a0)) if len(REGARM.get(cg[0], [])) > 1
                                           and arm_slug(_a0) else '', slug)) if cg else \\
            ('tests/e2e/%s/run.sh' % slug)''')
rep('''                   'Gate suites run under `fwaste-gaterun e2e`; when several beads close one gate, each adds its own '
                   'script to that gate\\'s suite. Scripts signal only processes they started (ADR-VER-04).' % suite)''',
    '''                   '%s Scripts signal only processes they started (ADR-VER-04).' % (suite, (
                       'Until BD-028 closes, this bootstrap bead runs the script directly (`bash %s`) and keeps the '
                       'run in its evidence bundle; afterwards the script joins its gate\\'s suite under '
                       '`fwaste-gaterun e2e`.' % suite) if b['id'] in BOOT else (
                       'Gate suites run under `fwaste-gaterun e2e`; when several beads close one gate arm, each adds '
                       'its own script to that arm\\'s suite.')))''')

# acceptance
rep('''        if reg and reg['cls'] == 'cap' and 'KILL-' in reg['onfail']:
            acc.append('Or, if %s fails: %s fallback recorded with preserved and withdrawn outputs (ADR-KILL-04); '
                       'close on that record' % (g, re.search(r'KILL-[A-Z0-9-]+', reg['onfail']).group(0)))''',
    '''        if reg and reg['cls'] == 'cap':
            kill, trig = cap_fail(reg)
            acc.append(('Or, if %s fails (ADR-VER-08): the failing GateRecord is stored; %s\\'s fallback is applied '
                        'with preserved and withdrawn outputs only if its trigger is met (%s), otherwise the failed cap '
                        'is recorded without the kill' % (g, kill, trig or 'see its definition')) if kill else
                       ('Or, if %s fails (ADR-VER-08): the failing GateRecord and the on-fail behaviour (%s) are '
                        'recorded in the milestone record' % (g, reg['onfail'])))''')

# milestone wording (ADR-VER-08)
rep('''        body.append('None. This milestone closes on its cap gates below, each passed or narrowed under its kill.')''',
    '''        body.append('None. This milestone closes once every cap gate below has been evaluated: passed, or failed '
                    'with its kill or degraded behaviour recorded.')''')
rep('''        body += ['', '## Cap gates (evaluated before close; a failure narrows the milestone under its kill fallback, '
                 'ADR-KILL-04, and the narrowing is announced in the milestone record)']''',
    '''        body += ['', '## Cap gates (ADR-VER-08: evaluated at this milestone and never blocking it; a failure '
                 'invokes the named kill when the kill\\'s own trigger is met, or the register\\'s degraded behaviour, '
                 'and is announced in the milestone record)']''')
rep('''             '2. Every cap gate has a GateRecord, or its kill fallback is recorded with preserved and withdrawn '
             'outputs.',''', '''             '2. Every cap gate has been evaluated: a passing GateRecord, or a failing one with the invoked kill '
             '(preserved and withdrawn outputs) or degraded behaviour recorded.',''')
# oracle list scoped to the arm a bead closes: an explicit OR range in the done-when text wins
rep("""    ors = sorted(x for x in r['OR'] if x in ORC)""", """    ors = sorted(x for x in (r0['OR'] or r['OR']) if x in ORC)""")
open(p, 'w').write(s)
print('patched')
