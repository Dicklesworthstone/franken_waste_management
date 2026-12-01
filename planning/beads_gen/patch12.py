"""Codex review fixes (2026-12-01)."""
p = 'gen.py'
s = open(p).read()


def rep(old, new, cnt=1):
    global s
    assert s.count(old) == cnt, (s.count(old), old[:100])
    s = s.replace(old, new)


# ---- A1. blocks continue across blank lines into deeper-indented content (fenced types inside a decision)
rep('''    while j < len(L) and L[j].strip() and len(L[j]) - len(L[j].lstrip(' ')) > ind:
        out.append(L[j][ind:])
        j += 1
    k = j + 1 if j < len(L) and not L[j].strip() else j''', '''    while j < len(L):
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
    k = j + 1 if j < len(L) and not L[j].strip() else j''')
# A2/A3. paragraph-form definitions for INV and KILL too; a paragraph stops at the next bold definition
rep('''        if L[j].startswith('**GATE-') or (L[j].startswith('- **') and not L[i].startswith('**')):''',
    '''        if re.match(r'\\*\\*(GATE|INV|KILL)-', L[j]) or (L[j].startswith('- **') and not L[i].startswith('**')):''')
rep('''    m = re.match(r'^\\*\\*(GATE-[A-Z0-9]+(?:-[A-Z0-9]+)*)[ .(*]', l)
    if m and m.group(1) not in DEF:''', '''    m = re.match(r'^\\*\\*((?:GATE|INV|KILL)-[A-Z0-9]+(?:-[A-Z0-9]+)*)[ .(*]', l)
    if m and m.group(1) not in DEF:''')
# A4. register arms
rep('''REG = {}
for i, l in enumerate(L):
    m = re.match(r'^\\| (GATE-[A-Z0-9-]+)(?: \\([^|]*\\))? \\| ([\\d.]+) \\| (exit|cap|review|monitor) \\| (\\w+) \\| (.*) \\| (.*) \\|$', l)
    if m:
        REG[m.group(1)] = dict(sec=m.group(2), cls=m.group(3), rung=m.group(4), arith=m.group(5),
                               onfail=m.group(6), group=sec_of[i][1])''', '''REG, REGARM = {}, {}
for i, l in enumerate(L):
    m = re.match(r'^\\| (GATE-[A-Z0-9-]+)(?: \\(([^|]*)\\))? \\| ([\\d.]+) \\| (exit|cap|review|monitor) \\| (\\w+) \\| (.*) \\| (.*) \\|$', l)
    if m:
        row = dict(label=m.group(2), sec=m.group(3), cls=m.group(4), rung=m.group(5), arith=m.group(6),
                   onfail=m.group(7), group=sec_of[i][1])
        REGARM.setdefault(m.group(1), []).append(row)
        REG.setdefault(m.group(1), row)''')
# A5. units restatement rows feed every KA they cover
rep('''def merge(a, b):''', '''for i, l in enumerate(L):
    m = re.match(r'^- \\*\\*Units restatement: (.*?)\\*\\*', l)
    if m:
        for k in refs(m.group(1))['KA']:
            KA.setdefault(k, []).append(block(i))


def merge(a, b):''')

# ---- B. arm milestones and the arm a bead closes
rep('''# hand-curated during bead polishing (round 2)''', '''def arm_ms(g, a):
    lab = (a or {}).get('label') or ''
    m = re.search(r'\\b(M\\d(?:\\.5)?)\\b', lab)
    if m:
        return m.group(1)
    if lab:
        full = re.search(r'\\*\\*GATE-[A-Z0-9-]+ \\(([^)]*)\\)', DEF.get(g, (0, ''))[1])
        m = re.search(r'\\b(M\\d(?:\\.5)?) ' + re.escape(lab), full.group(1)) if full else None
        if m:
            return m.group(1)
    return gate_milestone(g)[0]


def due(b, g):
    """(register arm, milestone) for gate g as closed by bead b."""
    arms = REGARM.get(g, [None])
    d = b['done']
    i = d.find(g)
    clause = d[i:] if i >= 0 else ''
    nxt = re.search(r';|GATE-', clause[len(g):]) if clause else None
    clause = clause[:len(g) + nxt.start()] if nxt else clause
    m = re.search(r'\\b(M\\d(?:\\.5)?)(?: arm|\\))', clause)
    if m:
        for a in arms:
            if a and arm_ms(g, a) == m.group(1):
                return a, m.group(1)
        return arms[0], m.group(1)
    if len(arms) > 1:
        for a in arms:
            if a and a['label'] and re.search(r'\\b' + re.escape(a['label']) + r'\\b', clause, re.I):
                return a, arm_ms(g, a)
    return arms[0], arm_ms(g, arms[0])


# hand-curated during bead polishing (round 2)''')

# ---- C. ms pre-pass uses each closing gate's due milestone
rep('''    _gm = [x for x in (gate_milestone(g)[0] for g in
                       closing_gates(_k, refs(_b['title'] + ' ' + _b['done'])['GATE'])) if x in ORDER]''',
    '''    _gm = [x for x in (due(_b, g)[1] for g in
                       closing_gates(_k, refs(_b['title'] + ' ' + _b['done'])['GATE'])) if x in ORDER]''')
rep('''NONCLOSING = {'BD-002': {'GATE-DATA-01'}, 'BD-111': {'GATE-GYM-05'}, 'BD-035': {'GATE-AGENT-01'}}''',
    '''NONCLOSING = {'BD-002': {'GATE-DATA-01'}, 'BD-111': {'GATE-GYM-05'}}''')

# ---- D. closing-gates section shows the arm this bead closes
rep('''        for g in sorted(r0['GATE']):
            ms_g, _ = gate_milestone(g)
            reg = REG.get(g)''', '''        for g in sorted(r0['GATE']):
            reg, ms_g = due(b, g)''')
rep('''            if g in DEF:
                out.append('')
                out.append(DEF[g][1])
            out.append('')
    other_gates''', '''            others = [a for a in REGARM.get(g, []) if a is not reg]
            for a in others:
                out.append('- Other arm (%s; class `%s`, milestone %s): %s' % (a['label'], a['cls'], arm_ms(g, a),
                                                                           a['arith']))
            if reg and reg['cls'] == 'cap' and 'KILL-' in reg['onfail'] and g not in NONCLOSING.get(b['id'], ()):
                kill = re.search(r'KILL-[A-Z0-9-]+', reg['onfail']).group(0)
                out.append('- **If this cap gate fails:** %s applies. Record its fallback with the preserved and '
                           'withdrawn outputs (ADR-KILL-04) and close this bead on that record; the milestone then '
                           'closes narrowed (§55.3). The kill path is tested below.' % kill)
            if g in DEF:
                out.append('')
                out.append(DEF[g][1])
            out.append('')
    other_gates''')

# ---- E/F. tests: bootstrap evidence, kill path, deferred gate run; better capture and owner tests
rep('''    gs = closing_gates(b['id'], r0['GATE'])
    if gs:
        out.append('- **Gate run:** %s via `fwaste-gaterun gate <id>` on a clean checkout, then `fwaste-verify` '
                   'offline on the resulting `GateRecord`.' % ', '.join(gs))''', '''    gs = closing_gates(b['id'], r0['GATE'])
    kills = sorted({re.search(r'KILL-[A-Z0-9-]+', due(b, g)[0]['onfail']).group(0) for g in gs
                    if due(b, g)[0] and due(b, g)[0]['cls'] == 'cap' and 'KILL-' in due(b, g)[0]['onfail']})
    if kills:
        out.append('- **Kill path:** plant the cap gate\\'s failure; %s\\'s fallback runs, its preserved outputs verify '
                   'offline, its withdrawn outputs are refused with their refusal code, and the narrowing is written '
                   'to the milestone record (ADR-KILL-04, GATE-KILL-01).' % ', '.join(kills))
    if b['id'] in BOOT:
        out.append('- **Bootstrap evidence:** the bundle under `evidence/bootstrap/%s/` (command, ADR-VER-04 log, '
                   'source revision, SHA-256 manifest) verifies with `shasum -a 256 -c` in a workspace that has '
                   'neither `fwaste-gaterun` nor the ledger; a tampered log or a missing file fails it.' % b['id'])
    if gs:
        out.append('- **Gate run:** %s via `fwaste-gaterun gate <id>` on a clean checkout, then `fwaste-verify` '
                   'offline on the resulting `GateRecord`%s.' % (', '.join(
                       '%s (%s)' % (g, due(b, g)[0]['label']) if due(b, g)[0] and due(b, g)[0]['label'] else g
                       for g in gs), '. For this bootstrap bead the run is deferred until BD-028 and BD-021 close; '
                       'M0 requires it, this bead\\'s closure does not' if b['id'] in BOOT else ''))''')
rep('''        out += ['- `tests/e2e/%s/verify_manifest.sh`: re-hashes every captured WARC against the SHA-256 manifest, '
                'checks the external anchor (signed tag or RFC 3161 token) and that every timestamp is ≤ '
                '2026-12-31; it never re-fetches.' % slug,
                '- Logs: one JSON line per file (path, expected and actual SHA-256, size, timestamp, verdict) in the '
                'ADR-VER-04 schema; a missing or mismatched file prints its manifest row.']''',
    '''        out += ['- An independent inventory, `tests/e2e/%s/inventory.toml`, is committed before the capture runs: '
                'every source and query on the enumerated list, every GHGRP HH/TT table-year 2010–2023 with its '
                'expected row count, LMOP files and history, EIP RY2024, EFOM, RIMOM, SWIS and ECHO.' % slug,
                '- `tests/e2e/%s/verify_manifest.sh` checks the capture against that inventory, not against its own '
                'file list: every inventory item is present; every WARC re-hashes to the SHA-256 manifest; every '
                'response parses offline with a success status, its declared length and the expected row count; '
                'the external anchor (signed tag or RFC 3161 token) verifies; every timestamp is ≤ 2026-12-31. It '
                'never re-fetches.' % slug,
                '- Negative controls that must fail: an omitted table-year, a truncated response, a manifest entry '
                'whose hash does not match, and a timestamp after 2026-12-31.',
                '- Logs: each step emits the ADR-VER-04 fields (run id, step, command, exit code, envelope digest, '
                'duration, refusal codes, next actions), with per-file details (path, expected and actual SHA-256, '
                'size, timestamp, verdict) added; a missing or mismatched item prints its inventory row.']''')
rep('''        out += ['- Owner work, no product code. Evidence is a dated record (request sent, response, checkpoint) '
                'committed beside the plan; `fwaste-verify` checks the record exists and is signed off.',''',
    '''        out += ['- Owner work, no product code. Evidence is a dated record (request sent, response, checkpoint) '
                'committed beside the plan; `fwaste-verify` checks the record exists and is signed off.',
                *(['- The filing record lists UA-FA-WM-01..18, all 18 present exactly once, each with its '
                   'cross-reference to the bead or gate that consumes it; a check fails on a missing, duplicated or '
                   'unreferenced ask.'] if b['id'] == 'BD-152' else []),''')

# ---- F. bootstrap paragraph: evidence bundle; BD-000 included
rep('''    boot = [t for t in TOOLS if t == b['id'] or b['id'] in ANC[t]]
    pre = [t for t in TOOLS if t not in boot]
    if boot:
        out.append('')
        out.append('**Bootstrap closure (ADR-VER-05 as amended).** This bead is, or is a prerequisite of, %s, so '
                   'it cannot wait for %s before closing. If BD-028 and BD-021 have already closed when this bead is '
                   'ready, close it through them as usual. Otherwise it closes on its own recorded test run: the command, '
                   'its ADR-VER-04 logs and the source revision are stored as CAS artifacts. When BD-028 and BD-021 '
                   'close, `fwaste-gaterun` reruns those tests from a clean checkout and issues its `GateRecord`; the '
                   'BD-022 audit reopens the bead if the rerun fails. M0 cannot close until every bootstrap closure '
                   'has its `GateRecord`.' % (', '.join('%s (%s)' % (t, TOOLS[t]) for t in boot),
                                              'that tool' if len(boot) == 1 else 'those tools'))''',
    '''    boot = [t for t in TOOLS if t == b['id'] or b['id'] in ANC[t]]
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
                       'that tool' if len(boot) == 1 else 'those tools') + bundle)''')
rep('''for _x in list(_DEPS):
    _anc(_x)
''', '''for _x in list(_DEPS):
    _anc(_x)
BOOT = {k for k in _DEPS if any(k == t or k in ANC[t] for t in TOOLS)} | {'BD-000'}
''')

# ---- G. acceptance per kind, kill alternative; gate closers keyed by (gate, due milestone)
rep('''    cg = closing_gates(b['id'], r0['GATE'])
    for g in cg:
        gate_closer.setdefault(g, []).append(b['id'])
    acc = []
    for g in cg:
        reg = REG.get(g)
        acc.append('%s%s' % (g, (': ' + reg['arith']) if reg else ''))
    acc.append('Done when: ' + b['done'])
    acc.append('Unit, property and e2e tests above pass with ADR-VER-04 logs; GateRecord verified by fwaste-verify')
    exitg = any(REG.get(g, {}).get('cls') == 'exit' for g in cg)''', '''    cg = closing_gates(b['id'], r0['GATE'])
    for g in cg:
        gate_closer.setdefault((g, due(b, g)[1]), []).append(b['id'])
    acc = []
    for g in cg:
        reg = due(b, g)[0]
        acc.append('%s%s%s' % (g, (' (%s)' % reg['label']) if reg and reg['label'] else '',
                               (': ' + reg['arith']) if reg else ''))
        if reg and reg['cls'] == 'cap' and 'KILL-' in reg['onfail']:
            acc.append('Or, if %s fails: %s fallback recorded with preserved and withdrawn outputs (ADR-KILL-04); '
                       'close on that record' % (g, re.search(r'KILL-[A-Z0-9-]+', reg['onfail']).group(0)))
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
    exitg = any((due(b, g)[0] or {}).get('cls') == 'exit' for g in cg)''')

# ---- milestone loop over arms
rep('''    in_ms = (lambda g: gate_milestone(g)[0] in ((msn, 'Week 1') if msn == 'M0' else (msn,)))
    exits = sorted(g for g, reg in REG.items() if reg['cls'] == 'exit' and in_ms(g))
    caps = sorted(g for g, reg in REG.items() if reg['cls'] == 'cap' and in_ms(g))
    closers = sorted({c for g in exits + caps for c in gate_closer.get(g, [])})''', '''    mss = (msn, 'Week 1') if msn == 'M0' else (msn,)
    arms = [(g, a, arm_ms(g, a)) for g, al in REGARM.items() for a in al if arm_ms(g, a) in mss]
    exits = sorted(g + (' (%s)' % a['label'] if a['label'] else '') for g, a, m in arms if a['cls'] == 'exit')
    caps = sorted(g + (' (%s)' % a['label'] if a['label'] else '') for g, a, m in arms if a['cls'] == 'cap')
    AR = {g + (' (%s)' % a['label'] if a['label'] else ''): (g, a, m) for g, a, m in arms}
    who = (lambda x: gate_closer.get((AR[x][0], AR[x][2]), []))
    closers = sorted({c for x in exits + caps for c in who(x)})''')
rep('''    for g in exits:
        body.append('- %s — %s (closed by %s)' % (g, REG[g]['arith'], ', '.join(gate_closer.get(g, ['NO BEAD']))))''',
    '''    for g in exits:
        body.append('- %s — %s (closed by %s)' % (g, AR[g][1]['arith'], ', '.join(who(g) or ['NO BEAD'])))''')
rep('''        for g in caps:
            body.append('- %s — %s (closed by %s)' % (g, REG[g]['arith'], ', '.join(gate_closer.get(g, ['NO BEAD']))))''',
    '''        for g in caps:
            body.append('- %s — %s (closed by %s)' % (g, AR[g][1]['arith'], ', '.join(who(g) or ['NO BEAD'])))''')
rep('''    revs = sorted(g for g, reg in REG.items() if reg['cls'] in ('review', 'monitor') and in_ms(g))
    if revs:
        body += ['', '## Review and monitor entries measured from this milestone (never prerequisites; '
                 'FWASTE-REF-540)'] + ['- %s — %s' % (g, REG[g]['arith']) for g in revs]''',
    '''    revs = sorted((g, a['arith']) for g, a, m in arms if a['cls'] in ('review', 'monitor'))
    if revs:
        body += ['', '## Review and monitor entries measured from this milestone (never prerequisites; '
                 'FWASTE-REF-540)'] + ['- %s — %s' % x for x in revs]''')
rep('''             '5. The milestone record (gates, narrowing, OPEN re-dates) is stored as a CAS artifact and cited in '
             'the close reason.']''', '''             '5. The milestone record (gates, narrowing, OPEN re-dates) is stored as a CAS artifact and cited in '
             'the close reason.'] + (['6. Every bootstrap bead (%s) has its `fwaste-gaterun` rerun `GateRecord` '
                                      '(ADR-VER-05 bootstrap).' % ', '.join(sorted(BOOT))] if msn == 'M0' else [])''')
rep('''        body += ['', 'Week 1 work (BD-000..002) precedes M0; the LMOP information-collection approval expires '
                 '2026-12-31.']''', '''        body += ['', 'Week 1 work (BD-000, the day-1 capture) precedes M0; the LMOP information-collection approval '
                 'expires 2026-12-31.']''')
rep('''print('exit gates w/o closer', sorted(g for g, r in REG.items() if r['cls'] == 'exit' and g not in gate_closer))''',
    '''print('exit/cap arms w/o closer', sorted((g, a['label']) for g, al in REGARM.items() for a in al
                                          if a['cls'] in ('exit', 'cap') and not gate_closer.get((g, arm_ms(g, a)))))''')

# ---- H. curated content
rep('''    'BD-010a': ['ADR-VER-03', 'ADR-VER-04', 'ADR-VER-05'],
}''', '''    'BD-010a': ['ADR-VER-03', 'ADR-VER-04', 'ADR-VER-05'],
    'BD-012': ['ADR-CORE-02', 'ADR-CORE-03', 'ADR-CORE-04', 'ADR-CORE-05'],
}
CURATED_DIRECT_REF = {'BD-012': {101, 141}}''')
rep('''    for k in r['KA']:
        for t in KA.get(k, []):
            direct_ref |= refs(t)['REF']''', '''    if b['id'] == 'BD-024':
        r['KA'] |= set(KA)
    direct_ref |= CURATED_DIRECT_REF.get(b['id'], set())
    for k in r['KA']:
        for t in KA.get(k, []):
            direct_ref |= refs(t)['REF']''')
rep('''CURATED_NOTES = {''', '''CURATED_NOTES = {
    'BD-002': 'Test the repeat obligation: a scheduled run lands each source in the mirror CAS with a per-source '
              'receipt (URL, headers, SHA-256, tier, parser, valid_from/known_from); a second run against a later '
              'vintage adds new snapshots and never replaces or rewrites the day-1 BD-000 record, which stays the '
              'GATE-DATA-01 evidence.',
    'BD-045': 'GATE-TWIN-03 has two parts. This bead owns registration: each top-100 set is registered with an '
              'external timestamp before the first TX or MI release after M0, and the test rejects a registration '
              'timestamped after that release even if everything else passes. The M2 scoring of the registered '
              'sets is BD-045b, under a separate record.',''')
open(p, 'w').write(s)
print('patched')
