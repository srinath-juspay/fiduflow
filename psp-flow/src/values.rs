//! Values and the two pure functions. No strings anywhere: reasons and statuses are enums.

#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub struct PayerId(pub u64);

#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub struct Vpa(pub u64);

/// Paise.
#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub struct Amount(pub u64);

#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub struct Mpin(pub u32);

#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub struct Ref(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "runtime", derive(Debug))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub struct TxnId(pub u64);

#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub enum Reason {
    InvalidAmount,
    UnknownPayee,
    PayeeIsPayer,
    InsufficientFunds,
    BankDeclined,
    RiskRejected,
}

#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub enum Status {
    Successful,
    Failed(Reason),
    Processing,
    Confirmed,
    Reversed,
    ReversalInProgress,
}

/// What the user typed. Unvalidated.
#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub struct RawIntent {
    pub payee: Vpa,
    pub amount: Amount,
}

/// A validated intent. Only `validate_pay_intent` constructs one.
#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub struct ValidIntent {
    pub payee: Vpa,
    pub amount: Amount,
}

#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub struct PayRequest {
    pub payer: PayerId,
    pub payee: Vpa,
    pub amount: Amount,
    pub mpin: Mpin,
}

/// Rs 1,00,000 per-transaction cap, in paise (= 100000 * 100).
pub const MAX_AMOUNT_PAISE: u64 = 10_000_000;

/// High-value transaction threshold, in paise (Rs 10,000 = 10000 * 100).
pub const HIGH_VALUE_THRESHOLD: u64 = 1_000_000;

/// Callback timeout in seconds.
pub const CALLBACK_TIMEOUT_SECS: u64 = 30;

/// Deemed transaction deadline in days.
pub const DEEMED_DEADLINE_DAYS: u64 = 3;

/// Forced reversal deadline in days.
pub const FORCED_REVERSAL_DEADLINE_DAYS: u64 = 5;

/// Maximum ops retries.
pub const MAX_OPS_RETRIES: u8 = 3;

// ============================================================================
// Pure helper functions for DSL
// ============================================================================

/// Check if we can still retry (retries_remaining > 0).
#[inline]
pub const fn can_retry(retries: u8) -> bool {
    retries > 0
}

/// Decrement retries counter (saturating to avoid underflow).
#[inline]
pub const fn decr_retry(retries: u8) -> u8 {
    retries.saturating_sub(1)
}

// ============================================================================
// Flow Configuration
// ============================================================================

/// Policy for handling deemed (uncertain) transaction status.
#[derive(Clone, Copy, Default)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub enum DeemedPolicy {
    /// Wait for NPCI resolution, then escalate to forced reversal on deadline.
    /// This is the current/default behavior.
    #[default]
    WaitForResolution,
    /// Immediately trigger reversal when deadline expires.
    AutoReverse,
    /// Escalate to ops team for manual decision.
    Escalate,
}

/// Mode for handling high-value transactions.
#[derive(Clone, Copy, Default)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub enum HighValueMode {
    /// Normal flow, no additional verification.
    #[default]
    Standard,
    /// Require OTP verification after MPIN for high-value transactions.
    RequireOtp,
    /// Require manual approval before NPCI submission for high-value transactions.
    RequireApproval,
}

/// Configuration for flow behavior.
///
/// Passed to `deliver()` on each step. Can change mid-flow.
#[derive(Clone, Copy, Default)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub struct FlowConfig {
    /// How to handle deemed transaction status.
    pub deemed_policy: DeemedPolicy,
    /// How to handle high-value transactions.
    pub high_value_mode: HighValueMode,
}

// ============================================================================
// Event Response Types
// ============================================================================

/// OTP verification result for high-value transactions.
#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub enum OtpResult {
    Valid,
    Invalid,
    Timeout,
}

/// Manual approval result for high-value transactions.
#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub enum ApprovalResult {
    Approved,
    Rejected,
    Timeout,
}

/// Response from NPCI ReqPay submission.
#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub enum ReqPayResponse {
    Ack,
    Rejected { reason: Reason },
}

/// NPCI callback result.
#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub enum Callback {
    Success { debit_ref: Ref, credit_ref: Ref },
    Failed { reason: Reason },
    Deemed,
    Timeout,
}

/// Resolution of a deemed transaction.
#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub enum Resolution {
    DeemedSuccess { credit_ref: Ref },
    DeemedFailed,
    DeadlineExpired,
}

/// Ops team decision for escalated transactions.
#[derive(Clone, Copy)]
#[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
#[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
pub enum OpsDecision {
    /// Ops decided to reverse the transaction.
    Reverse,
    /// Ops decided to retry/wait for resolution.
    Retry,
    /// Ops decided to mark as failed.
    Fail,
}

// ============================================================================
// Pure Functions
// ============================================================================

/// Pure decision. `Tau(validate_pay_intent(intent))` in the document.
pub fn validate_pay_intent(payer: PayerId, raw: RawIntent) -> Result<ValidIntent, Reason> {
    if raw.amount.0 == 0 || raw.amount.0 > MAX_AMOUNT_PAISE {
        return Err(Reason::InvalidAmount);
    }
    if raw.payee.0 == 0 {
        return Err(Reason::UnknownPayee);
    }
    if raw.payee.0 == payer.0 {
        return Err(Reason::PayeeIsPayer);
    }
    Ok(ValidIntent { payee: raw.payee, amount: raw.amount })
}

// Note: FlowContext is now generated from the DSL in generated/machine.rs
