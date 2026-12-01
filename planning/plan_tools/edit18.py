"""Bead review round 4 (cod3): per-arm register rows for gates closed by two beads, dependency edges the beads'
own tests need, BD-136's no-sample closure, one next-action shape, the food-waste card owner, OR-WST-07/08 timing."""
import glob
import os
import shutil

HERE = os.path.dirname(os.path.abspath(__file__)) + '/../plan_parts/'
BAK = os.path.join(os.path.dirname(os.path.abspath(__file__)), '.backup') + '/'
os.makedirs(BAK, exist_ok=True)
FILES = {os.path.basename(p): open(p).read() for p in glob.glob(HERE + '*.md')}


def where(old):
    hits = [f for f, s in FILES.items() if old in s]
    assert len(hits) == 1 and FILES[hits[0]].count(old) == 1, (hits, old[:90])
    return hits[0]


def edit(old, new):
    f = where(old)
    FILES[f] = FILES[f].replace(old, new)


def row(prefix):
    rows = [l for s in FILES.values() for l in s.split('\n') if l.startswith(prefix)]
    assert len(rows) == 1, (prefix, len(rows))
    return rows[0]


def bead(bid, add_deps=(), done_old=None, done_new=None):
    r = row('| %s |' % bid)
    cells = r.split(' | ')
    assert len(cells) == 4, (bid, cells)
    if add_deps:
        deps = [] if cells[2].strip() in ('—', '') else [d.strip() for d in cells[2].split(',')]
        cells[2] = ', '.join(deps + [d for d in add_deps if d not in deps])
    if done_old is not None:
        assert cells[3].count(done_old) == 1, (bid, done_old)
        cells[3] = cells[3].replace(done_old, done_new)
    edit(r, ' | '.join(cells))


# 1. gates closed by two beads at different milestones get one register row per arm (as GATE-GYM-04)
m0_last = row('| GATE-REG-01 | 60.3 |')
edit(row('| GATE-DECIDE-01 | 35.4 |'),
     '| GATE-DECIDE-01 (M1 arm) | 35.4 | exit | KA | E124 card: KA-61/61b/61c/62 as a set, life [8, 20] yr at 7%; '
     '`Indeterminate`, T* 13.18 yr, robust price $61.78/st; the quote consumes a certified λ: under the J2 annual '
     'tonnage cap (Contemporaneous regime, §4.3) λ is recomputed and the band moves (BD-084) | Blocks M1 |')
edit(row('| GATE-TWIN-09 | 36.6 |'),
     '| GATE-TWIN-09 (M1 arm) | 36.6 | exit | KA | Identity fixtures (shared owner/name, MSW + C&D units, parent parcel, '
     'duplicate ids, acquisition, wrong polygon) yield the right relation (v1.2 A16; BD-040b) | Blocks M1 |')
edit(m0_last + '\n', m0_last + '\n'
     '| GATE-DECIDE-01 (M0 arm) | 35.4 | exit | KA | E124 card in closed form: KA-60..62 rev 2 set, λ marked uncertified, '
     'profile as an input file (BD-084a; split from the M1 row in bead review) | Blocks M0 |\n'
     '| GATE-TWIN-09 (M0 arm) | 36.6 | exit | KA | Release-level rights fixtures route correctly (v1.2 A17; BD-003; '
     'split from the M1 row in bead review) | Blocks M0 |\n')
f2 = row('| GATE-FIELD-02 | 32.4 |')
assert f2.endswith('| KILL-WEDGE-DATA at M1 |'), f2
edit(f2, '| GATE-FIELD-02 (checkpoints 1 and 2) | 32.4 | monitor | SC | Request out by 2027-01-15; first consented '
     'sample with real join multiplicities by 2027-04-11; each a dated, signed record (BD-136a) | KILL-WEDGE-DATA at '
     'M1 |\n'
     '| GATE-FIELD-02 (M1 checkpoint) | 32.4 | monitor | SC | `JoinReport` and decision-specific data contract plus a '
     'first useful result by M1 (v1.2 R06; BD-136); with no consented sample, KILL-WEDGE-DATA is recorded instead | '
     'KILL-WEDGE-DATA at M1 |')

# 2. §57 rows: arm selectors, dependencies the beads' own tests need, closure routes
bead('BD-003', done_old='GATE-TWIN-09 rights arm', done_new='GATE-TWIN-09 rights (M0 arm)')
bead('BD-084a', done_old='GATE-DECIDE-01 closed-form arm', done_new='GATE-DECIDE-01 closed form (M0 arm)')
bead('BD-084', ['BD-071'], 'GATE-DECIDE-01 λ-certified arm', 'GATE-DECIDE-01 λ-certified (M1 arm)')
bead('BD-051', ['BD-055'], 'OPEN-MAT-2 closed', 'OPEN-MAT-2 closed, or its fail-closed default (no parity claims) '
     'recorded')
bead('BD-115b', ['BD-103'])
bead('BD-155', ['BD-026', 'BD-084', 'BD-118'])
bead('BD-161', ['BD-031', 'BD-084', 'BD-071', 'BD-121', 'BD-103'])
bead('BD-174', ['BD-040b'])
bead('BD-147', ['BD-140'])
r = row('| BD-140 |')
bead('BD-140', ['BD-140a'], r.split(' | ')[3].rstrip(' |'), r.split(' | ')[3].rstrip(' |') +
     '; the holdout state reuses BD-140a\'s adapter and dialect fixture')
r = row('| BD-136 |')
bead('BD-136', [], r.split(' | ')[3].rstrip(' |'), r.split(' | ')[3].rstrip(' |') +
     '; with no consented sample by M1, closes on the recorded KILL-WEDGE-DATA disposition')

# 3. one next-action shape: ADR-SURF-02 item 12 is the rule; the envelope example and the type follow it
edit('"next_actions": [{ "cmd": "fwaste evidence price --card C-1", "why": "cheapest separating evidence" }],',
     '"next_actions": [{ "kind": "cmd", "argv": ["fwaste", "evidence", "price", "--card", "C-1"],\n'
     '                    "why": "cheapest separating evidence" }],')
edit('pub struct NextAction { pub cmd: String, pub why: String, pub cost: Option<Claim<MoneyRange>> }',
     'pub enum NextActionKind { Cmd, Human }                     // ADR-SURF-02 item 12 (aligned in bead review)\n'
     'pub struct NextAction { pub kind: NextActionKind, pub argv: Vec<String>, pub why: String,\n'
     '    pub cost: Option<Claim<MoneyRange>> }')

# 4. GATE-MAT-01's candidate cards have an owner at M1
edit('round-trip with moisture basis, a\n    year-indexed rate and composition closure;',
     'round-trip with moisture basis, a\n    year-indexed rate and composition closure (gate fixtures authored with '
     'BD-051; they do not wait for the W2\n    organics pack, BD-054; added in bead review);')

# 5. OR-WST-07/08: dated cash flows, so the 7% real reruns have exact answers
edit('scoreable\n  (ADR-GYM-10).\n', 'scoreable\n  (ADR-GYM-10).\n'
     '- **Timing for the 7% real reruns (added in bead review).** The valuation date is t = 0 and one period is one\n'
     '  year. OR-WST-07: the survey is paid at t = 0 and reports at t = 0.5 (on time) or t = 1.5 (late); the build\n'
     '  decision and the early-build cost fall at t = 1; a stockout is paid at t = 2. OR-WST-08: every cash flow\n'
     '  falls at t = 0, so discounting leaves its values and ranking unchanged. The undiscounted answers above stand.\n')

for f, s in FILES.items():
    p = HERE + f
    if open(p).read() != s:
        shutil.copy(p, BAK + f + '.pre18')
        open(p, 'w').write(s)
        print('edited', f)
