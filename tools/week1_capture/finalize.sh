#!/usr/bin/env bash
# BD-000 / GATE-DATA-01: build the bootstrap evidence bundle for a capture run and anchor it externally.
#
#   bash tools/week1_capture/finalize.sh <run-id>
#
# Writes evidence/bootstrap/BD-000/: the exact commands, the ADR-VER-04 log, the inventory and its hash, the source
# revision, the capture report (computed from WARC bytes), WARC.sha256 (every WARC and CDX of the run) and
# MANIFEST.sha256 over all of it. MANIFEST.sha256 is then timestamped by two RFC 3161 authorities (only its
# SHA-256 digest leaves this machine). Verify later with tests/e2e/gate-data-01/bd-000.sh.
set -euo pipefail
RUN_ID="${1:?usage: finalize.sh <run-id>}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
RUN="data/week1/$RUN_ID"
B="evidence/bootstrap/BD-000"
[ -d "$RUN" ] || { echo "no run directory $RUN" >&2; exit 5; }
mkdir -p "$B/urls" "$B/wget-logs" "$B/timestamps"

cp "$RUN/e2e.jsonl" "$B/e2e.jsonl"
cp "$RUN/inventory.sha256" "$B/inventory.sha256"
cp tools/week1_capture/inventory.toml "$B/inventory.toml"
cp "$RUN"/urls/*.txt "$B/urls/"
# wget logs name local absolute paths; the bundle is public, so they are rewritten relative to the repository.
for f in "$RUN"/logs/*.log; do sed "s|$ROOT/||g" "$f" > "$B/wget-logs/$(basename "$f")"; done
cat > "$B/command.txt" <<EOF
# The exact commands of this bootstrap closure (ADR-VER-05 as amended), run from the repository root.
python3 -I tools/week1_capture/capture.py --run-id $RUN_ID
python3 -I tools/week1_capture/report.py $RUN_ID
bash tools/week1_capture/finalize.sh $RUN_ID
# Verify (offline; needs the WARCs under $RUN):
bash tests/e2e/gate-data-01/bd-000.sh $RUN_ID
EOF
{
  echo "capture_tools_commit $(git log -1 --format=%H -- tools/week1_capture/inventory.toml tools/week1_capture/capture.py tools/week1_capture/warcread.py)"
  echo "head $(git rev-parse HEAD)"
  echo "tools_dirty $(git status --porcelain -- tools/week1_capture | wc -l | tr -d ' ')"
} > "$B/source_revision.txt"

python3 -I tools/week1_capture/report.py "$RUN_ID" --bundle "$B" || echo "report: gate incomplete (see report.md)" >&2

( for f in "$RUN"/warc/* "$RUN"/warc-t3-isolated/*; do [ -f "$f" ] && shasum -a 256 "$f"; done ) > "$B/WARC.sha256"
( cd "$B" && find . -type f ! -name MANIFEST.sha256 ! -path './timestamps/*' | LC_ALL=C sort | sed 's|^\./||' \
    | while read -r f; do shasum -a 256 "$f"; done ) > "$B/MANIFEST.sha256"

# RFC 3161: two independent authorities. Only the digest of MANIFEST.sha256 is sent.
OSSL=openssl
T="$B/timestamps"
"$OSSL" ts -query -data "$B/MANIFEST.sha256" -sha256 -cert -out "$T/manifest.tsq"
curl -sS --fail -m 120 -H 'Content-Type: application/timestamp-query' --data-binary "@$T/manifest.tsq" \
  https://freetsa.org/tsr -o "$T/freetsa.tsr"
curl -sS --fail -m 120 -H 'Content-Type: application/timestamp-query' --data-binary "@$T/manifest.tsq" \
  http://timestamp.digicert.com -o "$T/digicert.tsr"
curl -sS --fail -m 120 https://freetsa.org/files/cacert.pem -o "$T/freetsa-cacert.pem"
curl -sS --fail -m 120 https://freetsa.org/files/tsa.crt -o "$T/freetsa-tsa.crt"
{
  echo "manifest_sha256 $(shasum -a 256 "$B/MANIFEST.sha256" | cut -d' ' -f1)"
  for tsa in freetsa digicert; do
    echo "== $tsa: $("$OSSL" ts -reply -in "$T/$tsa.tsr" -text | grep -E '^Time stamp:')"
  done
} > "$T/verify.txt"
"$OSSL" ts -verify -data "$B/MANIFEST.sha256" -in "$T/freetsa.tsr" -CAfile "$T/freetsa-cacert.pem" \
  -untrusted "$T/freetsa-tsa.crt" >> "$T/verify.txt" 2>&1
"$OSSL" ts -verify -data "$B/MANIFEST.sha256" -in "$T/digicert.tsr" -CAfile /etc/ssl/cert.pem >> "$T/verify.txt" 2>&1
cat "$T/verify.txt"
