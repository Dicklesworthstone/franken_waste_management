#!/usr/bin/env bash
# Select the binding, composition and paper-removal records from the shared W0 target.
set -euo pipefail
exec bash "$(dirname "${BASH_SOURCE[0]}")/../bd-050/run.sh" --closure
