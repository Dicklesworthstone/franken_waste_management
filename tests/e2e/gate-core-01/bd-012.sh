#!/usr/bin/env bash
# GATE-CORE-01 / BD-012: `fwaste-core` end to end, kept as the bead's bootstrap evidence (ADR-VER-05).
#
# No verb exists before BD-014, so the suite drives the crate through its library: every test in the package runs
# (unit tests, the compile_fail doctest for INV-CORE-2 and tests/gate_core_01.rs). The gate's own selection,
# `cargo test -p fwaste-core units::`, is a subset of this run. gate_core_01 prints one ADR-VER-04 line per step:
# 7 units, 11 refusals, 8 invariants. See tests/e2e/bootstrap.sh for the bundle it writes to
# evidence/bootstrap/BD-012/.
exec bash "$(dirname "${BASH_SOURCE[0]}")/../bootstrap.sh" BD-012 26 -p fwaste-core
