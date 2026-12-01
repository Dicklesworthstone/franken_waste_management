#!/usr/bin/env bash
# GATE-SCOPE-01 / BD-010: `xtask check-allowlist` end to end, kept as the bead's bootstrap evidence (ADR-VER-05).
#
# Before the verb registry exists (BD-014) the check is driven through its binary: the gate_scope_01 suite writes
# real fixture workspaces, runs the compiled `xtask` on each and on this repository, and prints one ADR-VER-04 line
# per step. See tests/e2e/bootstrap.sh for the bundle it writes to evidence/bootstrap/BD-010/.
exec bash "$(dirname "${BASH_SOURCE[0]}")/../bootstrap.sh" BD-010 15 -p xtask --test gate_scope_01
