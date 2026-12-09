#!/bin/bash
# Generate psp-flow Rust code from DSL files.
#
# This script runs flow-gen to convert DSL files into generated Rust code.
# Run this whenever the DSL files change.

set -e

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"

# Find cargo
CARGO="${CARGO:-$HOME/.cargo/bin/cargo}"

cd "$PROJECT_ROOT"

echo "Building flow-gen..."
"$CARGO" build --release -p flow-gen

echo ""
echo "Generating code from DSL files..."
./target/release/flow-gen \
    --entity psp-flow/dsl/entity.edsl \
    --flow psp-flow/dsl/flow.fdsl \
    --out psp-flow/src/generated

echo ""
echo "Generation complete!"
echo "Generated files:"
ls -la psp-flow/src/generated/
