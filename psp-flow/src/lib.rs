//! UPI PSP "Pay (push)" flow as a first-order interaction machine.
//!
//! This crate uses generated code from DSL files in `dsl/`.
//! Run `flow-gen` to regenerate from the DSL.
//!
//! Layers:
//! * `values`  — refined value types and the pure functions of the flow.
//! * `entity`  — the `UpiTxn` entity: one struct per state, `Txn<S>` typestate, transitions.
//! * `events`  — interactions, each co-defined with its response type.
//! * `machine` — the flow: one typed wait point per node with `event`/`resume`.
//! * `persist` — (feature: persist) typed event request/response for storage.

#![cfg_attr(not(feature = "persist"), no_std)]
#![forbid(unsafe_code)]

// Hand-written modules
pub mod values;

#[cfg(feature = "persist")]
pub mod persist;

// Generated modules
mod generated {
    // Entity needs access to values
    use super::values::*;

    pub mod entity {
        use super::*;
        include!("generated/entity.rs");
    }

    // Machine needs access to values, entity, and driver_framework
    pub mod machine_gen {
        use super::*;
        use super::entity::*;

        include!("generated/machine.rs");
    }
}

// Re-export values
pub use values::*;

// Re-export entity types
pub use generated::entity::*;

// Re-export event types
pub use generated::machine_gen::events::*;

// Re-export wait point structs
pub use generated::machine_gen::machine::{
    AtInit, AtGetPaymentIntent, AtShowError, AtCollectMpin, AtAwaitOtp, AtAwaitApproval,
    AtReqPay, AtNotifyRejected, AtAwaitCallback, AtNotifySuccess, AtNotifyFailed,
    AtNotifyProcessing, AtAwaitDeemed, AtEscalateToOps, AtNotifyConfirmed,
    AtNotifyDeemedReversed, AtNotifyReversalStart, AtAwaitForcedReversal, AtNotifyReversed,
    PayerPay, Next, Mismatch,
};

// Re-export flow functions
pub use generated::machine_gen::machine::{initial, event, deliver};

// Re-export FlowContext
pub use generated::machine_gen::FlowContext;

// Re-export generated persist module (decompose/reconstruct)
#[cfg(feature = "persist")]
pub use generated::machine_gen::persist as generated_persist;

// Note: persist types are NOT glob-exported to avoid name conflicts with events.
// Import explicitly from psp_flow::persist::* when needed for storage operations.
// The generated_persist module contains decompose/reconstruct functions.
