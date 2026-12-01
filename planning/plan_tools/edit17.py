"""Record the bead-review amendments in the plan's own change log (Part 0)."""
import glob
import os
import shutil

HERE = os.path.dirname(os.path.abspath(__file__)) + '/../plan_parts/'
BAK = os.path.join(os.path.dirname(os.path.abspath(__file__)), '.backup') + '/'
os.makedirs(BAK, exist_ok=True)
old = '      slice, gate and beads; Appendix E.5 (source register) and Appendix L (disposition map).\n'
new = old + '''  - v1.2 bead-review amendments (2026-11-30): made while compiling the plan into br beads and marked "added in
    bead review" where they occur.
    - Delivery: §55.3 makes a gate's milestone a deadline, not a start date; ADR-VER-05 gains the bootstrap route
      (hash-addressed evidence bundles) and the Records route for beads with no product code; ADR-VER-04 gains
      the rule that scripts signal only processes they started.
    - Beads: 35 dependency edges added; mixed-stage beads split (BD-006b, BD-045b, BD-103b, BD-119b); BD-010a and
      BD-099b (`wasm-v1`) added; GATE-TWIN-03 and GATE-GYM-04 registered with one row per arm.
    - Corrections: KA-WST-05 rev 4 (the rev 2 and rev 3 divisions); review P06's independent zone-state axes
      carried into §25.1 and ADR-AIR-01; D.1 shows 1.10231131 st as a display value.
'''
hits = [p for p in glob.glob(HERE + '*.md') if old in open(p).read()]
assert len(hits) == 1, hits
p = hits[0]
s = open(p).read()
assert s.count(old) == 1
shutil.copy(p, BAK + os.path.basename(p) + '.pre17')
open(p, 'w').write(s.replace(old, new))
print('edited', os.path.basename(p))
