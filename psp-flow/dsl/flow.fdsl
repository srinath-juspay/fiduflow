// Flow definition for the UPI PSP Pay flow.
// This file is processed by flow-gen to produce psp-flow/src/generated/machine.rs
//
// Message kinds:
//   - internal: ThisSystem -> ThisSystem
//   - request_to_user: ThisSystem -> User, expects async response
//   - request_to_user_ack: ThisSystem -> User, expects ack only
//   - request_to_system: ThisSystem -> ExternalSystem, expects async response
//   - await_from_system: ExternalSystem -> ThisSystem, async response

flow PayerPay for Txn -> Terminal {
    config: FlowConfig;

    initial AtInit {
        id: TxnId
    }
    message: internal Init { id: self.id } -> PayerId;
    resume(payer) {
        -> AtGetPaymentIntent { txn: Txn::new(self.id, payer) }
    }

    events {
        GetPaymentIntent { payer: PayerId } -> RawIntent;
        ShowError { reason: Reason } -> ();
        CollectMpin { payer: PayerId, intent: ValidIntent } -> Mpin;
        Notify { status: Status } -> ();
        AwaitOtp { payer: PayerId } -> OtpResult;
        AwaitApproval { req: PayRequest } -> ApprovalResult;
        ReqPay { req: PayRequest } -> ReqPayResponse;
        AwaitCallback { timeout_secs: u64 } -> Callback;
        AwaitDeemedResolution { deadline_days: u64 } -> Resolution;
        EscalateToOps { txn_id: TxnId } -> OpsDecision;
        AwaitForcedReversal { deadline_days: u64 } -> ();
    }

    wait_points {
        AtGetPaymentIntent @ Initiated
            message: request_to_user GetPaymentIntent { payer: self.txn.data.payer }
            resume(raw) {
                match validate_pay_intent(self.txn.data.payer, raw) {
                    Err(reason) => -> AtShowError + { reason: reason }
                    Ok(intent) => {
                        txn <- validate(intent);
                        -> AtCollectMpin
                    }
                }
            };

        AtShowError @ Initiated + { reason: Reason }
            message: request_to_user_ack ShowError { reason: self.reason }
            resume(_ack) {
                txn <- abandon;
                Done(txn.terminal())
            };

        AtCollectMpin @ Validated
            message: request_to_user CollectMpin { payer: self.txn.data.payer, intent: self.txn.data.intent }
            resume(mpin) {
                txn <- authenticate(mpin);
                let req = txn.build_req_pay();
                -> AtReqPay + { req: req }
            };

        AtAwaitOtp @ Authenticated + { req: PayRequest }
            message: request_to_user AwaitOtp { payer: self.req.payer }
            resume(result) {
                match result {
                    OtpResult::Valid => -> AtReqPay + { req: self.req }
                    OtpResult::Invalid => -> AtNotifyRejected + { req: self.req, reason: Reason::RiskRejected }
                    OtpResult::Timeout => -> AtNotifyRejected + { req: self.req, reason: Reason::RiskRejected }
                }
            };

        AtAwaitApproval @ Authenticated + { req: PayRequest }
            message: request_to_user AwaitApproval { req: self.req }
            resume(result) {
                match result {
                    ApprovalResult::Approved => -> AtReqPay + { req: self.req }
                    ApprovalResult::Rejected => -> AtNotifyRejected + { req: self.req, reason: Reason::RiskRejected }
                    ApprovalResult::Timeout => -> AtNotifyRejected + { req: self.req, reason: Reason::RiskRejected }
                }
            };

        AtReqPay @ Authenticated + { req: PayRequest }
            message: request_to_system ReqPay { req: self.req }
            resume(resp) {
                match resp {
                    ReqPayResponse::Rejected { reason } => -> AtNotifyRejected + { req: self.req, reason: reason }
                    ReqPayResponse::Ack => {
                        txn <- submit(self.req);
                        -> AtAwaitCallback
                    }
                }
            };

        AtNotifyRejected @ Authenticated + { req: PayRequest, reason: Reason }
            message: request_to_user_ack Notify { status: Status::Failed(self.reason) }
            resume(_ack) {
                txn <- reject(self.req, self.reason);
                Done(txn.terminal())
            };

        AtAwaitCallback @ Submitted
            message: await_from_system AwaitCallback { timeout_secs: CALLBACK_TIMEOUT_SECS }
            resume(cb) {
                match cb {
                    Callback::Success { debit_ref, credit_ref } => -> AtNotifySuccess + { debit_ref: debit_ref, credit_ref: credit_ref }
                    Callback::Failed { reason } => -> AtNotifyFailed + { reason: reason }
                    Callback::Deemed => -> AtNotifyProcessing
                    Callback::Timeout => -> AtNotifyProcessing
                }
            };

        AtNotifySuccess @ Submitted + { debit_ref: Ref, credit_ref: Ref }
            message: request_to_user_ack Notify { status: Status::Successful }
            resume(_ack) {
                txn <- succeed(Some(self.debit_ref), self.credit_ref);
                Done(txn.terminal())
            };

        AtNotifyFailed @ Submitted + { reason: Reason }
            message: request_to_user_ack Notify { status: Status::Failed(self.reason) }
            resume(_ack) {
                txn <- fail(self.reason);
                Done(txn.terminal())
            };

        AtNotifyProcessing @ Submitted
            message: request_to_user_ack Notify { status: Status::Processing }
            resume(_ack) {
                txn <- deem;
                -> AtAwaitDeemed
            };

        AtAwaitDeemed @ Deemed
            message: await_from_system AwaitDeemedResolution { deadline_days: DEEMED_DEADLINE_DAYS }
            resume(res) {
                match res {
                    Resolution::DeemedSuccess { credit_ref } => -> AtNotifyConfirmed + { credit_ref: credit_ref }
                    Resolution::DeemedFailed => -> AtNotifyDeemedReversed
                    Resolution::DeadlineExpired => {
                        txn <- escalate_reversal;
                        -> AtNotifyReversalStart
                    }
                }
            };

        AtEscalateToOps @ Deemed + { retries_remaining: u8 }
            message: internal EscalateToOps { txn_id: self.txn.id }
            resume(decision) {
                match decision {
                    OpsDecision::Reverse => {
                        txn <- escalate_reversal;
                        -> AtNotifyReversalStart
                    }
                    OpsDecision::Retry => if can_retry(self.retries_remaining) {
                        -> AtEscalateToOps + { retries_remaining: decr_retry(self.retries_remaining) }
                    } else {
                        txn <- escalate_reversal;
                        -> AtNotifyReversalStart
                    }
                    OpsDecision::Fail => -> AtNotifyDeemedReversed
                }
            };

        AtNotifyConfirmed @ Deemed + { credit_ref: Ref }
            message: request_to_user_ack Notify { status: Status::Confirmed }
            resume(_ack) {
                txn <- confirm(self.credit_ref);
                Done(txn.terminal())
            };

        AtNotifyDeemedReversed @ Deemed
            message: request_to_user_ack Notify { status: Status::Reversed }
            resume(_ack) {
                txn <- reverse;
                Done(txn.terminal())
            };

        AtNotifyReversalStart @ ReversalPending
            message: request_to_user_ack Notify { status: Status::ReversalInProgress }
            resume(_ack) {
                -> AtAwaitForcedReversal
            };

        AtAwaitForcedReversal @ ReversalPending
            message: await_from_system AwaitForcedReversal { deadline_days: FORCED_REVERSAL_DEADLINE_DAYS }
            resume(_ack) {
                -> AtNotifyReversed
            };

        AtNotifyReversed @ ReversalPending
            message: request_to_user_ack Notify { status: Status::Reversed }
            resume(_ack) {
                txn <- reversed;
                Done(txn.terminal())
            };
    }
}
