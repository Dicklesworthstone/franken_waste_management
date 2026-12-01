"""Bead-review recheck (2026-12-01): GATE-TWIN-03 gets separate registration and scoring register rows."""
import os
import shutil

HERE = os.path.dirname(os.path.abspath(__file__)) + '/../plan_parts/'
BAK = os.path.join(os.path.dirname(os.path.abspath(__file__)), '.backup') + '/'
os.makedirs(BAK, exist_ok=True)
p = HERE + '70_part_VII.md'
shutil.copy(p, BAK + '70_part_VII.md.pre13')
s = open(p).read()
old = ("| GATE-TWIN-03 | 37.6 | exit | PF | Top-100 sets registered, externally timestamped, before the first TX or MI "
       "release after M0; scored at M2 | Blocks M1.5 |")
new = ("| GATE-TWIN-03 (registration) | 37.6 | exit | PF | Top-100 sets registered, externally timestamped, before the "
       "first TX or MI release after M0; a later timestamp fails | Blocks M1.5 |\n"
       "| GATE-TWIN-03 (M2 scoring) | 37.6 | review | PF | The registered sets scored at M2 under their own record "
       "(split from the registration row in bead review; the plan sets no pass line, so the score is reported) | "
       "Reported at M2; never a prerequisite |")
assert s.count(old) == 1, s.count(old)
s = s.replace(old, new)
open(p, 'w').write(s)
print('register edited')
