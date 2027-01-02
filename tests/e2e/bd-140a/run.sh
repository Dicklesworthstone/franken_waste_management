#!/usr/bin/env bash
# Run the synthetic holdout controls and compare the original worker replies.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../../.." || exit 5
if [[ $# == 1 && ( $1 == --registration || $1 == --registered ) ]]; then
  exec timeout -k 10 400 python3 -I -B tests/e2e/bd-140a/installed.py "$1"
fi
if [[ $# -ne 0 ]]; then
  echo 'usage: tests/e2e/bd-140a/run.sh [--registration | --registered]' >&2
  exit 2
fi
export FWASTE_E2E_RUN_ID="${FWASTE_E2E_RUN_ID:-bd-140a-$(date -u +%Y%m%dT%H%M%SZ)-$$}"
export RCH_ENV_ALLOWLIST=FWASTE_E2E_RUN_ID
TOOLCHAIN="${FWASTE_CARGO_TOOLCHAIN:-}"
tests=(
  bd_140a_mi_egle_dialect_capacity_table_nc_deq_and_boundary_ref_231
  inv_p13_mi_holdout_capacity_table_bitemporal_invariance
  capacity_is_for_one_visible_year_and_retains_fractional_units
  no_fresh_neighbor_hides_a_stale_permit_or_ambiguous_revision
  malformed_numbers_units_and_columns_do_not_change_capacity_silently
  a_later_survey_year_is_invisible_until_both_cuts_admit_it
  annual_capacity_keeps_both_years_and_independent_input_identity
  wrong_dimensions_or_unreconciled_controls_never_pass
  a_broken_quote_cannot_merge_digits_in_either_state
  recomputed_totals_do_not_hide_an_incorrect_egle_year
  cli_end_to_end_bd_140a_holdout_tables
)
if ! out="$(timeout -k 10 1800 cargo ${TOOLCHAIN:+"$TOOLCHAIN"} test --manifest-path ingest/Cargo.toml -j 1 --locked \
  --config 'profile.dev.debug=false' --config 'profile.test.debug=false' \
  -p fwaste-ingest -p fwaste-mirror --test bd_140a_holdout --test mi_capacity --test mirror_cli \
  -- --show-output --color never --test-threads 1 --exact "${tests[@]}" 2>&1)"; then
  printf '%s\n' "$out" | tail -40 >&2
  echo "bd-140a: rerun the failed capacity and dialect tests" >&2
  exit 8
fi
for name in "${tests[@]}"; do
  if [[ $(grep -Fxc "test $name ... ok" <<< "$out") != 1 ]]; then
    echo "bd-140a: expected exactly one passing $name" >&2
    exit 8
  fi
done
timeout -k 10 45 python3 -I -B tests/e2e/bd-140a/check.py "$FWASTE_E2E_RUN_ID" <<< "$out"
