"""Bead-review round 2 plan edits (2026-12-01): split mixed-stage beads, WP-08 range, bootstrap evidence bundle."""
import os
import shutil

HERE = os.path.dirname(os.path.abspath(__file__)) + '/../plan_parts/'
BAK = os.path.join(os.path.dirname(os.path.abspath(__file__)), '.backup') + '/'
os.makedirs(BAK, exist_ok=True)


def edit(name, pairs):
    p = HERE + name
    shutil.copy(p, BAK + name + '.pre12')
    s = open(p).read()
    for o, n in pairs:
        assert s.count(o) == 1, (name, s.count(o), o[:80])
        s = s.replace(o, n)
    open(p, 'w').write(s)


edit('80_part_VIII.md', [
    ("| BD-006 | Restore drill, payload expiry, semantic drift fixtures (v1.2 R10/A15/A18) | BD-001, BD-004 | "
     "GATE-DATA-05 (M0); GATE-DATA-04 (M1) |",
     "| BD-006 | Restore drill and payload expiry (v1.2 R10/A15) | BD-001, BD-004 | GATE-DATA-05 (M0) |\n"
     "| BD-006b | Semantic drift fixtures (v1.2 A18; split from BD-006 in bead review) | BD-001, BD-004 | "
     "GATE-DATA-04 (M1) |"),
    ("| BD-045 | Forecast tape: top-100 sets registered | BD-043, BD-016, BD-140a | GATE-TWIN-03 (M1.5) |",
     "| BD-045 | Forecast tape: top-100 sets registered with an external timestamp | BD-043, BD-016, BD-140a | "
     "GATE-TWIN-03 registration (M1.5), timestamped before the first TX or MI release after M0 |\n"
     "| BD-045b | Forecast tape: registered top-100 sets scored (split from BD-045 in bead review) | BD-045 | "
     "GATE-TWIN-03 scoring (M2), under its own record |"),
    ("| BD-119 | Exact-oracle family OR-WST-01..08 (v1.2 E08) | BD-100, BD-020 | OR-WST-01..05 exact (M1); "
     "06..08 at M1.5 |",
     "| BD-119 | Exact-oracle family OR-WST-01..05 (v1.2 E08) | BD-100, BD-020 | OR-WST-01..05 exact (M1) |\n"
     "| BD-119b | Exact oracles OR-WST-06..08 (v1.2 E08; split from BD-119 in bead review) | BD-119 | "
     "OR-WST-06..08 exact (M1.5) |"),
    ("| BD-103 | Score under `ObjectiveConvention`; joint continuation; value-error certification (v1.2 E01–E05) | "
     "BD-102, BD-087, BD-099, BD-104, BD-111, BD-119 | GATE-GYM-04, GATE-GYM-STOCK-01, GATE-GYM-05, GATE-GYM-06 |",
     "| BD-103 | Score under `ObjectiveConvention`; joint continuation; value-error certification (v1.2 E01–E05) | "
     "BD-102, BD-087, BD-099, BD-104, BD-119 | GATE-GYM-04 on OR-WST-01..05 (M1); GATE-GYM-STOCK-01 |\n"
     "| BD-103b | Arrival-tape coupling and bridge validation against the full-event oracle (split from BD-103 in "
     "bead review) | BD-103, BD-111, BD-119b | GATE-GYM-04 on OR-WST-06..08 (M1.5); GATE-GYM-05; GATE-GYM-06 |"),
    ("| `fwaste-mirror`, `fwaste-ingest` | Week 1–M0 | BD-000..006 | 5 |",
     "| `fwaste-mirror`, `fwaste-ingest` | Week 1–M0 | BD-000..006, BD-006b | 5 |"),
    ("| BD-040..047, BD-140a | 3 + 3 |", "| BD-040..047, BD-045b, BD-140a | 3 + 3 |"),
    ("| `fwaste-disposal` | M1 | BD-080..088, BD-082b, BD-083b, BD-085b, BD-086b, BD-087b, BD-087c, BD-112b | 8 + 2 |",
     "| `fwaste-disposal` | M1–M2 | BD-080..088, BD-082b, BD-083b, BD-085b, BD-086b, BD-087b, BD-087c, BD-112b | "
     "9 + 1 |"),
    ("| BD-019, BD-099..114, BD-102b, BD-109b, BD-111b, BD-119, BD-149 | 17 + 5 |",
     "| BD-019, BD-099..114, BD-102b, BD-103b, BD-109b, BD-111b, BD-119, BD-119b, BD-149 | 17 + 5 |"),
])
edit('70_part_VII.md', [
    ("""    its own recorded test run: the command, its ADR-VER-04 logs and the source revision, stored in the CAS. When
    BD-028 and BD-021 close, `fwaste-gaterun` reruns those tests from a clean checkout and issues their
    `GateRecord`s, and the BD-022 audit reopens any whose rerun fails. M0 cannot close until every bootstrap
    closure has its `GateRecord`.""",
     """    its own recorded test run, kept as a hash-addressed evidence bundle under `evidence/bootstrap/BD-xxx/`: the
    exact command, its ADR-VER-04 log, the source revision and a SHA-256 manifest of those files, checkable with
    `shasum -a 256 -c` before any FrankenWaste tool exists. The bundles are imported into the CAS when BD-015
    closes. When BD-028 and BD-021 close, `fwaste-gaterun` reruns those tests from a clean checkout and issues
    their `GateRecord`s, and the BD-022 audit reopens any whose rerun fails. The day-1 capture BD-000 closes the
    same way, since the mirror chain waits on it; its rerun verifies the stored bytes and never re-fetches. M0
    cannot close until every bootstrap closure has its `GateRecord`."""),
])
print('plan parts edited')
