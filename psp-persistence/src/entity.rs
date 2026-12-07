//! Entity snapshots re-exported from generated code.
//!
//! This module re-exports the EntitySnapshot enum and related types from psp_flow.
//! These are now auto-generated from the DSL.

// Re-export EntitySnapshot and all snapshot structs from psp_flow
pub use psp_flow::{
    EntitySnapshot,
    UninitializedSnapshot,
    InitiatedSnapshot,
    ValidatedSnapshot,
    AuthenticatedSnapshot,
    SubmittedSnapshot,
    DeemedSnapshot,
    ReversalPendingSnapshot,
    SuccessSnapshot,
    FailedSnapshot,
    ReversedSnapshot,
    AbandonedSnapshot,
};

// Re-export entity state types for convenience
pub use psp_flow::{
    Uninitialized,
    Initiated,
    Validated,
    Authenticated,
    Submitted,
    Deemed,
    ReversalPending,
    Success,
    Failed,
    Reversed,
    Abandoned,
    Terminal,
    Txn,
};

// Backward-compatible type aliases (old naming convention)
pub type UninitializedEntity = UninitializedSnapshot;
pub type InitiatedEntity = InitiatedSnapshot;
pub type ValidatedEntity = ValidatedSnapshot;
pub type AuthenticatedEntity = AuthenticatedSnapshot;
pub type SubmittedEntity = SubmittedSnapshot;
pub type DeemedEntity = DeemedSnapshot;
pub type ReversalPendingEntity = ReversalPendingSnapshot;
pub type SuccessEntity = SuccessSnapshot;
pub type FailedEntity = FailedSnapshot;
pub type ReversedEntity = ReversedSnapshot;
pub type AbandonedEntity = AbandonedSnapshot;
