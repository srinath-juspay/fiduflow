//! AST for the entity DSL.
//!
//! ```text
//! entity Txn {
//!     id: TxnId;
//!
//!     states {
//!         Initiated { payer: PayerId }
//!         Validated { payer: PayerId, intent: ValidIntent }
//!         ...
//!         terminal {
//!             Success { req: PayRequest, debit_ref: Option<Ref>, credit_ref: Ref }
//!             Failed { req: PayRequest, reason: Reason }
//!             ...
//!         }
//!     }
//!
//!     transitions {
//!         new(id, payer) -> Initiated { payer }
//!         validate(intent) : Initiated -> Validated { payer, intent }
//!         ...
//!     }
//!
//!     functions {
//!         build_req_pay() : Authenticated -> PayRequest { ... }
//!     }
//! }
//! ```

use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{braced, parenthesized, Expr, Ident, Token, Type};

/// Top-level entity definition
#[derive(Debug)]
pub struct EntityDef {
    pub name: Ident,
    pub id_field: FieldDef,
    pub states: Vec<StateDef>,
    pub terminal_states: Vec<StateDef>,
    pub transitions: Vec<TransitionDef>,
    pub functions: Vec<FunctionDef>,
}

/// A field definition: `name: Type`
#[derive(Debug, Clone)]
pub struct FieldDef {
    pub name: Ident,
    pub ty: Type,
}

/// A state definition: `StateName { field: Type, ... }`
#[derive(Debug, Clone)]
pub struct StateDef {
    pub name: Ident,
    pub fields: Vec<FieldDef>,
}

/// A transition definition: `name(params) : Source -> Target { field_mappings }`
#[derive(Debug)]
pub struct TransitionDef {
    pub name: Ident,
    pub params: Vec<Ident>,
    pub source: Option<Ident>, // None for constructors like `new`
    pub target: Ident,
    pub field_mappings: Vec<FieldMapping>,
}

/// A field mapping in a transition: `field_name: expr` or just `field_name`
#[derive(Debug)]
pub struct FieldMapping {
    pub field: Ident,
    pub expr: Option<Expr>, // None means field is same as source (shorthand)
}

/// A pure function definition: `name() : State -> ReturnType { body }`
#[derive(Debug)]
pub struct FunctionDef {
    pub name: Ident,
    pub params: Vec<FieldDef>,
    pub source: Ident,
    pub return_type: Type,
    pub body: Expr,
}

impl Parse for FieldDef {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let name: Ident = input.parse()?;
        input.parse::<Token![:]>()?;
        let ty: Type = input.parse()?;
        Ok(FieldDef { name, ty })
    }
}

impl Parse for StateDef {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let name: Ident = input.parse()?;
        let fields = if input.peek(syn::token::Brace) {
            let content;
            braced!(content in input);
            let fields: Punctuated<FieldDef, Token![,]> =
                content.parse_terminated(FieldDef::parse, Token![,])?;
            fields.into_iter().collect()
        } else {
            Vec::new()
        };
        Ok(StateDef { name, fields })
    }
}

impl Parse for FieldMapping {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let field: Ident = input.parse()?;
        let expr = if input.peek(Token![:]) {
            input.parse::<Token![:]>()?;
            Some(input.parse()?)
        } else {
            None
        };
        Ok(FieldMapping { field, expr })
    }
}

impl Parse for TransitionDef {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let name: Ident = input.parse()?;

        // Parse parameters: (param1, param2, ...)
        let params = if input.peek(syn::token::Paren) {
            let content;
            parenthesized!(content in input);
            let params: Punctuated<Ident, Token![,]> =
                content.parse_terminated(Ident::parse, Token![,])?;
            params.into_iter().collect()
        } else {
            Vec::new()
        };

        // Parse source state (optional): `: Source`
        let source = if input.peek(Token![:]) {
            input.parse::<Token![:]>()?;
            Some(input.parse()?)
        } else {
            None
        };

        // Parse arrow and target: `-> Target`
        input.parse::<Token![->]>()?;
        let target: Ident = input.parse()?;

        // Parse field mappings: `{ field1, field2: expr, ... }`
        let field_mappings = if input.peek(syn::token::Brace) {
            let content;
            braced!(content in input);
            let mappings: Punctuated<FieldMapping, Token![,]> =
                content.parse_terminated(FieldMapping::parse, Token![,])?;
            mappings.into_iter().collect()
        } else {
            Vec::new()
        };

        Ok(TransitionDef {
            name,
            params,
            source,
            target,
            field_mappings,
        })
    }
}

impl Parse for FunctionDef {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let name: Ident = input.parse()?;

        // Parse parameters: (param1: Type, ...)
        let params = if input.peek(syn::token::Paren) {
            let content;
            parenthesized!(content in input);
            if content.is_empty() {
                Vec::new()
            } else {
                let params: Punctuated<FieldDef, Token![,]> =
                    content.parse_terminated(FieldDef::parse, Token![,])?;
                params.into_iter().collect()
            }
        } else {
            Vec::new()
        };

        // Parse `: Source -> ReturnType`
        input.parse::<Token![:]>()?;
        let source: Ident = input.parse()?;
        input.parse::<Token![->]>()?;
        let return_type: Type = input.parse()?;

        // Parse body: `{ expr }`
        let content;
        braced!(content in input);
        let body: Expr = content.parse()?;

        Ok(FunctionDef {
            name,
            params,
            source,
            return_type,
            body,
        })
    }
}

impl Parse for EntityDef {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        // `entity Txn {`
        let _entity_kw: Ident = input.parse()?;
        let name: Ident = input.parse()?;

        let content;
        braced!(content in input);

        // Parse id field: `id: TxnId;`
        let id_kw: Ident = content.parse()?;
        if id_kw != "id" {
            return Err(syn::Error::new(id_kw.span(), "expected `id: <Type>;`"));
        }
        content.parse::<Token![:]>()?;
        let id_ty: Type = content.parse()?;
        content.parse::<Token![;]>()?;

        let id_field = FieldDef {
            name: id_kw,
            ty: id_ty,
        };

        let mut states = Vec::new();
        let mut terminal_states = Vec::new();
        let mut transitions = Vec::new();
        let mut functions = Vec::new();

        while !content.is_empty() {
            let section_kw: Ident = content.parse()?;
            match section_kw.to_string().as_str() {
                "states" => {
                    let section;
                    braced!(section in content);
                    while !section.is_empty() {
                        // Check for `terminal { ... }` subsection
                        if section.peek(Ident) {
                            let fork = section.fork();
                            let maybe_terminal: Ident = fork.parse()?;
                            if maybe_terminal == "terminal" {
                                section.parse::<Ident>()?; // consume "terminal"
                                let terminal_section;
                                braced!(terminal_section in section);
                                while !terminal_section.is_empty() {
                                    terminal_states.push(terminal_section.parse()?);
                                }
                                continue;
                            }
                        }
                        states.push(section.parse()?);
                    }
                }
                "transitions" => {
                    let section;
                    braced!(section in content);
                    while !section.is_empty() {
                        transitions.push(section.parse()?);
                    }
                }
                "functions" => {
                    let section;
                    braced!(section in content);
                    while !section.is_empty() {
                        functions.push(section.parse()?);
                    }
                }
                other => {
                    return Err(syn::Error::new(
                        section_kw.span(),
                        format!("unknown section `{other}`; expected states, transitions, or functions"),
                    ));
                }
            }
        }

        Ok(EntityDef {
            name,
            id_field,
            states,
            terminal_states,
            transitions,
            functions,
        })
    }
}
