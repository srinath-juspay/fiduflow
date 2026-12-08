# FiduFlow DSL Extension

Syntax highlighting for FiduFlow Domain-Specific Languages.

## Supported Languages

### Entity DSL (`.edsl`)
Defines typestate entities with states, transitions, and functions.

```edsl
entity Txn {
    id: TxnId;

    states {
        Initiated { payer: PayerId }
        Validated { payer: PayerId, intent: ValidIntent }
        terminal {
            Success { req: PayRequest, credit_ref: Ref }
        }
    }

    transitions {
        new(id, payer) -> Initiated { payer }
        validate(intent) : Initiated -> Validated { payer, intent }
    }
}
```

### Flow DSL (`.fdsl`)
Defines state machine flows with wait points, events, and message routing.

```fdsl
flow PayerPay for Txn -> Terminal {
    config: FlowConfig;

    events {
        GetPaymentIntent { payer: PayerId } -> RawIntent;
        CollectMpin { payer: PayerId, intent: ValidIntent } -> Mpin;
    }

    wait_points {
        AtGetPaymentIntent @ Initiated
            message: request_to_user GetPaymentIntent { payer: self.txn.data.payer }
            resume(raw) {
                match validate_pay_intent(self.txn.data.payer, raw) {
                    Ok(intent) => {
                        txn <- validate(intent);
                        -> AtCollectMpin
                    }
                    Err(reason) => -> AtShowError + { reason: reason }
                }
            };
    }
}
```

## Installation

### From VSIX (Local)

1. Package the extension:
   ```bash
   cd vscode-fiduflow-dsl
   npx vsce package
   ```

2. Install in VS Code:
   - Open VS Code
   - Press `Cmd+Shift+P` (or `Ctrl+Shift+P`)
   - Type "Install from VSIX"
   - Select the generated `.vsix` file

### Development Mode

1. Open the `vscode-fiduflow-dsl` folder in VS Code
2. Press `F5` to launch Extension Development Host
3. Open any `.edsl` or `.fdsl` file

## Syntax Highlighting Features

### Entity DSL
- **Keywords**: `entity`, `states`, `transitions`, `functions`, `terminal`
- **Types**: PascalCase identifiers (e.g., `PayerId`, `ValidIntent`)
- **Fields**: Field declarations with type annotations
- **Operators**: `->` (transition), `:` (type annotation)
- **Comments**: `//` line comments

### Flow DSL
- **Keywords**: `flow`, `for`, `config`, `events`, `wait_points`, `initial`, `resume`, `match`, `if`, `else`, `Done`, `let`
- **Message kinds**: `internal`, `request_to_user`, `request_to_user_ack`, `request_to_system`, `await_from_system`
- **Wait points**: `AtXxx @ State` syntax
- **Operators**: `->` (next state), `<-` (entity transition), `@` (state binding), `+` (extras), `=>` (match arm)
- **Constants**: `SCREAMING_CASE` constants, numbers
- **Comments**: `//` line comments
