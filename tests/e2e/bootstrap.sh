#!/usr/bin/env bash
# Bootstrap closure evidence (ADR-VER-05 as amended): run a bead's test suite and keep the run as a hash-addressed
# bundle in evidence/bootstrap/<BD>/, for the beads that fwaste-gaterun (BD-028), fwaste-verify (BD-021), the e2e
# harness (BD-023) or the bead-closure audit (BD-022) depend on.
#
#   bash tests/e2e/bootstrap.sh <BD-xxx> <min-steps> <cargo test arguments...>
#
# The suite prints one ADR-VER-04 JSON line per step (`{"bead":"<BD>",...}`). The bundle holds the exact command,
# those lines (e2e.jsonl), the full output, the source revision and MANIFEST.sha256, which checks with
# `shasum -a 256 -c MANIFEST.sha256` before any FrankenWaste tool exists. The script then plants a tampered log and
# a missing file, each of which must fail that check. Exit 0 only if the suite passed, logged at least <min-steps>
# steps under this run id, and the bundle verifies.
#
# With BOOTSTRAP_E2E=<script>, the bead's e2e script also runs under the same run id after the suite. Its output is
# kept as e2e-script-output.txt, its step lines join e2e.jsonl, and a non-zero exit fails the bundle.
set -uo pipefail
BEAD="${1:?usage: bootstrap.sh <BD-xxx> <min-steps> <cargo test args...>}"
MIN="${2:?usage: bootstrap.sh <BD-xxx> <min-steps> <cargo test args...>}"
shift 2
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT" || exit 5
B="evidence/bootstrap/$BEAD"
RUN_ID="$(echo "$BEAD" | tr 'A-Z' 'a-z')-$(date -u +%Y%m%dT%H%M%SZ)"
TESTED=(crates registries tests Cargo.toml Cargo.lock rust-toolchain.toml AGENTS.md)
E2E="${BOOTSTRAP_E2E:-}"
if [ -n "$E2E" ] && [ ! -f "$E2E" ]; then echo "bootstrap $BEAD: no e2e script at $E2E" >&2; exit 5; fi

if [ -n "$(git status --porcelain -- "${TESTED[@]}")" ]; then
  echo "bootstrap $BEAD: commit the source first; the bundle must name the exact revision it tested" >&2
  git status --short -- "${TESTED[@]}" >&2
  exit 5
fi
mkdir -p "$B"
CMD=(cargo test -j 1 --locked "$@" -- --nocapture --test-threads 1)
{
  echo "# $BEAD bootstrap closure, run from the repository root (ADR-VER-05). FWASTE_E2E_RUN_ID reaches the tests;"
  echo "# FWASTE_BOOTSTRAP_BEAD names the bundle this run is still writing, which the bundle check cannot yet verify."
  echo "FWASTE_E2E_RUN_ID=$RUN_ID FWASTE_BOOTSTRAP_BEAD=$BEAD RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID,FWASTE_BOOTSTRAP_BEAD ${CMD[*]}"
  [ -n "$E2E" ] && echo "FWASTE_E2E_RUN_ID=$RUN_ID bash $E2E"
  echo "# written and checked by: ${E2E:+BOOTSTRAP_E2E=$E2E }bash tests/e2e/bootstrap.sh $BEAD $MIN $*"
} > "$B/command.txt"
{
  echo "revision $(git rev-parse HEAD)"
  echo "tested_paths_clean yes (${TESTED[*]})"
  echo "local_toolchain $(rustc --version 2>/dev/null || echo unknown)"
} > "$B/source_revision.txt"

start=$(date +%s)
FWASTE_E2E_RUN_ID="$RUN_ID" FWASTE_BOOTSTRAP_BEAD="$BEAD" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID,FWASTE_BOOTSTRAP_BEAD \
  "${CMD[@]}" > "$B/test-output.txt" 2>&1
rc=$?
echo "wall_seconds $(( $(date +%s) - start ))" >> "$B/source_revision.txt"
grep -oE '\[RCH\] remote [^ ]+' "$B/test-output.txt" | head -1 | sed 's/^\[RCH\] remote /build_worker /' >> "$B/source_revision.txt"
e2e_rc=0
OUTPUTS=("$B/test-output.txt")
if [ -n "$E2E" ]; then
  FWASTE_E2E_RUN_ID="$RUN_ID" bash "$E2E" > "$B/e2e-script-output.txt" 2>&1 < /dev/null
  e2e_rc=$?
  echo "e2e_script $E2E exit $e2e_rc" >> "$B/source_revision.txt"
  OUTPUTS+=("$B/e2e-script-output.txt")
fi
# With --nocapture, libtest prints "test <name> ... " before a test's first output line, so each step line is taken
# from the first `{"bead":"<BD>"` to the end of its line, wherever it starts.
grep -ohE "\{\"bead\":\"$BEAD\",.*\}$" "${OUTPUTS[@]}" > "$B/e2e.jsonl"
steps=$(grep -c "\"run_id\":\"$RUN_ID\"" "$B/e2e.jsonl")
results=$(grep -E '^test result:' "$B/test-output.txt")
echo "$BEAD: suite exit $rc; e2e script exit $e2e_rc; $steps ADR-VER-04 steps under $RUN_ID"
echo "$results"
if [ "$rc" -ne 0 ] || [ "$e2e_rc" -ne 0 ] || [ "$steps" -lt "$MIN" ] || [ -z "$results" ] || echo "$results" | grep -qv 'test result: ok\.'; then
  echo "bootstrap $BEAD: the suite or e2e script failed, logged fewer than $MIN steps, or ran without this run id; see $B/test-output.txt" >&2
  grep -E 'panicked|FAILED|^envelope:|next:|RCH-E[0-9]+' "$B/test-output.txt" | head -40 >&2
  exit 8
fi

( cd "$B" && find . -type f ! -name MANIFEST.sha256 | LC_ALL=C sort | sed 's|^\./||' \
    | while read -r f; do shasum -a 256 "$f"; done ) > "$B/MANIFEST.sha256"
(cd "$B" && shasum -a 256 -c --quiet MANIFEST.sha256) || { echo "bootstrap $BEAD: fresh manifest does not verify" >&2; exit 8; }

WORK="$(mktemp -d "${TMPDIR:-/tmp}/bootstrap-planted.XXXXXX")"
mkdir -p "$WORK/tampered" "$WORK/missing"
cp -R "$B/." "$WORK/tampered/" && printf '{"tampered":true}\n' >> "$WORK/tampered/e2e.jsonl"
cp -R "$B/." "$WORK/missing/" && mv "$WORK/missing/test-output.txt" "$WORK/missing-test-output.txt"
for k in tampered missing; do
  if (cd "$WORK/$k" && shasum -a 256 -c --quiet MANIFEST.sha256 >/dev/null 2>&1); then
    echo "bootstrap $BEAD: the planted $k bundle verified; the check is broken" >&2
    exit 8
  fi
done
echo "bundle $B verifies; planted tampered-log and missing-file bundles are rejected"
