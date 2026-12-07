//! Code generation for the wait_points/flow DSL.
//!
//! Generates:
//! - Event structs with Event impl
//! - Wait point structs
//! - Flow enum (bookmark)
//! - WaitPoint implementations with resume methods
//! - FlowContext enum based on extras
//! - AnyEvent and AnyResponse enums
//! - Runtime boundary: event() and deliver() functions

use crate::waitpoints_ast::*;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};

/// Main entry point for code generation.
pub fn generate(def: &FlowDef) -> TokenStream {
    let events_module = generate_events(def);
    let machine_module = generate_machine(def);
    let context_enum = generate_flow_context(def);
    let persist_module = generate_persist(def);

    quote! {
        #events_module
        #machine_module
        #context_enum
        #persist_module
    }
}

// ============================================================================
// Events Module
// ============================================================================

fn generate_events(def: &FlowDef) -> TokenStream {
    let event_structs = generate_event_structs(def);
    let initial_event = generate_initial_event(def);
    let any_event = generate_any_event(def);
    let any_response = generate_any_response(def);

    quote! {
        pub mod events {
            use super::*;
            pub use driver_framework::Event;

            #event_structs
            #initial_event
            #any_event
            #any_response
        }
    }
}

fn generate_initial_event(def: &FlowDef) -> TokenStream {
    if let Some(initial) = &def.initial {
        let name = &initial.event.name;
        let response = &initial.event.response;

        // Get field definitions from the initial struct fields
        let fields: Vec<_> = initial
            .fields
            .iter()
            .map(|f| {
                let fname = &f.name;
                let fty = &f.ty;
                quote! { pub #fname: #fty }
            })
            .collect();

        quote! {
            #[derive(Clone, Copy)]
            #[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
            #[cfg_attr(feature = "persist", derive(serde::Serialize))]
            pub struct #name {
                #(#fields),*
            }
            impl Event for #name {
                type Response = #response;
            }
        }
    } else {
        quote! {}
    }
}

fn generate_event_structs(def: &FlowDef) -> TokenStream {
    let structs: Vec<_> = def
        .events
        .iter()
        .map(|ev| {
            let name = &ev.name;
            let response = &ev.response;

            let fields: Vec<_> = ev
                .fields
                .iter()
                .map(|f| {
                    let fname = &f.name;
                    let fty = &f.ty;
                    quote! { pub #fname: #fty }
                })
                .collect();

            quote! {
                #[derive(Clone, Copy)]
                #[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
                #[cfg_attr(feature = "persist", derive(serde::Serialize))]
                pub struct #name {
                    #(#fields),*
                }
                impl Event for #name {
                    type Response = #response;
                }
            }
        })
        .collect();

    quote! { #(#structs)* }
}

fn generate_any_event(def: &FlowDef) -> TokenStream {
    let mut variants: Vec<_> = Vec::new();
    let mut notification_patterns: Vec<TokenStream> = Vec::new();

    // Add initial event if present
    if let Some(initial) = &def.initial {
        let name = &initial.event.name;
        variants.push(quote! { #name(#name) });
        // Initial events are not user notifications
    }

    // Add regular events
    for ev in &def.events {
        let name = &ev.name;
        let name_str = name.to_string();
        variants.push(quote! { #name(#name) });

        // ShowError and Notify are user notifications
        if name_str == "ShowError" || name_str == "Notify" {
            notification_patterns.push(quote! { AnyEvent::#name(_) });
        }
    }

    // Build is_user_notification match arms
    let notification_impl = if notification_patterns.is_empty() {
        quote! { false }
    } else {
        quote! {
            match self {
                #(#notification_patterns)|* => true,
                _ => false,
            }
        }
    };

    // Combine enum definition and impl block
    let enum_def = quote! {
        /// Any event, as data: what a stored instance says it is waiting on.
        #[derive(Clone, Copy)]
        #[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
        pub enum AnyEvent {
            #(#variants),*
        }
    };

    let impl_def = quote! {
        impl AnyEvent {
            /// P1 talks about these: the user is told something.
            pub fn is_user_notification(&self) -> bool {
                #notification_impl
            }
        }
    };

    quote! {
        #enum_def
        #impl_def
    }
}

fn generate_any_response(def: &FlowDef) -> TokenStream {
    // Build unique response types for AnyResponse
    // Some events share response types, so we need to deduplicate
    let mut response_variants: Vec<TokenStream> = Vec::new();
    let mut seen_responses: std::collections::HashSet<String> = std::collections::HashSet::new();

    // Add initial response type if present
    if let Some(initial) = &def.initial {
        let response = &initial.event.response;
        let response_str = quote!(#response).to_string();

        if response_str == "()" {
            if !seen_responses.contains("Unit") {
                seen_responses.insert("Unit".to_string());
                response_variants.push(quote! { Unit });
            }
        } else {
            let variant_name = extract_type_name(response);
            let variant_str = variant_name.to_string();
            if !seen_responses.contains(&variant_str) {
                seen_responses.insert(variant_str);
                response_variants.push(quote! { #variant_name(#response) });
            }
        }
    }

    for ev in &def.events {
        let response = &ev.response;
        let response_str = quote!(#response).to_string();

        // Handle () specially as Unit
        if response_str == "()" {
            if !seen_responses.contains("Unit") {
                seen_responses.insert("Unit".to_string());
                response_variants.push(quote! { Unit });
            }
        } else {
            // Use the type name as the variant name
            let variant_name = extract_type_name(response);
            let variant_str = variant_name.to_string();
            if !seen_responses.contains(&variant_str) {
                seen_responses.insert(variant_str);
                response_variants.push(quote! { #variant_name(#response) });
            }
        }
    }

    quote! {
        /// Any response, as data: what arrives from the outside world.
        #[derive(Clone, Copy)]
        #[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
        pub enum AnyResponse {
            #(#response_variants),*
        }
    }
}

/// Extract the base type name from a Type for use as an enum variant.
fn extract_type_name(ty: &syn::Type) -> syn::Ident {
    match ty {
        syn::Type::Path(type_path) => {
            if let Some(segment) = type_path.path.segments.last() {
                segment.ident.clone()
            } else {
                format_ident!("Unknown")
            }
        }
        _ => format_ident!("Unknown"),
    }
}

// ============================================================================
// Machine Module
// ============================================================================

fn generate_machine(def: &FlowDef) -> TokenStream {
    let wait_point_structs = generate_wait_point_structs(def);
    let flow_enum = generate_flow_enum(def);
    let wait_point_impls = generate_wait_point_impls(def);
    let initial_fn = generate_initial_fn(def);
    let event_fn = generate_event_fn(def);
    let deliver_fn = generate_deliver_fn(def);

    let flow_name = &def.name;
    let entity = &def.entity;
    let done = &def.done;

    quote! {
        pub mod machine {
            use super::*;
            use super::events::*;
            pub use driver_framework::WaitPoint;

            #wait_point_structs
            #flow_enum

            /// The framework's `Next`, instantiated for this flow.
            pub type Next = driver_framework::Next<#flow_name, #entity<#done>>;

            #initial_fn
            #wait_point_impls
            #event_fn
            #deliver_fn

            /// The response did not decode as the bookmark's event expects.
            #[derive(Clone, Copy)]
            #[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
            pub enum Mismatch {
                ResponseMismatch,
            }
        }
    }
}

fn generate_wait_point_structs(def: &FlowDef) -> TokenStream {
    let mut structs: Vec<TokenStream> = Vec::new();

    // Generate initial wait point struct if present
    if let Some(initial) = &def.initial {
        let name = &initial.name;
        let fields: Vec<_> = initial
            .fields
            .iter()
            .map(|f| {
                let fname = &f.name;
                let fty = &f.ty;
                quote! { pub #fname: #fty }
            })
            .collect();

        structs.push(quote! {
            #[derive(Clone, Copy)]
            #[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
            pub struct #name {
                #(#fields),*
            }
        });
    }

    // Generate regular wait point structs
    for wp in &def.wait_points {
        let name = &wp.name;
        let entity_name = &def.entity;
        let entity_state = &wp.entity_state;

        // Start with the txn field
        let mut fields = vec![quote! { pub txn: #entity_name<#entity_state> }];

        // Add extras
        for extra in &wp.extras {
            let fname = &extra.name;
            let fty = &extra.ty;
            fields.push(quote! { pub #fname: #fty });
        }

        structs.push(quote! {
            #[derive(Clone, Copy)]
            #[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
            pub struct #name {
                #(#fields),*
            }
        });
    }

    quote! { #(#structs)* }
}

fn generate_flow_enum(def: &FlowDef) -> TokenStream {
    let flow_name = &def.name;
    let mut variants: Vec<TokenStream> = Vec::new();

    // Add initial variant if present
    if let Some(initial) = &def.initial {
        let name = &initial.name;
        variants.push(quote! { #name(#name) });
    }

    // Add regular wait point variants
    for wp in &def.wait_points {
        let name = &wp.name;
        variants.push(quote! { #name(#name) });
    }

    quote! {
        /// The bookmark: one variant per wait point.
        #[derive(Clone, Copy)]
        #[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
        pub enum #flow_name {
            #(#variants),*
        }
    }
}

fn generate_wait_point_impls(def: &FlowDef) -> TokenStream {
    let flow_name = &def.name;
    let entity = &def.entity;
    let done = &def.done;

    // Determine config type
    let config_type = if let Some(cfg) = &def.config {
        quote! { #cfg }
    } else {
        quote! { () }
    };

    let mut impls: Vec<TokenStream> = Vec::new();

    // Generate initial WaitPoint impl if present
    if let Some(initial) = &def.initial {
        let name = &initial.name;
        let event_name = &initial.event.name;
        let resume_param = &initial.resume_param;

        // Generate event() method
        let event_fields: Vec<_> = initial
            .event
            .fields
            .iter()
            .map(|fe| {
                let field = &fe.field;
                let expr = &fe.expr;
                quote! { #field: #expr }
            })
            .collect();

        let event_body = if event_fields.is_empty() {
            quote! { #event_name {} }
        } else {
            quote! { #event_name { #(#event_fields),* } }
        };

        // Generate resume() body for initial
        let resume_body = generate_initial_resume_body(def, initial);

        impls.push(quote! {
            impl WaitPoint<#flow_name, #entity<#done>, #config_type> for #name {
                type Event = #event_name;

                fn event(&self) -> #event_name {
                    #event_body
                }

                fn resume(self, #resume_param: <#event_name as Event>::Response, _cfg: &#config_type) -> Next {
                    #resume_body
                }
            }
        });
    }

    // Generate regular WaitPoint impls
    for wp in &def.wait_points {
        let name = &wp.name;
        let event_name = &wp.event.event_name;
        let resume_param = &wp.resume_param;

        // Generate event() method
        let event_fields: Vec<_> = wp
            .event
            .field_exprs
            .iter()
            .map(|fe| {
                let field = &fe.field;
                let expr = &fe.expr;
                quote! { #field: #expr }
            })
            .collect();

        let event_body = if event_fields.is_empty() {
            quote! { #event_name {} }
        } else {
            quote! { #event_name { #(#event_fields),* } }
        };

        // Generate resume() body
        let resume_body = generate_resume_body(def, &wp.resume_body);

        impls.push(quote! {
            impl WaitPoint<#flow_name, #entity<#done>, #config_type> for #name {
                type Event = #event_name;

                fn event(&self) -> #event_name {
                    #event_body
                }

                fn resume(self, #resume_param: <#event_name as Event>::Response, _cfg: &#config_type) -> Next {
                    #resume_body
                }
            }
        });
    }

    quote! { #(#impls)* }
}

fn generate_initial_resume_body(def: &FlowDef, initial: &InitialDef) -> TokenStream {
    let flow_name = &def.name;

    // Generate let statements
    let statements: Vec<_> = initial
        .resume_body
        .statements
        .iter()
        .map(|stmt| match stmt {
            InitialStmt::Let { name, expr } => {
                quote! { let #name = #expr; }
            }
        })
        .collect();

    // Generate goto
    let target = &initial.resume_body.target;
    let target_fields: Vec<_> = initial
        .resume_body
        .target_fields
        .iter()
        .map(|fe| {
            let field = &fe.field;
            let expr = &fe.expr;
            quote! { #field: #expr }
        })
        .collect();

    if target_fields.is_empty() {
        quote! {
            #(#statements)*
            Next::Wait(#flow_name::#target(#target {}))
        }
    } else {
        quote! {
            #(#statements)*
            Next::Wait(#flow_name::#target(#target { #(#target_fields),* }))
        }
    }
}

fn generate_resume_body(def: &FlowDef, body: &ResumeBody) -> TokenStream {
    let statements = generate_statements(def, &body.statements);
    let terminal = generate_terminal(def, &body.terminal);

    // Introduce `txn` variable from `self.txn` at the start
    quote! {
        let txn = self.txn;
        #statements
        #terminal
    }
}

fn generate_statements(def: &FlowDef, stmts: &[ResumeStmt]) -> TokenStream {
    let generated: Vec<_> = stmts
        .iter()
        .map(|stmt| match stmt {
            ResumeStmt::Let { name, expr } => {
                quote! { let #name = #expr; }
            }
            ResumeStmt::Transition { transition, args } => {
                // txn <- transition(args) becomes let txn = txn.transition(args)
                if args.is_empty() {
                    quote! { let txn = txn.#transition(); }
                } else {
                    quote! { let txn = txn.#transition(#(#args),*); }
                }
            }
            ResumeStmt::Match { expr, arms } => {
                let match_arms = generate_match_arms(def, arms);
                quote! {
                    match #expr {
                        #(#match_arms),*
                    }
                }
            }
        })
        .collect();

    quote! { #(#generated)* }
}

fn generate_terminal(def: &FlowDef, terminal: &TerminalExpr) -> TokenStream {
    let flow_name = &def.name;

    match terminal {
        TerminalExpr::Goto { target, extras } => {
            let extra_fields: Vec<_> = extras
                .iter()
                .map(|fe| {
                    let field = &fe.field;
                    let expr = &fe.expr;
                    quote! { #field: #expr }
                })
                .collect();

            if extra_fields.is_empty() {
                quote! {
                    Next::Wait(#flow_name::#target(#target { txn }))
                }
            } else {
                quote! {
                    Next::Wait(#flow_name::#target(#target { txn, #(#extra_fields),* }))
                }
            }
        }
        TerminalExpr::Done { expr } => {
            quote! { Next::Done(#expr) }
        }
        TerminalExpr::Match { expr, arms } => {
            let match_arms = generate_match_arms(def, arms);
            quote! {
                match #expr {
                    #(#match_arms),*
                }
            }
        }
        TerminalExpr::If { cond, then_body, else_body } => {
            let then_stmts = generate_statements(def, &then_body.statements);
            let then_terminal = generate_terminal(def, &then_body.terminal);
            let else_stmts = generate_statements(def, &else_body.statements);
            let else_terminal = generate_terminal(def, &else_body.terminal);
            quote! {
                if #cond {
                    #then_stmts
                    #then_terminal
                } else {
                    #else_stmts
                    #else_terminal
                }
            }
        }
    }
}

fn generate_match_arms(def: &FlowDef, arms: &[MatchArm]) -> Vec<TokenStream> {
    arms.iter()
        .map(|arm| {
            let pattern = &arm.pattern;
            let guard = arm.guard.as_ref().map(|g| quote! { if #g });
            let body_stmts = generate_statements(def, &arm.body.statements);
            let body_terminal = generate_terminal(def, &arm.body.terminal);

            quote! {
                #pattern #guard => {
                    #body_stmts
                    #body_terminal
                }
            }
        })
        .collect()
}

fn generate_initial_fn(def: &FlowDef) -> TokenStream {
    let flow_name = &def.name;

    // If there's an initial block, use it
    if let Some(initial) = &def.initial {
        let wp_name = &initial.name;

        // Build parameters from initial fields
        let params: Vec<_> = initial
            .fields
            .iter()
            .map(|f| {
                let name = &f.name;
                let ty = &f.ty;
                quote! { #name: #ty }
            })
            .collect();

        let args: Vec<_> = initial.fields.iter().map(|f| &f.name).collect();

        quote! {
            /// Entry: Creates initial state.
            pub fn initial(#(#params),*) -> #flow_name {
                #flow_name::#wp_name(#wp_name { #(#args),* })
            }
        }
    } else if let Some(first_wp) = def.wait_points.first() {
        // Fallback to first wait point
        let wp_name = &first_wp.name;
        let entity = &def.entity;
        let entity_state = &first_wp.entity_state;

        let extra_params: Vec<_> = first_wp
            .extras
            .iter()
            .map(|e| {
                let name = &e.name;
                let ty = &e.ty;
                quote! { #name: #ty }
            })
            .collect();

        let extra_args: Vec<_> = first_wp.extras.iter().map(|e| &e.name).collect();

        quote! {
            /// Entry: Creates initial state.
            pub fn initial(txn: #entity<#entity_state> #(, #extra_params)*) -> #flow_name {
                #flow_name::#wp_name(#wp_name { txn #(, #extra_args)* })
            }
        }
    } else {
        quote! {}
    }
}

fn generate_event_fn(def: &FlowDef) -> TokenStream {
    let flow_name = &def.name;
    let mut arms: Vec<TokenStream> = Vec::new();

    // Add initial arm if present
    if let Some(initial) = &def.initial {
        let name = &initial.name;
        let event_name = &initial.event.name;
        arms.push(quote! {
            #flow_name::#name(w) => AnyEvent::#event_name(w.event())
        });
    }

    // Add regular wait point arms
    for wp in &def.wait_points {
        let name = &wp.name;
        let event_name = &wp.event.event_name;
        arms.push(quote! {
            #flow_name::#name(w) => AnyEvent::#event_name(w.event())
        });
    }

    quote! {
        /// What a bookmark is waiting on, as data.
        pub fn event(s: &#flow_name) -> AnyEvent {
            match s {
                #(#arms),*
            }
        }
    }
}

fn generate_deliver_fn(def: &FlowDef) -> TokenStream {
    let flow_name = &def.name;

    // Determine config type
    let config_type = if let Some(cfg) = &def.config {
        quote! { #cfg }
    } else {
        quote! { () }
    };

    let mut arms: Vec<TokenStream> = Vec::new();

    // Add initial arm if present
    if let Some(initial) = &def.initial {
        let name = &initial.name;
        let response = &initial.event.response;
        let response_str = quote!(#response).to_string();

        let arm = if response_str == "()" {
            quote! {
                (#flow_name::#name(w), AnyResponse::Unit) => w.resume((), cfg)
            }
        } else {
            let variant_name = extract_type_name(response);
            quote! {
                (#flow_name::#name(w), AnyResponse::#variant_name(r)) => w.resume(r, cfg)
            }
        };
        arms.push(arm);
    }

    // Add regular wait point arms
    for wp in &def.wait_points {
        let name = &wp.name;
        let event = &wp.event.event_name;
        let response = find_event_response(def, event);

        let response_str = quote!(#response).to_string();
        let arm = if response_str == "()" {
            quote! {
                (#flow_name::#name(w), AnyResponse::Unit) => w.resume((), cfg)
            }
        } else {
            let variant_name = extract_type_name(&response);
            quote! {
                (#flow_name::#name(w), AnyResponse::#variant_name(r)) => w.resume(r, cfg)
            }
        };
        arms.push(arm);
    }

    quote! {
        /// Decode the response for the bookmark's event and resume with the given config.
        pub fn deliver(s: #flow_name, r: AnyResponse, cfg: &#config_type) -> Result<Next, Mismatch> {
            Ok(match (s, r) {
                #(#arms),*,
                _ => return Err(Mismatch::ResponseMismatch),
            })
        }
    }
}

/// Find the response type for an event by name.
fn find_event_response(def: &FlowDef, event_name: &syn::Ident) -> syn::Type {
    for ev in &def.events {
        if ev.name == *event_name {
            return ev.response.clone();
        }
    }
    // Fallback to unit type
    syn::parse_quote!(())
}

// ============================================================================
// FlowContext Enum
// ============================================================================

fn generate_flow_context(def: &FlowDef) -> TokenStream {
    // Collect wait points that have extras
    let variants: Vec<_> = def
        .wait_points
        .iter()
        .filter(|wp| !wp.extras.is_empty())
        .map(|wp| {
            let name = &wp.name;
            let fields: Vec<_> = wp
                .extras
                .iter()
                .map(|e| {
                    let fname = &e.name;
                    let fty = &e.ty;
                    quote! { #fname: #fty }
                })
                .collect();

            quote! { #name { #(#fields),* } }
        })
        .collect();

    if variants.is_empty() {
        // No extras, just a simple unit context
        quote! {
            /// Flow context - no wait points have extras.
            #[derive(Clone, Copy, Default)]
            #[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
            #[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
            pub struct FlowContext;
        }
    } else {
        quote! {
            /// Flow context - extra data per wait point (not stored in entity).
            #[derive(Clone, Copy, Default)]
            #[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
            #[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
            pub enum FlowContext {
                #[default]
                Empty,
                #(#variants),*
            }
        }
    }
}

// ============================================================================
// Persist Module
// ============================================================================

fn generate_persist(def: &FlowDef) -> TokenStream {
    let decompose_fn = generate_decompose(def);
    let reconstruct_fn = generate_reconstruct(def);
    let message_type_fn = generate_message_type(def);

    quote! {
        #[cfg(feature = "persist")]
        pub mod persist {
            use super::*;
            use super::machine::*;
            use driver_framework::{MessageRecord, Actor, Method, MessageStatus, ReconstructError};

            #message_type_fn
            #decompose_fn
            #reconstruct_fn
        }
    }
}

/// Generate the message_type function that returns the message type string for each wait point.
fn generate_message_type(def: &FlowDef) -> TokenStream {
    let flow_name = &def.name;
    let mut arms: Vec<TokenStream> = Vec::new();

    // Initial wait point
    if let Some(initial) = &def.initial {
        let wp_name = &initial.name;
        let event_name = &initial.event.name;
        let event_name_str = event_name.to_string();
        arms.push(quote! {
            #flow_name::#wp_name(_) => #event_name_str
        });
    }

    // Regular wait points
    for wp in &def.wait_points {
        let wp_name = &wp.name;
        let event_name = &wp.event.event_name;
        let event_name_str = event_name.to_string();
        arms.push(quote! {
            #flow_name::#wp_name(_) => #event_name_str
        });
    }

    quote! {
        /// Get the message type string for a wait point.
        pub fn message_type(wp: &#flow_name) -> &'static str {
            match wp {
                #(#arms),*
            }
        }
    }
}

/// Generate the decompose function.
fn generate_decompose(def: &FlowDef) -> TokenStream {
    let flow_name = &def.name;
    let mut arms: Vec<TokenStream> = Vec::new();

    // Initial wait point (special case - no txn, just id)
    if let Some(initial) = &def.initial {
        let wp_name = &initial.name;
        let event_name = &initial.event.name;
        let event_name_str = event_name.to_string();

        let (source, target, method, expects_async) = message_kind_to_actors(&initial.event.message_kind);

        arms.push(quote! {
            #flow_name::#wp_name(w) => {
                // Initial state uses Uninitialized entity snapshot
                let entity = EntitySnapshot::Uninitialized(UninitializedSnapshot { id: w.id });
                let ctx = FlowContext::default();
                // Use the event() method to get the event struct, then serialize it
                let event = w.event();
                let message = MessageRecord {
                    id: None,
                    source: #source,
                    target: #target,
                    method: #method,
                    in_response_to: None,
                    expects_async: #expects_async,
                    message_type: #event_name_str.to_string(),
                    message_body: serde_json::to_value(&event).unwrap_or_default(),
                    status: MessageStatus::Pending,
                };
                (entity, ctx, message)
            }
        });
    }

    // Regular wait points
    for wp in &def.wait_points {
        let wp_name = &wp.name;
        let event_name = &wp.event.event_name;
        let event_name_str = event_name.to_string();

        let (source, target, method, expects_async) = message_kind_to_actors(&wp.event.message_kind);

        // Build FlowContext
        let ctx_expr = if wp.extras.is_empty() {
            quote! { FlowContext::default() }
        } else {
            let extra_fields: Vec<_> = wp.extras.iter().map(|e| {
                let fname = &e.name;
                quote! { #fname: w.#fname }
            }).collect();
            quote! { FlowContext::#wp_name { #(#extra_fields),* } }
        };

        arms.push(quote! {
            #flow_name::#wp_name(w) => {
                let entity = w.txn.to_snapshot();
                let ctx = #ctx_expr;
                // Use the event() method to get the event struct, then serialize it
                let event = w.event();
                let message = MessageRecord {
                    id: None,
                    source: #source,
                    target: #target,
                    method: #method,
                    in_response_to: None,
                    expects_async: #expects_async,
                    message_type: #event_name_str.to_string(),
                    message_body: serde_json::to_value(&event).unwrap_or_default(),
                    status: MessageStatus::Pending,
                };
                (entity, ctx, message)
            }
        });
    }

    quote! {
        /// Decompose a wait point into persistence-friendly components.
        pub fn decompose(wp: &#flow_name) -> (EntitySnapshot, FlowContext, MessageRecord) {
            match wp {
                #(#arms),*
            }
        }
    }
}

/// Convert MessageKind to (source, target, method, expects_async) token streams.
fn message_kind_to_actors(kind: &crate::waitpoints_ast::MessageKind) -> (TokenStream, TokenStream, TokenStream, bool) {
    use crate::waitpoints_ast::MessageKind;

    match kind {
        MessageKind::RequestToUser => (
            quote! { Actor::ThisSystem },
            quote! { Actor::User },
            quote! { Method::Request },
            true,
        ),
        MessageKind::RequestToUserAck => (
            quote! { Actor::ThisSystem },
            quote! { Actor::User },
            quote! { Method::Request },
            false,
        ),
        MessageKind::RequestToSystem => (
            quote! { Actor::ThisSystem },
            quote! { Actor::ExternalSystem },
            quote! { Method::Request },
            true,
        ),
        MessageKind::AwaitFromSystem => (
            quote! { Actor::ExternalSystem },
            quote! { Actor::ThisSystem },
            quote! { Method::AsyncResponse },
            false,
        ),
        MessageKind::Internal => (
            quote! { Actor::ThisSystem },
            quote! { Actor::ThisSystem },
            quote! { Method::Request },
            true,
        ),
    }
}

/// Generate the reconstruct function.
fn generate_reconstruct(def: &FlowDef) -> TokenStream {
    use std::collections::HashMap;

    let flow_name = &def.name;
    let entity_name = &def.entity;
    let mut arms: Vec<TokenStream> = Vec::new();

    // Initial wait point
    if let Some(initial) = &def.initial {
        let wp_name = &initial.name;
        let event_name = &initial.event.name;
        let event_name_str = event_name.to_string();

        // Initial maps from Uninitialized entity
        let field_names: Vec<_> = initial.fields.iter().map(|f| &f.name).collect();

        arms.push(quote! {
            (EntitySnapshot::Uninitialized(e), #event_name_str) => {
                Ok(#flow_name::#wp_name(#wp_name {
                    #(#field_names: e.#field_names),*
                }))
            }
        });
    }

    // Group wait points by (entity_state, message_type)
    let mut groups: HashMap<(String, String), Vec<&crate::waitpoints_ast::WaitPointDef>> = HashMap::new();
    for wp in &def.wait_points {
        let key = (wp.entity_state.to_string(), wp.event.event_name.to_string());
        groups.entry(key).or_default().push(wp);
    }

    // Generate arms for each group
    for ((entity_state_str, message_type_str), wps) in groups {
        let entity_state = format_ident!("{}", entity_state_str);

        if wps.len() == 1 {
            // Single wait point - simple case
            let wp = wps[0];
            let wp_name = &wp.name;

            if wp.extras.is_empty() {
                arms.push(quote! {
                    (EntitySnapshot::#entity_state(e), #message_type_str) => {
                        let txn = #entity_name::<#entity_state>::from_snapshot(e);
                        Ok(#flow_name::#wp_name(#wp_name { txn }))
                    }
                });
            } else {
                let extra_names: Vec<_> = wp.extras.iter().map(|e| &e.name).collect();
                let extra_names_clone = extra_names.clone();

                arms.push(quote! {
                    (EntitySnapshot::#entity_state(e), #message_type_str) => {
                        match ctx {
                            FlowContext::#wp_name { #(#extra_names),* } => {
                                let txn = #entity_name::<#entity_state>::from_snapshot(e);
                                Ok(#flow_name::#wp_name(#wp_name { txn, #(#extra_names_clone: *#extra_names_clone),* }))
                            }
                            _ => Err(ReconstructError::MissingMessageData("FlowContext mismatch"))
                        }
                    }
                });
            }
        } else {
            // Multiple wait points with same (entity_state, message_type)
            // Generate a single pattern that checks FlowContext
            let mut ctx_arms: Vec<TokenStream> = Vec::new();

            for wp in &wps {
                let wp_name = &wp.name;

                if wp.extras.is_empty() {
                    // No extras - use FlowContext::Empty (or default)
                    ctx_arms.push(quote! {
                        FlowContext::Empty => {
                            let txn = #entity_name::<#entity_state>::from_snapshot(e);
                            Ok(#flow_name::#wp_name(#wp_name { txn }))
                        }
                    });
                } else {
                    let extra_names: Vec<_> = wp.extras.iter().map(|e| &e.name).collect();
                    let extra_names_clone = extra_names.clone();

                    ctx_arms.push(quote! {
                        FlowContext::#wp_name { #(#extra_names),* } => {
                            let txn = #entity_name::<#entity_state>::from_snapshot(e);
                            Ok(#flow_name::#wp_name(#wp_name { txn, #(#extra_names_clone: *#extra_names_clone),* }))
                        }
                    });
                }
            }

            arms.push(quote! {
                (EntitySnapshot::#entity_state(e), #message_type_str) => {
                    match ctx {
                        #(#ctx_arms)*
                        _ => Err(ReconstructError::MissingMessageData("FlowContext mismatch for disambiguation"))
                    }
                }
            });
        }
    }

    quote! {
        /// Reconstruct a wait point from persistence components.
        ///
        /// Note: For wait points sharing (entity_state, message_type) with no extras,
        /// FlowContext cannot disambiguate. Use message_body inspection for those cases.
        #[allow(unreachable_patterns)]
        pub fn reconstruct(
            entity: &EntitySnapshot,
            ctx: &FlowContext,
            messages: &[MessageRecord],
        ) -> Result<#flow_name, ReconstructError> {
            if entity.is_terminal() {
                return Err(ReconstructError::TerminalState);
            }

            let pending = messages.iter().find(|m| m.status == MessageStatus::Pending)
                .ok_or(ReconstructError::NoPendingMessage)?;
            let message_type = pending.message_type.as_str();

            match (entity, message_type) {
                #(#arms),*
                _ => Err(ReconstructError::InvalidStateMessageCombination {
                    state: entity.state_name(),
                    message_type: message_type.to_string(),
                })
            }
        }
    }
}
