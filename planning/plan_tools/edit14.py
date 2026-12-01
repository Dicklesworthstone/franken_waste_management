"""Bead review round 3: the K.6 discounting check names both oracle beads after the BD-119 split."""
import glob
import os
import shutil

HERE = os.path.dirname(os.path.abspath(__file__)) + '/../plan_parts/'
BAK = os.path.join(os.path.dirname(os.path.abspath(__file__)), '.backup') + '/'
os.makedirs(BAK, exist_ok=True)
old = 'BD-119 also runs each at 7%\nreal to check discounting.'
new = 'BD-119 (01..05) and BD-119b (06..08)\nalso run each at 7% real to check discounting.'
hits = [p for p in glob.glob(HERE + '*.md') if old in open(p).read()]
assert len(hits) == 1, hits
p = hits[0]
shutil.copy(p, BAK + os.path.basename(p) + '.pre14')
s = open(p).read()
assert s.count(old) == 1
open(p, 'w').write(s.replace(old, new))
print('edited', os.path.basename(p))
