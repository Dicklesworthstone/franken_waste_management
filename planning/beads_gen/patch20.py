"""Bead review round 4 (cod3) generator fixes."""
import shutil

P = 'gen.py'
shutil.copy(P, 'gen.pre20.py')
s = open(P).read()


def rep(old, new, n=1):
    global s
    assert s.count(old) == n, (s.count(old), old[:90])
    s = s.replace(old, new)


# 1. known answers: the §50 KA rung ("integer or rational arithmetic, to the µg, cent or stated digit")
rep("""                out.append('- **Unit (known answers):** one test per KA row (%s). Assert exact equality on decimal '
                           'strings unless the row or gate states a tolerance (for example ±$0.01) or a typed verdict '
                           '(for example `ScreenOnly`), which the test then asserts as stated. Compute from the '
                           'unrounded inputs; a value the plan marks as rounded or shown (≈, "rounded", "shown") is a '
                           'separate display assertion. Every corrected revision also runs its rev-1 negative fixture '
                           'and must reject it.' % ', '.join('KA-WST-' + k for k in ks))""",
    """                out.append('- **Unit (known answers):** one test per KA row (%s). Compute in integer or rational '
                           'arithmetic from the unrounded inputs and compare at the precision the row states: to the '
                           'µg, the cent or the printed digit (§50, rung KA). An identity stated as exact is asserted '
                           'exactly; a stated tolerance (for example ±$0.01) or typed verdict (for example '
                           '`ScreenOnly`) is asserted as stated; full-precision behaviour is tested separately. Every '
                           'corrected revision also runs its rev-1 negative fixture and must reject it.'
                           % ', '.join('KA-WST-' + k for k in ks))""")

# 2. scorer fixtures: only the exploits and oracles this bead carries
rep("""        if r['PX'] or r['OR'] or r['PB']:
            out.append('- **Scorer fixtures:** every planted exploit is refused or loses, with its matched positive '
                       'control promoted; every exact oracle is matched exactly or within its certified error.')""",
    """        if r['PX'] or r['OR'] or r['PB']:
            _px = sorted('PX-WST-' + x for x in r['PX'])
            _or = sorted('OR-WST-' + x if not str(x).startswith('OR-') else x for x in r['OR'])
            out.append('- **Scorer fixtures:** %s.' % '; '.join(
                ([('the planted exploits this bead carries (%s) are refused or lose, each with its matched positive '
                   'control promoted' % ', '.join(_px))] if _px else []) +
                ([('the exact oracles it carries (%s) are matched exactly or within their certified error'
                   % ', '.join(_or))] if _or else []) +
                (['the positive-baseline fixtures it carries win where the plan says they should'] if r['PB'] else [])))""")

# 3. home sections: fall back to the work package's section only for beads that close no gate at all
rep("""    _h = {x for x in _h if 8 <= x <= 49}
    if not _h:""", """    _gated = bool(closing_gates(_k, refs(_b['title'] + ' ' + _b['done'])['GATE']))
    _h = {x for x in _h if 8 <= x <= 49}
    if not _h and not _gated:""")

# 4. refusals named in cited plan text are implemented here only when no other bead owns them
rep("        direct_ref |= refs(txt)['REF']\n",
    "        direct_ref |= {c for c in refs(txt)['REF']\n"
    "                       if not any(c in v for k, v in REF_OWNED.items() if k != b['id'])}\n")

# 5. milestones: each cap gate shows its on-fail action; acceptance criteria travel with the spec
rep("""        for g in caps:
            body.append('- %s — %s (closed by %s)' % (g, AR[g][1]['arith'], ', '.join(who(g) or ['NO BEAD'])))""",
    """        for g in caps:
            body.append('- %s — %s (closed by %s). On fail: %s.' % (g, AR[g][1]['arith'],
                                                                  ', '.join(who(g) or ['NO BEAD']),
                                                                  AR[g][1]['onfail'].rstrip('.')))""")
rep("""                                   prev=prev, exits=exits, caps=caps))""",
    """                                   prev=prev, exits=exits, caps=caps, acceptance=MS_ACCEPT))""")
rep("prev = None\nSMS = {", """MS_ACCEPT = [
    'Every exit gate listed has a GateRecord from an independent fwaste-gaterun rerun, verified offline by '
    'fwaste-verify',
    'Every cap gate has a passing GateRecord, or a failing GateRecord with its disposition recorded in the milestone '
    'record: the invoked kill (preserved and withdrawn outputs) or the on-fail behaviour listed',
    'Every OPEN item due at this milestone is resolved, or re-dated with a reason and its degraded behaviour',
    'fwaste-verify beads audit reports no closed bead without evidence']
prev = None
SMS = {""")

# 6. curated context from the cod3 review
rep("NOCODE = {", '''for _k, _v in {'BD-115b': ['ADR-OBL-06'], 'BD-174': ['ADR-TWIN-16']}.items():
    CURATED_ADD.setdefault(_k, []).extend(_v)
CURATED_SUBSEC['BD-155'] = ['52.1']
CURATED_NOTES.update({
    'BD-013': 'G-CLAIM-1: a point request against a set-only quantity returns the set with REF-230 (exit 3); a '
              'caller that asks for a member by method is exempt. Test both the returned set with its code and the '
              'exempt member request. REF-904 is shared: this bead builds contradiction sets in the claim core and '
              'refuses a point read of one; the twin compiler\\'s refusal and its empty-set fixture KA-64c belong to '
              'BD-042. GATE-CLAIM-01 runs `xtask check-envelopes` over the whole KA corpus, which BD-024 registers: '
              'until BD-024 closes the check runs over this bead\\'s own fixtures, and the full-corpus run is part of '
              'the gate rerun that M0 requires.',
    'BD-026': 'The record shows, for each of the three architectures and each of the four reference decisions (a '
              'marginal stop that changes dump trips; a special-waste commitment that crosses an airspace '
              'constraint; internalization competing with third-party demand; revenue assurance that changes actual '
              'collections), the executable path or the task disabled by name, and the declared error budget with '
              'its evidence. At M0 + 6 weeks the executable evidence is BD-025\\'s KA matrix and the E124 trace. '
              'Where a module is not built yet (the marginal-stop witness in BD-073, the lift ledger in BD-071, the '
              'conditional limit price in BD-123), the record names that bead and the check it will run, and the '
              'budget is re-verified when it closes. Tests: a record whose scores are entered by hand, with neither '
              'an executable path nor a named provider, fails verification; a candidate that seals an omitted '
              'control without disabling the task fails; the losers keep their Appendix A.1 verdicts, and a '
              'non-default winner supersedes ADJ-27\\'s default with a dated record.',
    'BD-051': 'The three candidate cards (paper/OCC, food waste, ferrous scrap) are gate fixtures authored here; '
              'they do not wait for the W2 organics pack (BD-054). Bundle binding and its mutation refusals come from '
              'BD-055 (REF-513), a dependency. GATE-MAT-01 is a `cap` gate: if FrankenSim pin skew makes it fail, '
              'this bead closes with OPEN-MAT-2\\'s fail-closed default recorded (no parity claims) instead of a '
              'passing parity record.',
    'BD-084': 'This bead closes the λ-certified M1 arm of GATE-DECIDE-01; BD-084a closed the closed-form M0 arm '
              'under its own record. Test that the quote consumes a certified λ: under the J2 annual tonnage cap '
              '(Contemporaneous regime, §4.3) λ is recomputed and the robust-accept band moves, which the closed-form '
              'card cannot reproduce. The duplicate-lift refusal is raised through BD-071\\'s lift ledger, a '
              'dependency. KA rows compare at their stated digits (T* = 13.18 yr against 13.1771766869…).',
    'BD-115b': 'Recovery is lexicographic inside the applicable constraints: life safety and containment, then legal '
               'duties, then service, then cost (ADR-OBL-06). Test a storm case in which a cash-cheaper recovery '
               'loses to a safer one, and a no-op or abandonment that leaves the breach and its liabilities in place '
               '(REF-132). The check that refusing remediation scores worse than the best feasible recovery uses '
               'BD-103\\'s scorer, a dependency.',
    'BD-119b': 'This bead owns the independent exact references OR-WST-06..08; they verify on their own, before '
               'BD-103b compares the scorer with them. The planted-exploit suite belongs to BD-105 and the incident '
               'drills to BD-112; neither is a closing condition here. The 7% real reruns use the dated cash flows '
               'in Appendix K.6 ("Timing for the 7% real reruns").',
    'BD-136a': 'Two checked records, independent of the M1 JoinReport (BD-136): the consent request, dated on or '
               'before 2027-01-15, and the receipt of a consented, minimized sample with real join multiplicities, '
               'dated on or before 2027-04-11. Before BD-028 and BD-021 close, both use the ADR-VER-05 Records and '
               'bootstrap routes. A missed date is recorded with its actual date, never hidden; KILL-WEDGE-DATA is '
               'decided at M1 by BD-136.',
    'BD-136': 'Two closing routes. Success: the JoinReport, the decision-specific data contract and a first useful '
              'decision result (ADR-FIELD-02). No consented sample by M1: the KILL-WEDGE-DATA disposition is recorded '
              '(FL-1 Shadow to M3; real-world claims narrow to synthetic + public) and the bead closes on that '
              'record, so the synthetic Shadow work (BD-138, GATE-FIELD-04) and M2 are never blocked on the sample.',
    'BD-140a': 'Pin a dated source contract before reading data: MI EGLE "Report of Solid Waste Landfilled" '
               '(`mi.rswl`, FY2025, published 2026-03-11; facility versus EGLE years) or NC DEQ Solid Waste Annual '
               'Report (`nc.swar`, FY24-25; remaining permitted and constructed capacity, last survey date) '
               '(Appendix E). Declare the holdout cut before the data are read (GATE-TWIN-01). The dialect fixture '
               'asserts the state-specific fields, and the card bench reproduces that state\\'s own capacity table. '
               'BD-140 reuses this adapter for the holdout state.',
    'BD-147': 'Positive fixtures as well as the refusal: a dated SEC event and a dated DOJ decree, each with valid and '
              'known dates and release rights, and a positive `fwaste market legal --decree <id>` lookup returning '
              'a `LegalMarketDefinition`. REF-402 (catchment HHI stated as a legal market) is a shared guard: BD-047 '
              'tests it in the F3 rankings, this bead at the legal-market read.',
    'BD-155': 'Plant each kill\\'s trigger as the §52.1 register states it, not a generic failure (for example '
              'KILL-STREAM-TRUTH at > 2x gym runtime, KILL-ACCT-FOLD at > 10% of gym CPU, KILL-AIR-LAMBDA when λ '
              'intervals flip > 50% of the cards). Only kills whose capability exists by M1.5 join the gate; later '
              'ones join at their own milestone. Positive tasks run on the real implementations: the wedge runner-up '
              'from BD-026\\'s record, the E124 card from BD-084 and GATE-ACCT-02 from BD-118, all dependencies. The '
              'twin positive ranking uses the holdout state BD-140a chose (MI or NC).',
    'BD-161': 'Next actions are `{kind: cmd | human, argv, why}` (ADR-SURF-02 item 12; the envelope example and the '
              '`NextAction` type match it). The e2e script renders each of the five views from a real envelope: '
              'triage (BD-031), the DecisionCard (BD-084), lift (BD-071), twin market (BD-121) and a gym receipt '
              '(BD-103), all dependencies. It checks that the cockpit dispatches only read-only verbs and that a '
              '`human` next action is shown, never run.',
    'BD-174': 'Invalidation runs over the typed `IdentityRelation`s from BD-040b (a dependency) and over '
              'contradiction-procurement results: each task\\'s resolving evidence feeds the graph (ADR-TWIN-16). '
              'REF-915 is this gate\\'s refusal; REF-712 and REF-713 belong to the M3 capacity-rights and resilience '
              'gates and are only propagated here.',
})
NOCODE = {''')

open(P, 'w').write(s)
print('patched')
