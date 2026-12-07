//! Code generation for the entity DSL.
//!
//! Generates:
//! - State structs (one per state)
//! - Terminal enum
//! - Txn<S> wrapper struct
//! - Transition methods on Txn<S>
//! - Pure functions on Txn<S>

use crate::entity_ast::*;
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use syn::Ident;

pub fn generate(def: &EntityDef) -> TokenStream {
    let state_structs = generate_state_structs(def);
    let terminal_enum = generate_terminal_enum(def);
    let wrapper_struct = generate_wrapper_struct(def);
    let transitions = generate_transitions(def);
    let functions = generate_functions(def);
    let terminal_conversions = generate_terminal_conversions(def);
    let entity_snapshot = generate_entity_snapshot(def);

    quote! {
        #state_structs
        #terminal_enum
        #wrapper_struct
        #transitions
        #functions
        #terminal_conversions
        #entity_snapshot
    }
}

fn generate_state_structs(def: &EntityDef) -> TokenStream {
    let mut structs = Vec::new();

    // Non-terminal states
    for state in &def.states {
        let name = &state.name;
        let fields: Vec<_> = state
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
            #[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
            pub struct #name {
                #(#fields),*
            }
        });
    }

    // Terminal states
    for state in &def.terminal_states {
        let name = &state.name;
        let fields: Vec<_> = state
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
            #[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
            pub struct #name {
                #(#fields),*
            }
        });
    }

    quote! { #(#structs)* }
}

fn generate_terminal_enum(def: &EntityDef) -> TokenStream {
    if def.terminal_states.is_empty() {
        return quote! {};
    }

    let variants: Vec<_> = def
        .terminal_states
        .iter()
        .map(|s| {
            let name = &s.name;
            quote! { #name(#name) }
        })
        .collect();

    quote! {
        /// Terminal states as a sum type.
        #[derive(Clone, Copy)]
        #[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
        #[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
        pub enum Terminal {
            #(#variants),*
        }
    }
}

fn generate_wrapper_struct(def: &EntityDef) -> TokenStream {
    let name = &def.name;
    let id_ty = &def.id_field.ty;

    quote! {
        /// Typed view of the entity: its id plus the data of exactly one state.
        #[derive(Clone, Copy)]
        #[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
        #[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
        pub struct #name<S> {
            pub id: #id_ty,
            pub data: S,
        }
    }
}

fn generate_transitions(def: &EntityDef) -> TokenStream {
    // Group transitions by source state
    let mut impls: Vec<TokenStream> = Vec::new();

    // Constructor transitions (no source state)
    let constructors: Vec<_> = def
        .transitions
        .iter()
        .filter(|t| t.source.is_none())
        .collect();

    if !constructors.is_empty() {
        let entity_name = &def.name;

        for trans in constructors {
            let fn_name = &trans.name;
            let target = &trans.target;

            // Build parameter list
            let params: Vec<_> = trans
                .params
                .iter()
                .map(|p| {
                    // Find the type from the target state's fields or id
                    let ty = find_param_type(def, p, &trans.target);
                    quote! { #p: #ty }
                })
                .collect();

            // Build field initializers
            let field_inits: Vec<_> = trans
                .field_mappings
                .iter()
                .map(|fm| {
                    let field = &fm.field;
                    if let Some(expr) = &fm.expr {
                        quote! { #field: #expr }
                    } else {
                        quote! { #field }
                    }
                })
                .collect();

            impls.push(quote! {
                impl #entity_name<#target> {
                    pub fn #fn_name(#(#params),*) -> Self {
                        #entity_name {
                            id: id,
                            data: #target { #(#field_inits),* }
                        }
                    }
                }
            });
        }
    }

    // Regular transitions (with source state)
    // Group by source state
    use std::collections::HashMap;
    let mut by_source: HashMap<String, Vec<&TransitionDef>> = HashMap::new();

    for trans in &def.transitions {
        if let Some(source) = &trans.source {
            by_source
                .entry(source.to_string())
                .or_default()
                .push(trans);
        }
    }

    let entity_name = &def.name;

    for (source_name, transitions) in by_source {
        let source = format_ident!("{}", source_name);

        let methods: Vec<_> = transitions
            .iter()
            .map(|trans| {
                let fn_name = &trans.name;
                let target = &trans.target;

                // Build parameter list
                let params: Vec<_> = trans
                    .params
                    .iter()
                    .map(|p| {
                        let ty = find_param_type(def, p, &trans.target);
                        quote! { #p: #ty }
                    })
                    .collect();

                // Build field initializers
                let field_inits: Vec<_> = trans
                    .field_mappings
                    .iter()
                    .map(|fm| {
                        let field = &fm.field;
                        if let Some(expr) = &fm.expr {
                            quote! { #field: #expr }
                        } else {
                            // Shorthand: check if it's a parameter or a source field
                            let is_param = trans.params.iter().any(|p| p == field);
                            if is_param {
                                // It's a parameter, use it directly
                                quote! { #field }
                            } else {
                                // It's from the source state
                                quote! { #field: self.data.#field }
                            }
                        }
                    })
                    .collect();

                quote! {
                    pub fn #fn_name(self #(, #params)*) -> #entity_name<#target> {
                        #entity_name {
                            id: self.id,
                            data: #target { #(#field_inits),* }
                        }
                    }
                }
            })
            .collect();

        impls.push(quote! {
            impl #entity_name<#source> {
                #(#methods)*
            }
        });
    }

    quote! { #(#impls)* }
}

fn generate_functions(def: &EntityDef) -> TokenStream {
    // Group functions by source state
    use std::collections::HashMap;
    let mut by_source: HashMap<String, Vec<&FunctionDef>> = HashMap::new();

    for func in &def.functions {
        by_source
            .entry(func.source.to_string())
            .or_default()
            .push(func);
    }

    let entity_name = &def.name;
    let mut impls = Vec::new();

    for (source_name, functions) in by_source {
        let source = format_ident!("{}", source_name);

        let methods: Vec<_> = functions
            .iter()
            .map(|func| {
                let fn_name = &func.name;
                let return_type = &func.return_type;
                let body = &func.body;

                let params: Vec<_> = func
                    .params
                    .iter()
                    .map(|p| {
                        let pname = &p.name;
                        let pty = &p.ty;
                        quote! { #pname: #pty }
                    })
                    .collect();

                // Replace `self.field` with `self.data.field` in the body
                // For now, we'll require the user to write `self.data.field`
                // or we can do a simple token replacement

                quote! {
                    pub fn #fn_name(&self #(, #params)*) -> #return_type {
                        #body
                    }
                }
            })
            .collect();

        impls.push(quote! {
            impl #entity_name<#source> {
                #(#methods)*
            }
        });
    }

    quote! { #(#impls)* }
}

fn generate_terminal_conversions(def: &EntityDef) -> TokenStream {
    if def.terminal_states.is_empty() {
        return quote! {};
    }

    let entity_name = &def.name;

    let conversions: Vec<_> = def
        .terminal_states
        .iter()
        .map(|state| {
            let name = &state.name;
            quote! {
                impl #entity_name<#name> {
                    pub fn terminal(self) -> #entity_name<Terminal> {
                        #entity_name {
                            id: self.id,
                            data: Terminal::#name(self.data)
                        }
                    }
                }
            }
        })
        .collect();

    quote! { #(#conversions)* }
}

/// Find the type for a parameter by looking at the target state's fields
fn find_param_type(def: &EntityDef, param: &Ident, target: &Ident) -> TokenStream {
    // Check if param is 'id'
    if param == "id" {
        let id_ty = &def.id_field.ty;
        return quote! { #id_ty };
    }

    // Find the target state
    let target_state = def
        .states
        .iter()
        .chain(def.terminal_states.iter())
        .find(|s| s.name == *target);

    if let Some(state) = target_state {
        // Find the field in the target state
        if let Some(field) = state.fields.iter().find(|f| f.name == *param) {
            let ty = &field.ty;
            return quote! { #ty };
        }
    }

    // Fallback: use the param name as a type (will cause compile error if wrong)
    let ty = format_ident!("{}", param.to_string().to_uppercase());
    quote! { #ty }
}

/// Generate EntitySnapshot enum for persistence.
///
/// This creates a flat enum with one variant per state (both non-terminal and terminal).
/// Each variant wraps a struct containing the state's fields plus the entity id.
fn generate_entity_snapshot(def: &EntityDef) -> TokenStream {
    let entity_name = &def.name;
    let id_ty = &def.id_field.ty;

    // Generate snapshot struct for each non-terminal state
    let non_terminal_structs: Vec<_> = def
        .states
        .iter()
        .map(|state| {
            let name = &state.name;
            let snapshot_name = format_ident!("{}Snapshot", name);
            let fields: Vec<_> = state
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
                #[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
                pub struct #snapshot_name {
                    pub id: #id_ty,
                    #(#fields),*
                }
            }
        })
        .collect();

    // Generate snapshot struct for each terminal state
    let terminal_structs: Vec<_> = def
        .terminal_states
        .iter()
        .map(|state| {
            let name = &state.name;
            let snapshot_name = format_ident!("{}Snapshot", name);
            let fields: Vec<_> = state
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
                #[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
                pub struct #snapshot_name {
                    pub id: #id_ty,
                    #(#fields),*
                }
            }
        })
        .collect();

    // Generate EntitySnapshot enum variants
    let non_terminal_variants: Vec<_> = def
        .states
        .iter()
        .map(|state| {
            let name = &state.name;
            let snapshot_name = format_ident!("{}Snapshot", name);
            quote! { #name(#snapshot_name) }
        })
        .collect();

    let terminal_variants: Vec<_> = def
        .terminal_states
        .iter()
        .map(|state| {
            let name = &state.name;
            let snapshot_name = format_ident!("{}Snapshot", name);
            quote! { #name(#snapshot_name) }
        })
        .collect();

    // Generate state_name() match arms
    let non_terminal_state_names: Vec<_> = def
        .states
        .iter()
        .map(|state| {
            let name = &state.name;
            let name_str = name.to_string();
            quote! { EntitySnapshot::#name(_) => #name_str }
        })
        .collect();

    let terminal_state_names: Vec<_> = def
        .terminal_states
        .iter()
        .map(|state| {
            let name = &state.name;
            let name_str = name.to_string();
            quote! { EntitySnapshot::#name(_) => #name_str }
        })
        .collect();

    // Generate is_terminal() match arms
    let terminal_is_terminal: Vec<_> = def
        .terminal_states
        .iter()
        .map(|state| {
            let name = &state.name;
            quote! { EntitySnapshot::#name(_) }
        })
        .collect();

    // Generate id() match arms
    let non_terminal_ids: Vec<_> = def
        .states
        .iter()
        .map(|state| {
            let name = &state.name;
            quote! { EntitySnapshot::#name(e) => e.id }
        })
        .collect();

    let terminal_ids: Vec<_> = def
        .terminal_states
        .iter()
        .map(|state| {
            let name = &state.name;
            quote! { EntitySnapshot::#name(e) => e.id }
        })
        .collect();

    // Generate from_txn() conversion methods
    let from_txn_impls: Vec<_> = def
        .states
        .iter()
        .chain(def.terminal_states.iter())
        .map(|state| {
            let name = &state.name;
            let snapshot_name = format_ident!("{}Snapshot", name);
            let field_copies: Vec<_> = state
                .fields
                .iter()
                .map(|f| {
                    let fname = &f.name;
                    quote! { #fname: self.data.#fname }
                })
                .collect();

            quote! {
                impl #entity_name<#name> {
                    /// Convert to EntitySnapshot for persistence.
                    pub fn to_snapshot(&self) -> EntitySnapshot {
                        EntitySnapshot::#name(#snapshot_name {
                            id: self.id,
                            #(#field_copies),*
                        })
                    }
                }
            }
        })
        .collect();

    // Generate from_snapshot() conversion methods (only for non-terminal states)
    let from_snapshot_impls: Vec<_> = def
        .states
        .iter()
        .map(|state| {
            let name = &state.name;
            let snapshot_name = format_ident!("{}Snapshot", name);
            let field_copies: Vec<_> = state
                .fields
                .iter()
                .map(|f| {
                    let fname = &f.name;
                    quote! { #fname: snapshot.#fname }
                })
                .collect();

            quote! {
                impl #entity_name<#name> {
                    /// Reconstruct from EntitySnapshot.
                    pub fn from_snapshot(snapshot: &#snapshot_name) -> Self {
                        #entity_name {
                            id: snapshot.id,
                            data: #name {
                                #(#field_copies),*
                            }
                        }
                    }
                }
            }
        })
        .collect();

    // Build is_terminal match expression
    let is_terminal_expr = if terminal_is_terminal.is_empty() {
        quote! { false }
    } else {
        quote! {
            matches!(self, #(#terminal_is_terminal)|*)
        }
    };

    quote! {
        // Snapshot structs
        #(#non_terminal_structs)*
        #(#terminal_structs)*

        /// EntitySnapshot: one variant per state for persistence.
        #[derive(Clone, Copy)]
        #[cfg_attr(feature = "runtime", derive(Debug, PartialEq, Eq))]
        #[cfg_attr(feature = "persist", derive(serde::Serialize, serde::Deserialize))]
        pub enum EntitySnapshot {
            #(#non_terminal_variants),*,
            #(#terminal_variants),*
        }

        impl EntitySnapshot {
            /// Get the state name as a string.
            pub fn state_name(&self) -> &'static str {
                match self {
                    #(#non_terminal_state_names),*,
                    #(#terminal_state_names),*
                }
            }

            /// Check if this is a terminal state.
            pub fn is_terminal(&self) -> bool {
                #is_terminal_expr
            }

            /// Get the entity ID.
            pub fn id(&self) -> #id_ty {
                match self {
                    #(#non_terminal_ids),*,
                    #(#terminal_ids),*
                }
            }
        }

        // Conversion from Txn<S> to EntitySnapshot
        #(#from_txn_impls)*

        // Conversion from EntitySnapshot back to Txn<S>
        #(#from_snapshot_impls)*
    }
}
