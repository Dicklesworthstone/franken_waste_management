#!/usr/bin/env bash
# BD-011 / GATE-CORE-03 (wire part): fwaste-wire end to end, kept as the bead's bootstrap evidence (ADR-VER-05).
#
# No verb exists until BD-014, so the run drives the crate through its library and test entry points: every
# fwaste-wire test (unit, the wire_e2e suite against the hand-written golden envelope, and the compile-fail doc
# tests proving a no-claim flag cannot be set true). wire_e2e prints one ADR-VER-04 line per step. See
# tests/e2e/bootstrap.sh for the bundle it writes to evidence/bootstrap/BD-011/.
exec bash "$(dirname "${BASH_SOURCE[0]}")/../bootstrap.sh" BD-011 5 -p fwaste-wire
