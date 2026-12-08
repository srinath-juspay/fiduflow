#!/usr/bin/env bash
# Regenerate the Lean model from psp-flow via Charon + Aeneas and build proofs.
#
# Uses pinned binaries from ~/source/aeneas-namma-cloud/.tools unless AENEAS_TOOLS is set.
#
#   psp-flow -> psp-lean/PspFlow -> checked by psp-lean/PspProofs
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TOOLS="${AENEAS_TOOLS:-$HOME/source/aeneas-namma-cloud/.tools}"
CHARON="${CHARON:-$TOOLS/charon/bin/charon}"
AENEAS="${AENEAS:-$TOOLS/aeneas/bin/aeneas}"

mkdir -p "$ROOT/build"

echo "=== Translating psp-flow to Lean via Charon + Aeneas ==="
( cd "$ROOT/psp-flow" && "$CHARON" cargo --preset=aeneas --dest-file "$ROOT/build/psp_flow.llbc" )
rm -rf "$ROOT/psp-lean/PspFlow"
"$AENEAS" -backend lean -filter-trait-methods -dest "$ROOT/psp-lean" -subdir PspFlow -split-files "$ROOT/build/psp_flow.llbc"

echo ""
echo "=== Building Lean proofs ==="
( cd "$ROOT/psp-lean" && lake build )

echo ""
echo "=== Done ==="
