#!/usr/bin/env bash
# GATE-DATA-01 / BD-000: verify the day-1 capture offline, from the manifest and the WARC bytes (never re-fetching).
#
#   bash tests/e2e/gate-data-01/bd-000.sh <run-id>
#
# Steps (one ADR-VER-04 JSON line each, on stdout and in data/week1/<run-id>/verify.jsonl):
#   1. MANIFEST.sha256 checks every bundle file; WARC.sha256 checks every WARC and CDX of the run.
#   2. Both RFC 3161 tokens verify against MANIFEST.sha256 and are dated on or before the 2026-12-31 deadline.
#   3. report.py recomputed from the WARC bytes equals the stored report.json, and the gate families are complete.
#   4. Planted negatives: a tampered log, a missing bundle file and a tampered manifest each fail verification.
# A failing step prints its output and the next action. Exit 0 only if every step passes.
set -uo pipefail
RUN_ID="${1:?usage: bd-000.sh <run-id>}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../.." && pwd)"
cd "$ROOT" || exit 5
B="evidence/bootstrap/BD-000"
[[ "$RUN_ID" =~ ^[A-Za-z0-9][A-Za-z0-9_.-]*$ ]] || exit 2
RUN="data/week1/$RUN_ID"
# A clean runner checkout has no captures. Keep all writes here, never
# below the retained input root. The signed log uses only relative names.
SOURCE="${FWASTE_WEEK1_SOURCE:-$ROOT}"
[[ "$SOURCE" == /* ]] || exit 2
mkdir -p "$RUN" || exit 5
stamp="$(date -u +%Y%m%dT%H%M%SZ)" || exit 5
WORK="$(mktemp -d "$RUN/verify-$stamp.XXXXXXXX")" || exit 5
LOG="$RUN/verify.jsonl"
FAILS=0

step() { # step <name> <next-action> <command...>
  local name="$1" next="$2"; shift 2
  local t0 t1 out rc digest
  t0=$(python3 -c 'import time; print(int(time.time()*1000))')
  out="$("$@" 2>&1)"; rc=$?
  t1=$(python3 -c 'import time; print(int(time.time()*1000))')
  digest=$(printf '%s' "$out" | shasum -a 256 | cut -d' ' -f1)
  python3 -I -c 'import json,sys; a=sys.argv; print(json.dumps({"log":"ADR-VER-04","gate":"GATE-DATA-01","bead":"BD-000",
    "run_id":a[1],"step":a[2],"command":a[3],"exit_code":int(a[4]),"envelope_digest":"sha256:"+a[5],
    "duration_ms":int(a[6]),"refusal_codes":[] if a[4]=="0" else ["step-failed"],"next_actions":[] if a[4]=="0" else [a[7]]}))' \
    "$RUN_ID" "$name" "$*" "$rc" "$digest" "$((t1 - t0))" "$next" | tee -a "$LOG"
  if [ "$rc" -ne 0 ]; then
    FAILS=$((FAILS + 1)); printf '  FAILED %s:\n%s\n  next: %s\n' "$name" "$out" "$next" >&2
  fi
}

expect_fail() { "$@" >/dev/null 2>&1 && return 1 || return 0; }

check_bundle() { (cd "$1" && shasum -a 256 -c --quiet MANIFEST.sha256); }

tsa_ok() { # verify a token and its date
  local tsa="$1" ca="$2"; shift 2
  openssl ts -verify -data "$B/MANIFEST.sha256" -in "$B/timestamps/$tsa.tsr" -CAfile "$ca" "$@" || return 1
  local d; d=$(openssl ts -reply -in "$B/timestamps/$tsa.tsr" -text | sed -n 's/^Time stamp: //p')
  python3 -I -c 'import sys,datetime; d=datetime.datetime.strptime(" ".join(sys.argv[1].split()[:4]), "%b %d %H:%M:%S %Y"); print(d); sys.exit(0 if d.date() <= datetime.date(2026,12,31) else 1)' "$d"
}

warc_matches() {
  (cd "$SOURCE" && shasum -a 256 -c --quiet "$ROOT/$B/WARC.sha256")
}

report_matches() {
  python3 -I -B tools/week1_capture/report.py "$RUN_ID" --capture-root "$SOURCE" --bundle "$WORK/recomputed" || return 1
  cmp "$WORK/recomputed/report.json" "$B/report.json" && \
    python3 -I -c 'import json,sys; r=json.load(open(sys.argv[1])); sys.exit(0 if r["gate_families_complete"] and r["within_deadline"] else 1)' "$B/report.json"
}

planted() { # copy the bundle, damage it, and require verification to fail
  local kind="$1" c="$WORK/planted-$1"
  mkdir -p "$c" && cp -R "$B/." "$c/"
  case "$kind" in
    tampered-log) printf '{"tampered":true}\n' >> "$c/e2e.jsonl" ;;
    missing-file) mv "$c/report.md" "$c/report.md.moved" ;;
    tampered-manifest) sed -i.bak '1s/^./0/' "$c/MANIFEST.sha256" && mv "$c/MANIFEST.sha256.bak" "$WORK/" ;;
  esac
  if [ "$kind" = tampered-manifest ]; then
    expect_fail openssl ts -verify -data "$c/MANIFEST.sha256" -in "$c/timestamps/freetsa.tsr" \
      -CAfile "$c/timestamps/freetsa-cacert.pem" -untrusted "$c/timestamps/freetsa-tsa.crt"
  else
    expect_fail check_bundle "$c"
  fi
}

step bundle-manifest "re-run tools/week1_capture/finalize.sh $RUN_ID only if the bundle was never anchored; otherwise restore it from git" check_bundle "$B"
step warc-manifest "restore the WARCs of $RUN from their backup; they cannot be re-fetched as of the capture date" warc_matches
step rfc3161-freetsa "re-anchor with finalize.sh before 2026-12-31, or record the miss (KILL-DATA-EROSION)" tsa_ok freetsa "$B/timestamps/freetsa-cacert.pem" -untrusted "$B/timestamps/freetsa-tsa.crt"
step rfc3161-digicert "re-anchor with finalize.sh before 2026-12-31, or record the miss (KILL-DATA-EROSION)" tsa_ok digicert /etc/ssl/cert.pem
step report-from-warc-bytes "read $B/report.md: an incomplete family names its alternate" report_matches
for k in tampered-log missing-file tampered-manifest; do
  step "planted-$k" "verification accepted a damaged bundle: the checker is broken" planted "$k"
done
echo "verify: $FAILS failing step(s); log $LOG"
exit $((FAILS > 0 ? 8 : 0))
