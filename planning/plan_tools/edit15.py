"""Bead review round 3 (2026-12-01) plan fixes: KA-05 rev 4 arithmetic, P06 wording left behind in §25.1 and
ADR-AIR-01, gate-heading timing vs class, no-code bead records, GATE-GYM-04 arms, the unowned wasm-v1 interpreter."""
import glob
import os
import re
import shutil

HERE = os.path.dirname(os.path.abspath(__file__)) + '/../plan_parts/'
BAK = os.path.join(os.path.dirname(os.path.abspath(__file__)), '.backup') + '/'
os.makedirs(BAK, exist_ok=True)
FILES = {os.path.basename(p): open(p).read() for p in glob.glob(HERE + '*.md')}


def edit(old, new):
    hits = [f for f, s in FILES.items() if old in s]
    assert len(hits) == 1 and FILES[hits[0]].count(old) == 1, (hits, old[:80])
    FILES[hits[0]] = FILES[hits[0]].replace(old, new)


# 1. KA-WST-05: a new revision corrects rev 2 and rev 3 (revisions are immutable, ADR-VER-06)
edit('''- **KA-WST-05 rev 3** (review R-A L1). â = 0.562284 (0.5623 rounded): 500,000 / 0.562284 = 889,231 cy;
  500,000 / 0.5623 = 889,205.''', '''- **KA-WST-05 rev 3** (review R-A L1). â = 0.562284 (0.5623 rounded): 500,000 / 0.562284 = 889,231 cy;
  500,000 / 0.5623 = 889,205.
- **KA-WST-05 rev 4** (bead review). Rev 2 and rev 3 misstate the division: 500,000 / 0.5623 = 889,205.05 and
  500,000 / 0.562284 = 889,230.35. The gross volume comes from the unrounded inputs: V_w + V_c =
  769,230.77 + 120,000 = 889,230.77 cy (shown 889,231). â = 500,000 / 889,230.77 = 0.5622840 is shown as 0.562284
  or 0.5623; a printed AUF is a display assertion, never a divisor in the fixture.''')
edit('''  - KA-WST-05 is corrected: with Gross â = 0.562284 (0.5623 rounded), 500,000/0.562284 = 889,231 cy
    *already includes* cover.''', '''  - KA-WST-05 is corrected (rev 4): the gross volume V_w + V_c = 889,230.77 cy (shown 889,231), computed from
    the unrounded inputs, *already includes* cover; â = 0.562284 (0.5623 rounded) is a display value.''')

# 2. P06 replaced the status lattice; two places still said otherwise
edit('- the status lattice;\n', '- the independent zone-state axes (review P06);\n')
edit('`CellBucket`s with precedence and the status lattice.',
     '`CellBucket`s with precedence and the independent zone-state axes (review P06).')

# 3. gate headings give timing; the register gives class
edit('''  - A milestone that depends on its own future offset is a plan defect''',
     '''  - A gate heading such as "(M1 exit)" says when the gate is evaluated; its class is the §51 Class column
    (added in bead review). GATE-TWIN-01, for example, is evaluated at M1 exit and is a `cap` gate.
  - A milestone that depends on its own future offset is a plan defect''')

# 4. how a bead with no product code closes
edit('''- **ADR-VER-06. Known answers are immutable.**''',
     '''  - **Records (added in bead review).** A bead with no product code (an owner filing, a decision record, the
    docs check) closes on a dated, signed record checked by a registered command, for example BD-152's filing
    check. `fwaste-gaterun` runs that check and issues the `GateRecord`; before BD-028 and BD-021 close, the
    bootstrap route above applies.
- **ADR-VER-06. Known answers are immutable.**''')

# 5. GATE-GYM-04: one register row per stage (the perfect-information case is OR-WST-07, due at M1.5)
row = [l for f, s in FILES.items() for l in s.split('\n') if l.startswith('| GATE-GYM-04 | 42.10 |')]
assert len(row) == 1, row
edit(row[0] + '\n', '| GATE-GYM-04 (M1 arm) | 42.10 | exit | OR | Exact-oracle family OR-WST-01..05; PX-WST-40 "both" '
     'refused (v1.2 E08) | Blocks M1 |\n'
     '| GATE-GYM-04 (M1.5 arm) | 42.10 | exit | OR | OR-WST-06..08, incl. perfect-information value > attainable '
     '(OR-WST-07); split from the M1 row in bead review | Blocks M1.5 |\n')

# 6. wasm-v1 (§42.3: "follows at M2") had no bead
row = [l for f, s in FILES.items() for l in s.split('\n') if l.startswith('| BD-111b |')]
assert len(row) == 1, row
edit(row[0] + '\n', row[0] + '\n| BD-099b | `wasm-v1` policy interpreter: sandboxed, no host imports (ADR-GYM-18; added in '
     'bead review) | BD-099 | A frozen `wasm-v1` artifact replays bitwise on 2 worlds; an artifact requesting a host '
     'import is refused with REF-601 (M2) |\n')
edit('| BD-019, BD-099..114, BD-102b, BD-103b,', '| BD-019, BD-099..114, BD-099b, BD-102b, BD-103b,')

for f, s in FILES.items():
    p = HERE + f
    if open(p).read() != s:
        shutil.copy(p, BAK + f + '.pre15')
        open(p, 'w').write(s)
        print('edited', f)
