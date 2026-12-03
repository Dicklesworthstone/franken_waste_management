#!/usr/bin/env bash
# BD-043: TX (AS-187) and CA (SWIS UTF-16LE + RDRS) adapters, KA-WST-66/76 (rev 2 st/cy + stale rev 1 refusal),
# MVC-0 TwinCards, boundary REF-231, INV-P13, plus live fwaste-mirror WP-05 CLI subcommands with ADR-VER-04 logs.
set -uo pipefail
HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ROOT="$(cd "$HERE/../../.." && pwd)"
cd "$ROOT" || exit 5
RUN_ID="${FWASTE_E2E_RUN_ID:-bd-043-$(date -u +%Y%m%dT%H%M%SZ)}"
STEPS=8
TOOLCHAIN="${FWASTE_CARGO_TOOLCHAIN:-}"

OUT1="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo ${TOOLCHAIN:+$TOOLCHAIN} test --manifest-path ingest/Cargo.toml -j 1 --locked \
    --config 'profile.dev.debug=false' --config 'profile.test.debug=false' \
    -p fwaste-ingest --test bd_043_tx_ca_cards -- --nocapture --test-threads 1 2>&1)"
rc1=$?
OUT2="$(FWASTE_E2E_RUN_ID="$RUN_ID" RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID \
  timeout -k 10 1800 cargo ${TOOLCHAIN:+$TOOLCHAIN} test --manifest-path ingest/Cargo.toml -j 1 --locked \
    --config 'profile.dev.debug=false' --config 'profile.test.debug=false' \
    -p fwaste-mirror --test mirror_cli cli_end_to_end_wp05_twin_subcommands -- --nocapture --test-threads 1 2>&1)"
rc2=$?
OUT="${OUT1}"$'\n'"${OUT2}"
LINES="$(printf '%s\n' "$OUT" | grep '"log":"ADR-VER-04"' | grep '"bead":"BD-043"' || true)"
printf '%s\n' "$LINES"
n="$(printf '%s\n' "$LINES" | grep -c "\"run_id\":\"$RUN_ID\"" || true)"
if [ "$rc1" -ne 0 ] || [ "$rc2" -ne 0 ] || [ "$n" -lt "$STEPS" ]; then
  printf '%s\n' "$OUT" | tail -40 >&2
  echo "bd-043: cargo exits ($rc1, $rc2), $n of $STEPS steps logged under $RUN_ID" >&2
  exit 8
fi
echo "bd-043: TX/CA adapters + KA-WST-76 + MVC-0 TwinCards + fwaste-mirror CLI verified; $n steps logged under $RUN_ID"
