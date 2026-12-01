"""Bead review round 3 (cod2 self-containment review) generator fixes."""
import shutil

P = 'gen.py'
shutil.copy(P, 'gen.pre18b.py')
s = open(P).read()


def rep(old, new, n=1):
    global s
    assert s.count(old) == n, (s.count(old), old[:90])
    s = s.replace(old, new)


# 1. curated context (cod2 review): decisions, refusals, subsections, notes, home overrides
rep("NOCODE = {", '''for _k, _v in {'BD-000': ['ADR-DATA-06'], 'BD-045b': ['ADR-FCST-01', 'ADR-FCST-02'], 'BD-103b': ['ADR-GYM-02'],
               'BD-112b': ['ADR-GYM-10', 'ADR-AUTH-06'], 'BD-125': ['ADR-MKT-02']}.items():
    CURATED_ADD.setdefault(_k, []).extend(_v)
CURATED_DROP.update({'BD-000': ['ADR-TWIN-07', 'ADR-TWIN-08', 'ADR-TWIN-09'],
                     'BD-024': ['ADR-LEDGER-0%d' % i for i in range(1, 9)]})
CURATED_DIRECT_REF.update({'BD-083b': {165}, 'BD-045b': {215}})
# home sections that the automatic choice got wrong: BD-024's content is Appendix K, not §42
CURATED_HOME = {'BD-024': set()}
CURATED_NOTES.update({
    'BD-000': 'Before the capture starts, commit an inventory manifest: one row per source family in ADR-DATA-06\\'s '
              'order, giving the endpoint or query (the Envirofacts/FLIGHT path, the ArcGIS layers, the SWIS export), '
              'the expected row count where the plan states one (the HH/TT tables), and, for each at-risk series, '
              'its authorized alternate. Hash the manifest and anchor it with the capture. The capture report then '
              'compares what was fetched with the manifest and names every unavailable series and its alternate '
              '(ADR-DATA-06, review R10). A source that returns nothing is recorded as a failed fetch, never as zero '
              'rows (INV-TWIN-8).',
    'BD-010': 'The check enforces the §45.2 dependency-closure rules as well as the per-milestone crate, verb and '
              'dependency allowlists (quoted below). Test each rule by planting a violation and asserting a '
              'rejection: a forbidden crate in the closure, a verb outside the milestone allowlist, a runtime '
              'dependency taken outside main\\'s ownership, ingest linked into the core, an MCP crate before M2, and '
              'an oracle crate outside dev-dependencies. Until BD-009 registers the dsr runner, the check runs on '
              'the bootstrap route (ADR-VER-05); the dsr-runner rerun is part of this bead\\'s later `GateRecord`.',
    'BD-024': 'Scope at M0 is the registry, not the domain arithmetic. Every row and revision of Appendix K loads '
              'and validates, a revision is immutable (REF-538 on any edit), and the smoke subset named in "Done '
              'when" runs exactly. Each other row is executed by the module bead the K.5 matrix assigns it to, at '
              'that bead\\'s milestone; this bead does not close on rows whose modules do not exist yet. KA-05 is '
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
               'M1.5 arm of GATE-GYM-04 (OR-WST-06..08) under its own record; the M1 arm (01..05) is BD-103\\'s.',
    'BD-112b': 'Recovery states carry the deadlines of ADR-GYM-10 and ADR-AUTH-06. Test a supported response made '
               'on time and the same response after its deadline: the late one does not count as recovery, and the '
               'missed duty and its cost survive the state transition.',
    'BD-125': 'Comparable bundles use ADR-MKT-02\\'s fields: applicability, included and excluded charges, class, '
              'effective dates and enforceability; only same-bundle fees enter the benchmark. Sources: the OH 2025 '
              'FDR and NC FY24-25 files (Appendix E). M2 tests: same-bundle normalization, the market-cluster '
              'bootstrap, both held-out forecast comparisons (out-of-region and out-of-time against the state '
              'median and nearest posted fee), and the constructed confounding case that must fail.',
    'BD-152': 'The filing check requires all 18 asks UA-FA-WM-01..18, each exactly once, the filing reference '
              '(the upstream issue or ticket id), and the cross-references to mining FD-FA-nn and aggregates '
              'UA-FA-n/UA-AGG-n. A generic response or checkpoint is not a filing record. The check is a registered '
              'command (ADR-VER-05, Records) that `fwaste-gaterun` runs.',
})
NOCODE = {''')
rep("    HOME[_k] = _h\n", "    HOME[_k] = CURATED_HOME.get(_k, _h)\n")

# 2. known-answer tests: tolerances, typed verdicts and display rounding as the plan states them
rep("""            out.append('- **Unit (known answers):** one test per KA row (%s), exact equality on decimal strings; '
                       'every corrected revision also runs its rev-1 negative fixture and must reject it.'
                       % ', '.join('KA-WST-' + k for k in ks))""",
    """            if b['id'] == 'BD-024':
                out.append('- **Unit (registry):** every row and revision listed below loads and validates against '
                           'the Appendix H registry schema; editing a stored revision is refused (REF-538); the smoke '
                           'subset in "Done when" runs exactly. Other rows run in the beads that own their modules '
                           '(K.5 matrix).')
            else:
                out.append('- **Unit (known answers):** one test per KA row (%s). Assert exact equality on decimal '
                           'strings unless the row or gate states a tolerance (for example ±$0.01) or a typed verdict '
                           '(for example `ScreenOnly`), which the test then asserts as stated. Compute from the '
                           'unrounded inputs; a value the plan marks as rounded or shown (≈, "rounded", "shown") is a '
                           'separate display assertion. Every corrected revision also runs its rev-1 negative fixture '
                           'and must reject it.' % ', '.join('KA-WST-' + k for k in ks))""")

# 3. e2e: one suite per closing gate; bootstrap beads before the verb registry drive the crate directly
rep("""        cg = closing_gates(b['id'], r0['GATE'])
        _a0 = due(b, cg[0])[0] if cg else None
        suite = ('tests/e2e/%s%s/%s.sh' % (cg[0].lower(), ('-' + arm_slug(_a0)) if len(REGARM.get(cg[0], [])) > 1
                                           and arm_slug(_a0) else '', slug)) if cg else \\
            ('tests/e2e/%s/run.sh' % slug)
        out.append('- **e2e:** `%s` drives the real verbs end to end""",
    """        cg = closing_gates(b['id'], r0['GATE'])
        _sl = [('tests/e2e/%s%s/%s.sh' % (g.lower(), ('-' + arm_slug(due(b, g)[0])) if len(REGARM.get(g, [])) > 1
                                          and arm_slug(due(b, g)[0]) else '', slug)) for g in cg]
        suite = '`, `'.join(_sl) if _sl else 'tests/e2e/%s/run.sh' % slug
        if len(_sl) > 1:
            out.append('- **e2e suites:** one script per closing gate (%s), each with that gate\\'s own fixtures and '
                       'pass line; a pass of one gate\\'s script never stands in for another\\'s.' % ', '.join(cg))
        _cmds = sorted({c for g in cg for c in re.findall(r'Command: `([^`]+)`', DEF.get(g, (0, ''))[1])})
        if b['id'] in BOOT and b['id'] != 'BD-014' and 'BD-014' not in ANC.get(b['id'], set()):
            out.append('- **Before the verb registry:** no `fwaste` verb exists until BD-014 closes, so this '
                       'bead\\'s e2e script drives the crate through its library and test entry points%s. The CLI '
                       'adapter checks join the gate suite once BD-014 exists.' % (
                           (' (the gate command: `%s`)' % '`, `'.join(_cmds)) if _cmds else ''))
        out.append('- **e2e:** `%s` drives the real verbs end to end""")

# 4. bootstrap beads: the kill drill needs the fallback's components, which come later
rep("""        kill, trig = cap_fail(reg)
        if kill:
            out.append(""", """        kill, trig = cap_fail(reg)
        if kill and b['id'] in BOOT:
            out.append('- **Cap failure paths (%s):** a planted failure that meets %s\\'s trigger (%s) is recorded '
                       'in the evidence bundle as a failed cap naming the kill, and one between the trigger and the '
                       'pass line (where they differ) is recorded as a failed cap without the kill. The full drill '
                       '(the fallback runs, preserved outputs verify offline, withdrawn outputs are refused) needs '
                       'components built by later beads; it runs in GATE-KILL-01\\'s suite once they exist, not '
                       'before this bootstrap bead closes.' % (g, kill, trig or 'see its definition'))
        elif kill:
            out.append(""")

# 5. milestones: exit gates whose deadline the §55.3 rule pulls forward to this milestone
rep("""    AR = {g + (' (%s)' % a['label'] if a['label'] else ''): (g, a, m) for g, a, m in arms}
    who = (lambda x: gate_closer.get((AR[x][0], AR[x][2]), []))
    closers = sorted({c for x in exits + caps for c in who(x)})""",
    """    AR = {g + (' (%s)' % a['label'] if a['label'] else ''): (g, a, m) for g, a, m in arms}
    who = (lambda x: gate_closer.get((AR[x][0], AR[x][2]), []))
    pulls = []
    for g, al in sorted(REGARM.items()):
        for a in al:
            m = arm_ms(g, a)
            if a['cls'] != 'exit' or m not in ORDER or ORDER.index(m) <= ORDER.index(msn):
                continue
            cl = [c for c in gate_closer.get((g, m), []) if SMS.get(c) in mss]
            if cl:
                x = g + (' (%s)' % a['label'] if a['label'] else '')
                pulls.append((x, a, m, cl))
                PULLED_AT[x] = msn
    closers = sorted({c for x in exits + caps for c in who(x)} | {c for p in pulls for c in p[3]})""")
rep("""    for g in exits:
        body.append('- %s — %s (closed by %s)' % (g, AR[g][1]['arith'], ', '.join(who(g) or ['NO BEAD'])))
    if not exits:""", """    for g in exits:
        body.append('- %s — %s (closed by %s)%s' % (g, AR[g][1]['arith'], ', '.join(who(g) or ['NO BEAD']), (
            '; already required at %s by the §55.3 deadline rule, rerun here' % PULLED_AT[g]) if g in PULLED_AT else ''))
    for x, a, m, cl in pulls:
        body.append('- %s — %s (closed by %s; the register milestone is %s, but beads due here depend on %s, so '
                    'the gate must pass by this milestone: §55.3 deadline rule)' % (
                        x, a['arith'], ', '.join(cl), m, ', '.join(cl)))
    if not exits and not pulls:""")
rep("prev = None\nfor msn, date in", "prev = None\nSMS = {b['id']: b['ms'] for b in spec['beads']}\nPULLED_AT = {}\nfor msn, date in")

open(P, 'w').write(s)
print('patched')
