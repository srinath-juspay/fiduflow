//! Flow macros for the fiduflow DSL.
//!
//! # Macros
//!
//! ## `flow! { ... }` (Original)
//!
//! One invocation holding a flow's entity (states), its interactions
//! (each co-defined with its response type), its pure decisions, and its body written in
//! an async style. The macro lowers the body to a first-order machine: one struct per
//! `ask(..).await` carrying the locals live at that point, each with `event()` and a typed
//! `resume(r)`, plus the bookmark enum, `start`, and the boundary `event`/`deliver`.
//!
//! ## `entity! { ... }` (New)
//!
//! Defines entity states and transitions separately from the flow. Can be used standalone
//! or combined with `wait_points!`. Generates:
//! - State structs (one per state)
//! - Terminal enum
//! - Entity<S> wrapper struct
//! - Transition methods
//! - Pure functions
//!
//! ## `wait_points! { ... }` (New)
//!
//! Defines flow wait points and their resume logic. Can work with either macro-generated
//! entities or plain Rust entities. Generates:
//! - Event structs with Event impl
//! - Wait point structs
//! - Flow enum (bookmark)
//! - WaitPoint implementations
//! - FlowContext enum
//! - Runtime boundary: event() and deliver()
//!
//! The generated code is plain Rust: no closures, no `dyn`, no `async`, so Charon and
//! Aeneas can translate it and proofs are about what runs. It targets the vocabulary in
//! `driver_framework::machine` (`Event`, `WaitPoint`, `Next`), which the invoking crate
//! must depend on.
//!
//! Set `FLOW_MACRO_DUMP=<path>` to write the expansion to a file for inspection.

mod ast;
mod gen_types;
mod lower;
mod rewrite;

// New composable macros use flow-macro-core
use flow_macro_core::{entity_ast, entity_gen, waitpoints_ast, waitpoints_gen};

use proc_macro::TokenStream;

/// Original flow macro - all-in-one definition.
#[proc_macro]
pub fn flow(input: TokenStream) -> TokenStream {
    let def = syn::parse_macro_input!(input as ast::FlowDef);
    match expand(&def) {
        Ok(ts) => {
            if let Ok(path) = std::env::var("FLOW_MACRO_DUMP") {
                let _ = std::fs::write(path, ts.to_string());
            }
            ts.into()
        }
        Err(e) => e.to_compile_error().into(),
    }
}

fn expand(def: &ast::FlowDef) -> syn::Result<proc_macro2::TokenStream> {
    let entity = gen_types::entity_module(def);
    let events = gen_types::events_module(def);
    let machine = lower::machine_module(def)?;
    Ok(quote::quote! {
        #entity
        #events
        #machine
        pub use entity::*;
        pub use events::*;
        pub use machine::*;
    })
}

/// Entity macro - defines entity states and transitions.
///
/// # Syntax
///
/// ```text
/// entity! {
///     entity Txn {
///         id: TxnId;
///
///         states {
///             Initiated { payer: PayerId }
///             Validated { payer: PayerId, intent: ValidIntent }
///             ...
///             terminal {
///                 Success { req: PayRequest, debit_ref: Option<Ref>, credit_ref: Ref }
///                 Failed { req: PayRequest, reason: Reason }
///             }
///         }
///
///         transitions {
///             new(id, payer) -> Initiated { payer }
///             validate(intent) : Initiated -> Validated { payer, intent }
///             authenticate(mpin) : Validated -> Authenticated { payer, intent, mpin }
///             ...
///         }
///
///         functions {
///             build_req_pay() : Authenticated -> PayRequest { ... }
///         }
///     }
/// }
/// ```
#[proc_macro]
pub fn entity(input: TokenStream) -> TokenStream {
    let def = syn::parse_macro_input!(input as entity_ast::EntityDef);
    let ts = entity_gen::generate(&def);
    if let Ok(path) = std::env::var("ENTITY_MACRO_DUMP") {
        let _ = std::fs::write(path, ts.to_string());
    }
    ts.into()
}

/// Wait points macro - defines flow wait points with resume logic.
///
/// # Syntax
///
/// ```text
/// wait_points! {
///     flow PayerPay for Txn -> Terminal {
///         config: FlowConfig;
///
///         events {
///             CollectMpin { payer: PayerId, intent: ValidIntent } -> Mpin;
///             ReqPay { req: PayRequest } -> ReqPayResponse;
///             ...
///         }
///
///         wait_points {
///             AtCollectMpin @ Validated
///                 event: CollectMpin { payer: txn.data.payer, intent: txn.data.intent }
///                 resume(mpin) {
///                     txn <- authenticate(mpin);
///                     let req = txn.build_req_pay();
///                     -> AtReqPay + { req }
///                 };
///
///             AtReqPay @ Authenticated + { req: PayRequest }
///                 event: ReqPay { req: self.req }
///                 resume(resp) {
///                     match resp {
///                         ReqPayResponse::Ack => {
///                             txn <- submit(req);
///                             -> AtAwaitCallback
///                         }
///                         ReqPayResponse::Rejected { reason } => {
///                             -> AtNotifyRejected + { reason }
///                         }
///                     }
///                 };
///             ...
///         }
///     }
/// }
/// ```
///
/// # Key Syntax Elements
///
/// - `@ State` - specifies the entity state at this wait point
/// - `+ { field: Type }` - extras stored in FlowContext, not entity
/// - `txn <- transition(args)` - entity state transition
/// - `-> WaitPoint` or `-> WaitPoint + { extras }` - goto another wait point
/// - `Done(expr)` - terminal, flow completes
#[proc_macro]
pub fn wait_points(input: TokenStream) -> TokenStream {
    let def = syn::parse_macro_input!(input as waitpoints_ast::FlowDef);
    let ts = waitpoints_gen::generate(&def);
    if let Ok(path) = std::env::var("WAITPOINTS_MACRO_DUMP") {
        let _ = std::fs::write(path, ts.to_string());
    }
    ts.into()
}
