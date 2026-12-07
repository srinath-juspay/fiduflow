//! Context types for the PSP flow persistence layer.
//!
//! - `FlowContext`: Wait-point-specific extras (re-exported from psp_flow)
//! - `ContextData`: Generic JSON storage (re-exported from driver_framework)
//! - `Segment`: Flow segment enum for querying by state
//!
//! # FlowContext Usage
//!
//! `FlowContext` stores wait-point-specific data that is NOT part of the main entity.
//! Each wait point that needs extras has its own variant:
//!
//! - `Empty`: Most wait points need no extra context
//! - `AtShowError { reason }`: Error reason for display (not absorbed into entity)
//! - `AtNotifyRejected { reason }`: Rejection reason (will become Failed.reason)
//! - `AtNotifyFailed { reason }`: Failure reason (will become Failed.reason)
//! - `AtNotifySuccess { debit_ref, credit_ref }`: Settlement refs (will become Success refs)
//! - `AtNotifyConfirmed { credit_ref }`: Deemed success ref (will become Success.credit_ref)
//! - `AtEscalateToOps { retries_remaining }`: Ops retry counter (operational state)

// Re-export typed FlowContext from psp_flow
pub use psp_flow::FlowContext;

// Re-export generic ContextData from driver_framework
pub use driver_framework::ContextData;

/// The segment of the flow, used for querying transactions by their current position.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Segment {
    Uninitialized,
    Initiated,
    Validated,
    Authenticated,
    Submitted,
    Deemed,
    ReversalPending,
}

impl Segment {
    /// Get the segment name as a string (for database storage).
    pub fn as_str(&self) -> &'static str {
        match self {
            Segment::Uninitialized => "Uninitialized",
            Segment::Initiated => "Initiated",
            Segment::Validated => "Validated",
            Segment::Authenticated => "Authenticated",
            Segment::Submitted => "Submitted",
            Segment::Deemed => "Deemed",
            Segment::ReversalPending => "ReversalPending",
        }
    }

    /// Parse a segment from a string.
    pub fn from_str(s: &str) -> Option<Segment> {
        match s {
            "Uninitialized" => Some(Segment::Uninitialized),
            "Initiated" => Some(Segment::Initiated),
            "Validated" => Some(Segment::Validated),
            "Authenticated" => Some(Segment::Authenticated),
            "Submitted" => Some(Segment::Submitted),
            "Deemed" => Some(Segment::Deemed),
            "ReversalPending" => Some(Segment::ReversalPending),
            _ => None,
        }
    }
}
