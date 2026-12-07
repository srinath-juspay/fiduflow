//! Core AST and code generation for flow macros.
//!
//! This crate provides:
//! - `entity_ast` / `entity_gen` - Entity DSL parsing and code generation
//! - `waitpoints_ast` / `waitpoints_gen` - Wait points DSL parsing and code generation
//!
//! Used by:
//! - `flow-macro` - The proc-macro crate
//! - `flow-gen` - The code generator binary

pub mod entity_ast;
pub mod entity_gen;
pub mod waitpoints_ast;
pub mod waitpoints_gen;

// Re-export key types for convenience
pub use entity_ast::EntityDef;
pub use waitpoints_ast::FlowDef;

use proc_macro2::TokenStream;

/// Parse and generate entity code from DSL source.
pub fn generate_entity(input: TokenStream) -> syn::Result<TokenStream> {
    let def: EntityDef = syn::parse2(input)?;
    Ok(entity_gen::generate(&def))
}

/// Parse and generate flow/waitpoints code from DSL source.
pub fn generate_flow(input: TokenStream) -> syn::Result<TokenStream> {
    let def: FlowDef = syn::parse2(input)?;
    Ok(waitpoints_gen::generate(&def))
}
