# fiduflow

A strongly typed Rust DSL for business process applications. This workspace implements a UPI
PSP payment flow as a formally verified state machine: authored in domain-specific languages
(`.edsl` for entities, `.fdsl` for flows), generated to Rust, persisted at every wait point,
translated to Lean 4 with Aeneas, and proved against.

## Quick Start

```bash
# Build everything
cargo build --workspace

# Run tests (use single thread for SQLite)
cargo test --workspace -- --test-threads=1

# Run the demo
cargo run -p psp-app --bin demo

# Generate Rust code from DSL files
./scripts/generate-flow.sh

# Translate to Lean and verify proofs (requires Charon/Aeneas)
./scripts/translate-psp.sh
```

## Project Structure

| Crate | Description |
|-------|-------------|
| `psp-flow` | The payment flow: entity states, events, state machine. Generated from DSL. |
| `psp-flow/dsl/` | DSL source files (`entity.edsl`, `flow.fdsl`) |
| `driver-framework` | Domain-agnostic runtime: `Event`, `WaitPoint`, `Flow` traits, `Driver` |
| `psp-persistence` | Persistence layer: decompose/reconstruct for crash recovery |
| `psp-persistence-sea` | SeaORM-based persistence implementation |
| `psp-app` | Application: binds flow to persistence, demo, tests |
| `flow-macro-core` | DSL parsing and code generation library |
| `flow-gen` | Binary that generates Rust from `.edsl`/`.fdsl` files |
| `psp-lean` | Lean 4 translation and formal proofs |

## Building

### Prerequisites

- Rust (stable)
- For Lean proofs: Lean 4, Charon, Aeneas

### Build Commands

```bash
# Build all crates
cargo build --workspace

# Build with persistence features
cargo build --workspace --features persist

# Release build
cargo build --workspace --release
```

## Testing

```bash
# Run all tests (single-threaded for SQLite compatibility)
cargo test --workspace -- --test-threads=1

# Run specific crate tests
cargo test -p psp-app -- --test-threads=1
cargo test -p psp-persistence-sea -- --test-threads=1
```

## Code Generation from DSL

The flow is defined in two DSL files:

- `psp-flow/dsl/entity.edsl` - Entity states and transitions
- `psp-flow/dsl/flow.fdsl` - Wait points, messages, resume logic

To regenerate Rust code after modifying DSL files:

```bash
./scripts/generate-flow.sh
```

This generates:
- `psp-flow/src/generated/entity.rs` - Entity types and state transitions
- `psp-flow/src/generated/machine.rs` - State machine, events, persistence

## Lean Proofs

The state machine is translated to Lean 4 and formally verified.

### Prerequisites

Install Charon and Aeneas. By default, the scripts look for binaries in
`~/source/aeneas-namma-cloud/.tools`. Override with `AENEAS_TOOLS`:

```bash
export AENEAS_TOOLS=/path/to/tools
```

### Translate and Verify

```bash
./scripts/translate-psp.sh
```

This:
1. Translates `psp-flow` to LLBC via Charon
2. Generates Lean code via Aeneas to `psp-lean/PspFlow/`
3. Builds proofs with `lake build`

### Proof Structure

| File | Contents |
|------|----------|
| `psp-lean/PspFlow/` | Auto-generated Lean translation (do not edit) |
| `psp-lean/PspProofs/Pay.lean` | Hand-written proofs of P1-P6 |

### Verified Properties

All properties are proved universally for all `FlowConfig` values.

| Property | Statement |
|----------|-----------|
| P1 | User always notified: every run ends with a notification event |
| P2 | MPIN at most once: `CollectMpin` appears at most once per flow |
| P3 | All responses handled: type system ensures coverage |
| P4 | Terminates: bounded by config-aware measure function |
| P5 | NPCI needs auth: `ReqPay` only from authenticated state |
| P6a | ID preserved: terminal entity retains original ID |
| P6b | Amount validated: non-zero, within cap at terminal states |

## VS Code Extension

Syntax highlighting for `.edsl` and `.fdsl` files.

### Installation

```bash
cd vscode-fiduflow-dsl

# Install vsce if needed
npm install -g @vscode/vsce

# Package the extension
vsce package

# Install in VS Code
code --install-extension fiduflow-dsl-0.0.1.vsix
```

### Manual Installation

1. Copy `vscode-fiduflow-dsl/` to `~/.vscode/extensions/fiduflow-dsl`
2. Restart VS Code

## Architecture

### Persistence Layer

The system uses hybrid event-sourcing:

1. **EntitySnapshot** - Current entity state (typestate enum)
2. **FlowContext** - Auxiliary flow data (pending request IDs, etc.)
3. **MessageRecord** - Event log with classification (source/target/method)

On crash recovery, `reconstruct()` rebuilds wait point state from these three components.

### State Machine

Flows are defunctionalized state machines:
- Each `WaitPoint` holds captured state and emits an `Event`
- `resume(response)` returns `Next::Wait(new_state)` or `Next::Done(result)`
- The `Driver` orchestrates persistence and stepping

### Code Generation

```
entity.edsl  ─┐
              ├──> flow-gen ──> generated/entity.rs
flow.fdsl   ──┘               > generated/machine.rs
```

Generated code includes:
- Typestate entity with validated transitions
- Event types with response types
- Wait points with `event()` and `resume()` methods
- `decompose()` and `reconstruct()` for persistence

## Documentation

- [`PSP_FLOW.md`](PSP_FLOW.md) - Flow specification and requirements
- [`FILES.md`](FILES.md) - File-by-file documentation
