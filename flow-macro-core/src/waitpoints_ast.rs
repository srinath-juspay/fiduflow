//! AST for the wait_points/flow DSL.
//!
//! ```text
//! flow PayerPay for Txn -> Terminal {
//!     config: FlowConfig;
//!
//!     events {
//!         CollectMpin { payer: PayerId, intent: ValidIntent } -> Mpin;
//!         ...
//!     }
//!
//!     wait_points {
//!         AtCollectMpin @ Validated
//!             message: request_to_user CollectMpin { payer: txn.data.payer, intent: txn.data.intent }
//!             resume(mpin) {
//!                 txn <- authenticate(mpin);
//!                 -> AtReqPay + { req }
//!             };
//!         ...
//!     }
//! }
//! ```
//!
//! Message classification keywords:
//! - `request_to_user` - ThisSystem → User, expects async response
//! - `request_to_user_ack` - ThisSystem → User, expects ack only (Notify)
//! - `request_to_system` - ThisSystem → ExternalSystem, expects async response
//! - `await_from_system` - ExternalSystem → ThisSystem, AsyncResponse
//! - `internal` - ThisSystem → ThisSystem, internal request

use syn::parse::{Parse, ParseStream};
use syn::punctuated::Punctuated;
use syn::{braced, parenthesized, Expr, Ident, Token, Type};

/// Top-level flow definition
#[derive(Debug)]
pub struct FlowDef {
    pub name: Ident,
    pub entity: Ident,
    pub done: Type,
    pub config: Option<Type>,
    pub initial: Option<InitialDef>,
    pub events: Vec<EventDef>,
    pub wait_points: Vec<WaitPointDef>,
}

/// Initial wait point definition (special entry point without Txn<State>)
///
/// ```text
/// initial AtInit {
///     id: TxnId
/// }
/// event: Init { id: self.id } -> PayerId;
/// resume(payer) {
///     -> AtGetPaymentIntent { txn: Txn::new(self.id, payer) }
/// }
/// ```
#[derive(Debug)]
pub struct InitialDef {
    pub name: Ident,
    pub fields: Vec<FieldDef>,
    pub event: InitialEventDef,
    pub resume_param: Ident,
    pub resume_body: InitialResumeBody,
}

/// Event definition for initial wait point (inline, not referencing events block)
#[derive(Debug)]
pub struct InitialEventDef {
    pub message_kind: MessageKind,
    pub name: Ident,
    pub fields: Vec<FieldExpr>,
    pub response: Type,
}

/// Resume body for initial - simpler than regular, just produces a goto
#[derive(Debug)]
pub struct InitialResumeBody {
    pub statements: Vec<InitialStmt>,
    pub target: Ident,
    pub target_fields: Vec<FieldExpr>,
}

/// Statement in initial resume body
#[derive(Debug)]
pub enum InitialStmt {
    /// `let name = expr;`
    Let { name: Ident, expr: Expr },
}

/// Event definition: `EventName { fields } -> ResponseType;`
#[derive(Debug)]
pub struct EventDef {
    pub name: Ident,
    pub fields: Vec<FieldDef>,
    pub response: Type,
}

/// Message classification for persistence layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    /// Request from ThisSystem to User, expects async response
    RequestToUser,
    /// Request from ThisSystem to User, expects ack only (Notify)
    RequestToUserAck,
    /// Request from ThisSystem to ExternalSystem, expects async response
    RequestToSystem,
    /// Waiting for AsyncResponse from ExternalSystem
    AwaitFromSystem,
    /// Internal system request (ThisSystem to ThisSystem)
    Internal,
}

/// Field definition: `name: Type`
#[derive(Debug, Clone)]
pub struct FieldDef {
    pub name: Ident,
    pub ty: Type,
}

/// Wait point definition
#[derive(Debug)]
pub struct WaitPointDef {
    pub name: Ident,
    pub entity_state: Ident,
    pub extras: Vec<FieldDef>,
    pub event: EventInstance,
    pub resume_param: Ident,
    pub resume_body: ResumeBody,
}

/// Event instantiation with message classification: `request_to_user EventName { field: expr, ... }`
#[derive(Debug)]
pub struct EventInstance {
    pub message_kind: MessageKind,
    pub event_name: Ident,
    pub field_exprs: Vec<FieldExpr>,
}

/// Field expression in event instantiation
#[derive(Debug)]
pub struct FieldExpr {
    pub field: Ident,
    pub expr: Expr,
}

/// Resume body - sequence of statements ending in a transition or Done
#[derive(Debug)]
pub struct ResumeBody {
    pub statements: Vec<ResumeStmt>,
    pub terminal: TerminalExpr,
}

/// A statement in the resume body
#[derive(Debug)]
pub enum ResumeStmt {
    /// `let name = expr;`
    Let { name: Ident, expr: Expr },
    /// `txn <- transition(args);`
    Transition { transition: Ident, args: Vec<Expr> },
    /// `match expr { ... }` that doesn't end the body
    Match { expr: Expr, arms: Vec<MatchArm> },
}

/// Terminal expression - how the resume ends
#[derive(Debug)]
pub enum TerminalExpr {
    /// `-> WaitPoint` or `-> WaitPoint + { extras }`
    Goto { target: Ident, extras: Vec<FieldExpr> },
    /// `Done(expr)`
    Done { expr: Expr },
    /// `match expr { arms }` where each arm is terminal
    Match { expr: Expr, arms: Vec<MatchArm> },
    /// `if cond { then_body } else { else_body }` where both branches are terminal
    If {
        cond: Expr,
        then_body: Box<MatchArmBody>,
        else_body: Box<MatchArmBody>,
    },
}

/// A match arm with terminal expressions
#[derive(Debug)]
pub struct MatchArm {
    pub pattern: syn::Pat,
    pub guard: Option<Expr>,
    pub body: MatchArmBody,
}

/// Body of a match arm - can have statements before terminal
#[derive(Debug)]
pub struct MatchArmBody {
    pub statements: Vec<ResumeStmt>,
    pub terminal: Box<TerminalExpr>,
}

// ============================================================================
// Parsing
// ============================================================================

impl Parse for FieldDef {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let name: Ident = input.parse()?;
        input.parse::<Token![:]>()?;
        let ty: Type = input.parse()?;
        Ok(FieldDef { name, ty })
    }
}

impl Parse for EventDef {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let name: Ident = input.parse()?;

        // Parse fields: `{ field: Type, ... }`
        let fields = if input.peek(syn::token::Brace) {
            let content;
            braced!(content in input);
            let fields: Punctuated<FieldDef, Token![,]> =
                content.parse_terminated(FieldDef::parse, Token![,])?;
            fields.into_iter().collect()
        } else {
            Vec::new()
        };

        // Parse response: `-> Type`
        input.parse::<Token![->]>()?;
        let response: Type = input.parse()?;
        input.parse::<Token![;]>()?;

        Ok(EventDef {
            name,
            fields,
            response,
        })
    }
}

impl Parse for FieldExpr {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let field: Ident = input.parse()?;
        input.parse::<Token![:]>()?;
        let expr: Expr = input.parse()?;
        Ok(FieldExpr { field, expr })
    }
}

impl Parse for EventInstance {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        // Parse message kind keyword
        let kind_ident: Ident = input.parse()?;
        let message_kind = match kind_ident.to_string().as_str() {
            "request_to_user" => MessageKind::RequestToUser,
            "request_to_user_ack" => MessageKind::RequestToUserAck,
            "request_to_system" => MessageKind::RequestToSystem,
            "await_from_system" => MessageKind::AwaitFromSystem,
            "internal" => MessageKind::Internal,
            other => {
                return Err(syn::Error::new(
                    kind_ident.span(),
                    format!(
                        "unknown message kind `{other}`; expected one of: \
                        request_to_user, request_to_user_ack, request_to_system, \
                        await_from_system, internal"
                    ),
                ));
            }
        };

        let event_name: Ident = input.parse()?;

        let field_exprs = if input.peek(syn::token::Brace) {
            let content;
            braced!(content in input);
            let exprs: Punctuated<FieldExpr, Token![,]> =
                content.parse_terminated(FieldExpr::parse, Token![,])?;
            exprs.into_iter().collect()
        } else {
            Vec::new()
        };

        Ok(EventInstance {
            message_kind,
            event_name,
            field_exprs,
        })
    }
}

fn parse_match_arm(input: ParseStream) -> syn::Result<MatchArm> {
    let pattern: syn::Pat = syn::Pat::parse_multi(input)?;

    // Optional guard: `if condition`
    let guard = if input.peek(Token![if]) {
        input.parse::<Token![if]>()?;
        Some(input.parse()?)
    } else {
        None
    };

    input.parse::<Token![=>]>()?;

    // Parse arm body
    let body = parse_match_arm_body(input)?;

    // Consume trailing comma if present
    if input.peek(Token![,]) {
        input.parse::<Token![,]>()?;
    }

    Ok(MatchArm {
        pattern,
        guard,
        body,
    })
}

fn parse_match_arm_body(input: ParseStream) -> syn::Result<MatchArmBody> {
    let mut statements = Vec::new();

    // Check if it's a block
    if input.peek(syn::token::Brace) {
        let content;
        braced!(content in input);
        return parse_match_arm_body(&content);
    }

    // Parse statements and terminal
    loop {
        // Check for terminal expressions first
        if input.peek(Token![->]) {
            // Goto
            input.parse::<Token![->]>()?;
            let target: Ident = input.parse()?;

            let extras = if input.peek(Token![+]) {
                input.parse::<Token![+]>()?;
                let content;
                braced!(content in input);
                let exprs: Punctuated<FieldExpr, Token![,]> =
                    content.parse_terminated(FieldExpr::parse, Token![,])?;
                exprs.into_iter().collect()
            } else {
                Vec::new()
            };

            return Ok(MatchArmBody {
                statements,
                terminal: Box::new(TerminalExpr::Goto { target, extras }),
            });
        }

        // Check for Done(...)
        if input.peek(Ident) {
            let fork = input.fork();
            let ident: Ident = fork.parse()?;

            if ident == "Done" {
                input.parse::<Ident>()?;
                let content;
                parenthesized!(content in input);
                let expr: Expr = content.parse()?;

                return Ok(MatchArmBody {
                    statements,
                    terminal: Box::new(TerminalExpr::Done { expr }),
                });
            }
        }

        // Check for match expression (match is a keyword, not an Ident)
        if input.peek(Token![match]) {
            input.parse::<Token![match]>()?;
            // Use parse_without_eager_brace to avoid consuming the match arms brace as a struct literal
            let expr: Expr = Expr::parse_without_eager_brace(input)?;
            let content;
            braced!(content in input);

            let mut arms = Vec::new();
            while !content.is_empty() {
                arms.push(parse_match_arm(&content)?);
            }

            return Ok(MatchArmBody {
                statements,
                terminal: Box::new(TerminalExpr::Match { expr, arms }),
            });
        }

        // Check for if expression
        if input.peek(Token![if]) {
            input.parse::<Token![if]>()?;
            let cond: Expr = Expr::parse_without_eager_brace(input)?;

            // Parse then branch
            let then_content;
            braced!(then_content in input);
            let then_body = parse_match_arm_body(&then_content)?;

            // Parse else branch (required for terminal if)
            input.parse::<Token![else]>()?;
            let else_content;
            braced!(else_content in input);
            let else_body = parse_match_arm_body(&else_content)?;

            return Ok(MatchArmBody {
                statements,
                terminal: Box::new(TerminalExpr::If {
                    cond,
                    then_body: Box::new(then_body),
                    else_body: Box::new(else_body),
                }),
            });
        }

        // Parse a statement
        if input.peek(Token![let]) {
            input.parse::<Token![let]>()?;
            let name: Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            let expr: Expr = input.parse()?;
            input.parse::<Token![;]>()?;
            statements.push(ResumeStmt::Let { name, expr });
        } else if input.peek(Ident) {
            let fork = input.fork();
            let ident: Ident = fork.parse()?;

            if ident == "txn" {
                // txn <- transition(args);
                input.parse::<Ident>()?;
                input.parse::<Token![<]>()?;
                input.parse::<Token![-]>()?;
                let transition: Ident = input.parse()?;

                let args = if input.peek(syn::token::Paren) {
                    let content;
                    parenthesized!(content in input);
                    let args: Punctuated<Expr, Token![,]> =
                        content.parse_terminated(Expr::parse, Token![,])?;
                    args.into_iter().collect()
                } else {
                    Vec::new()
                };

                input.parse::<Token![;]>()?;
                statements.push(ResumeStmt::Transition { transition, args });
            } else {
                return Err(syn::Error::new(
                    input.span(),
                    "expected `let`, `txn <-`, `->`, `Done(...)`, or `match`",
                ));
            }
        } else if input.is_empty() {
            return Err(syn::Error::new(
                input.span(),
                "expected terminal expression (`->` or `Done(...)`)",
            ));
        } else {
            return Err(syn::Error::new(
                input.span(),
                "unexpected token in resume body",
            ));
        }
    }
}

impl Parse for ResumeBody {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let body = parse_match_arm_body(input)?;
        Ok(ResumeBody {
            statements: body.statements,
            terminal: *body.terminal,
        })
    }
}

impl Parse for WaitPointDef {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        // `WaitPointName @ EntityState`
        let name: Ident = input.parse()?;
        input.parse::<Token![@]>()?;
        let entity_state: Ident = input.parse()?;

        // Optional extras: `+ { field: Type, ... }`
        let extras = if input.peek(Token![+]) {
            input.parse::<Token![+]>()?;
            let content;
            braced!(content in input);
            let fields: Punctuated<FieldDef, Token![,]> =
                content.parse_terminated(FieldDef::parse, Token![,])?;
            fields.into_iter().collect()
        } else {
            Vec::new()
        };

        // `message: <kind> EventInstance` or legacy `event: EventInstance`
        let msg_kw: Ident = input.parse()?;
        if msg_kw != "message" && msg_kw != "event" {
            return Err(syn::Error::new(msg_kw.span(), "expected `message:` or `event:`"));
        }
        input.parse::<Token![:]>()?;

        // If using legacy `event:` syntax, default to request_to_user
        let event: EventInstance = if msg_kw == "event" {
            // Legacy syntax: just event name and fields, default to request_to_user
            let event_name: Ident = input.parse()?;
            let field_exprs = if input.peek(syn::token::Brace) {
                let content;
                braced!(content in input);
                let exprs: Punctuated<FieldExpr, Token![,]> =
                    content.parse_terminated(FieldExpr::parse, Token![,])?;
                exprs.into_iter().collect()
            } else {
                Vec::new()
            };
            EventInstance {
                message_kind: MessageKind::RequestToUser,
                event_name,
                field_exprs,
            }
        } else {
            // New syntax with message kind
            input.parse()?
        };

        // `resume(param) { body }`
        let resume_kw: Ident = input.parse()?;
        if resume_kw != "resume" {
            return Err(syn::Error::new(resume_kw.span(), "expected `resume(...)`"));
        }
        let paren;
        parenthesized!(paren in input);
        let resume_param: Ident = paren.parse()?;

        let body_content;
        braced!(body_content in input);
        let resume_body: ResumeBody = body_content.parse()?;

        // Optional semicolon
        if input.peek(Token![;]) {
            input.parse::<Token![;]>()?;
        }

        Ok(WaitPointDef {
            name,
            entity_state,
            extras,
            event,
            resume_param,
            resume_body,
        })
    }
}

/// Parse initial block:
/// ```text
/// initial AtInit {
///     id: TxnId
/// }
/// message: internal Init { id: self.id } -> PayerId;
/// resume(payer) {
///     -> AtGetPaymentIntent { txn: Txn::new(self.id, payer) }
/// }
/// ```
fn parse_initial(input: ParseStream) -> syn::Result<InitialDef> {
    // `AtInit { fields }`
    let name: Ident = input.parse()?;

    let fields_content;
    braced!(fields_content in input);
    let fields: Punctuated<FieldDef, Token![,]> =
        fields_content.parse_terminated(FieldDef::parse, Token![,])?;
    let fields: Vec<FieldDef> = fields.into_iter().collect();

    // `message: <kind> EventName { field_exprs } -> ResponseType;` or legacy `event: ...`
    let msg_kw: Ident = input.parse()?;
    if msg_kw != "message" && msg_kw != "event" {
        return Err(syn::Error::new(msg_kw.span(), "expected `message:` or `event:`"));
    }
    input.parse::<Token![:]>()?;

    // Parse message kind (or default to Internal for legacy event: syntax)
    let message_kind = if msg_kw == "message" {
        let kind_ident: Ident = input.parse()?;
        match kind_ident.to_string().as_str() {
            "request_to_user" => MessageKind::RequestToUser,
            "request_to_user_ack" => MessageKind::RequestToUserAck,
            "request_to_system" => MessageKind::RequestToSystem,
            "await_from_system" => MessageKind::AwaitFromSystem,
            "internal" => MessageKind::Internal,
            other => {
                return Err(syn::Error::new(
                    kind_ident.span(),
                    format!("unknown message kind `{other}`"),
                ));
            }
        }
    } else {
        // Legacy event: syntax defaults to Internal for initial
        MessageKind::Internal
    };

    let event_name: Ident = input.parse()?;
    let event_fields = if input.peek(syn::token::Brace) {
        let content;
        braced!(content in input);
        let exprs: Punctuated<FieldExpr, Token![,]> =
            content.parse_terminated(FieldExpr::parse, Token![,])?;
        exprs.into_iter().collect()
    } else {
        Vec::new()
    };
    input.parse::<Token![->]>()?;
    let response: Type = input.parse()?;
    input.parse::<Token![;]>()?;

    let event = InitialEventDef {
        message_kind,
        name: event_name,
        fields: event_fields,
        response,
    };

    // `resume(param) { body }`
    let resume_kw: Ident = input.parse()?;
    if resume_kw != "resume" {
        return Err(syn::Error::new(resume_kw.span(), "expected `resume(...)`"));
    }
    let paren;
    parenthesized!(paren in input);
    let resume_param: Ident = paren.parse()?;

    let body_content;
    braced!(body_content in input);

    // Parse statements and terminal goto
    let mut statements = Vec::new();
    loop {
        if body_content.peek(Token![->]) {
            // Terminal: -> Target { fields }
            body_content.parse::<Token![->]>()?;
            let target: Ident = body_content.parse()?;

            let target_fields = if body_content.peek(syn::token::Brace) {
                let content;
                braced!(content in body_content);
                let exprs: Punctuated<FieldExpr, Token![,]> =
                    content.parse_terminated(FieldExpr::parse, Token![,])?;
                exprs.into_iter().collect()
            } else {
                Vec::new()
            };

            return Ok(InitialDef {
                name,
                fields,
                event,
                resume_param,
                resume_body: InitialResumeBody {
                    statements,
                    target,
                    target_fields,
                },
            });
        }

        // Parse let statement
        if body_content.peek(Token![let]) {
            body_content.parse::<Token![let]>()?;
            let var_name: Ident = body_content.parse()?;
            body_content.parse::<Token![=]>()?;
            let expr: Expr = body_content.parse()?;
            body_content.parse::<Token![;]>()?;
            statements.push(InitialStmt::Let { name: var_name, expr });
        } else if body_content.is_empty() {
            return Err(syn::Error::new(
                body_content.span(),
                "expected `->` terminal in initial resume body",
            ));
        } else {
            return Err(syn::Error::new(
                body_content.span(),
                "expected `let` or `->` in initial resume body",
            ));
        }
    }
}

impl Parse for FlowDef {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        // `flow PayerPay for Txn -> Terminal {`
        let _flow_kw: Ident = input.parse()?;
        let name: Ident = input.parse()?;
        input.parse::<Token![for]>()?;
        let entity: Ident = input.parse()?;
        input.parse::<Token![->]>()?;
        let done: Type = input.parse()?;

        let content;
        braced!(content in input);

        let mut config = None;
        let mut initial = None;
        let mut events = Vec::new();
        let mut wait_points = Vec::new();

        while !content.is_empty() {
            let section_kw: Ident = content.parse()?;
            match section_kw.to_string().as_str() {
                "config" => {
                    content.parse::<Token![:]>()?;
                    config = Some(content.parse()?);
                    content.parse::<Token![;]>()?;
                }
                "initial" => {
                    initial = Some(parse_initial(&content)?);
                }
                "events" => {
                    let section;
                    braced!(section in content);
                    while !section.is_empty() {
                        events.push(section.parse()?);
                    }
                }
                "wait_points" => {
                    let section;
                    braced!(section in content);
                    while !section.is_empty() {
                        wait_points.push(section.parse()?);
                    }
                }
                other => {
                    return Err(syn::Error::new(
                        section_kw.span(),
                        format!(
                            "unknown section `{other}`; expected config, initial, events, or wait_points"
                        ),
                    ));
                }
            }
        }

        Ok(FlowDef {
            name,
            entity,
            done,
            config,
            initial,
            events,
            wait_points,
        })
    }
}
