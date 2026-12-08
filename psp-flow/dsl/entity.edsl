// Entity definition for the UPI PSP Pay flow.
// This file is processed by flow-gen to produce psp-flow/src/generated/entity.rs

entity Txn {
    id: TxnId;

    states {
        // Pre-entity state (before payer is identified)
        Uninitialized { }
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
        // Constructor
        new(id, payer) -> Initiated { payer }

        // State transitions
        validate(intent) : Initiated -> Validated { payer, intent }
        authenticate(mpin) : Validated -> Authenticated { payer, intent, mpin }
        submit(req) : Authenticated -> Submitted { req }
        deem : Submitted -> Deemed { req }
        escalate_reversal : Deemed -> ReversalPending { req }

        // Terminal transitions from Submitted
        succeed(debit_ref, credit_ref) : Submitted -> Success { req, debit_ref, credit_ref }
        fail(reason) : Submitted -> Failed { req, reason }

        // Terminal transitions from Deemed
        confirm(credit_ref) : Deemed -> Success { req, debit_ref: None, credit_ref }
        reverse : Deemed -> Reversed { req }

        // Terminal transitions from ReversalPending
        reversed : ReversalPending -> Reversed { req }

        // Terminal transitions from Authenticated (rejection)
        reject(req, reason) : Authenticated -> Failed { req, reason }

        // Terminal transition from Initiated (abandonment)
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
