"""Bead review round 3 recheck: KA-05 rev 4's seven-place AUF; D.1 shows 1.10231131 as a display value."""
import glob
import os
import shutil

HERE = os.path.dirname(os.path.abspath(__file__)) + '/../plan_parts/'
BAK = os.path.join(os.path.dirname(os.path.abspath(__file__)), '.backup') + '/'
os.makedirs(BAK, exist_ok=True)
FILES = {os.path.basename(p): open(p).read() for p in glob.glob(HERE + '*.md')}


def edit(old, new):
    hits = [f for f, s in FILES.items() if old in s]
    assert len(hits) == 1 and FILES[hits[0]].count(old) == 1, (hits, old[:80])
    FILES[hits[0]] = FILES[hits[0]].replace(old, new)


edit('â = 500,000 / 889,230.77 = 0.5622840 is shown as 0.562284', 'â = 500,000 / 889,230.77 = 0.5622837 is shown as 0.562284')
edit('1 st = 907,184,740,000 µg; 1 t = 10¹² µg; 1 t = 1.10231131 st.',
     '1 st = 907,184,740,000 µg; 1 t = 10¹² µg; 1 t = 1/0.90718474 st exactly, displayed as 1.10231131 st.')

for f, s in FILES.items():
    p = HERE + f
    if open(p).read() != s:
        shutil.copy(p, BAK + f + '.pre16')
        open(p, 'w').write(s)
        print('edited', f)
