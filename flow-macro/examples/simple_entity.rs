//! Example of using the entity! macro.
//!
//! This demonstrates the entity DSL syntax.
//! Run with: ENTITY_MACRO_DUMP=/tmp/entity_expanded.rs cargo expand -p flow-macro --example simple_entity

// Note: This example won't compile standalone as it needs the driver-framework types.
// The purpose is to show the syntax and verify the macro expands correctly.

use flow_macro::entity;

// Value types that would normally be imported
#[derive(Clone, Copy)]
pub struct PayerId(pub u64);
#[derive(Clone, Copy)]
pub struct Mpin(pub u32);
#[derive(Clone, Copy)]
pub struct Vpa(pub u64);
#[derive(Clone, Copy)]
pub struct Amount(pub u64);
#[derive(Clone, Copy)]
pub struct Ref(pub u64);
#[derive(Clone, Copy)]
pub struct TxnId(pub u64);

#[derive(Clone, Copy)]
pub struct ValidIntent {
    pub payee: Vpa,
    pub amount: Amount,
}

#[derive(Clone, Copy)]
pub struct PayRequest {
    pub payer: PayerId,
    pub payee: Vpa,
    pub amount: Amount,
    pub mpin: Mpin,
}

#[derive(Clone, Copy)]
pub enum Reason {
    InvalidAmount,
    UnknownPayee,
    InsufficientFunds,
}

entity! {
    entity Txn {
        id: TxnId;

        states {
            Initiated { payer: PayerId }
            Validated { payer: PayerId, intent: ValidIntent }
            Authenticated { payer: PayerId, intent: ValidIntent, mpin: Mpin }
            Submitted { req: PayRequest }
            Deemed { req: PayRequest }
            ReversalPending { req: PayRequest }

            terminal {
                Success { req: PayRequest, debit_ref: Option<Ref>, credit_ref: Ref }
                Failed { req: PayRequest, reason: Reason }
                Reversed { req: PayRequest }
                Abandoned { payer: PayerId }
            }
        }

        transitions {
            new(id, payer) -> Initiated { payer }
            validate(intent) : Initiated -> Validated { payer, intent }
            authenticate(mpin) : Validated -> Authenticated { payer, intent, mpin }
            submit(req) : Authenticated -> Submitted { req }
            deem : Submitted -> Deemed { req }
            escalate_reversal : Deemed -> ReversalPending { req }
            succeed(debit_ref, credit_ref) : Submitted -> Success { req, debit_ref, credit_ref }
            fail(reason) : Submitted -> Failed { req, reason }
            confirm(credit_ref) : Deemed -> Success { req, debit_ref: None, credit_ref }
            reverse : Deemed -> Reversed { req }
            reversed : ReversalPending -> Reversed { req }
            reject(req, reason) : Authenticated -> Failed { req, reason }
            abandon : Initiated -> Abandoned { payer }
        }

        functions {
            build_req_pay() : Authenticated -> PayRequest {
                PayRequest {
                    payer: self.data.payer,
                    payee: self.data.intent.payee,
                    amount: self.data.intent.amount,
                    mpin: self.data.mpin,
                }
            }
        }
    }
}

fn main() {
    // Create a transaction
    let txn: Txn<Initiated> = Txn::new(TxnId(1), PayerId(100));
    println!("Created transaction with id {:?}", txn.id.0);

    // Transition through states
    let intent = ValidIntent { payee: Vpa(200), amount: Amount(5000) };
    let txn: Txn<Validated> = txn.validate(intent);

    let txn: Txn<Authenticated> = txn.authenticate(Mpin(1234));

    // Build payment request
    let req = txn.build_req_pay();
    println!("Built request for amount {:?}", req.amount.0);

    // Submit and transition to terminal
    let txn: Txn<Submitted> = txn.submit(req);
    let txn: Txn<Success> = txn.succeed(Some(Ref(1)), Ref(2));

    // Convert to Terminal enum
    let terminal: Txn<Terminal> = txn.terminal();
    println!("Transaction completed");
}
