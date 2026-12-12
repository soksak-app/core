//! The parity facts of Rust sources (`--parity`), for the parity check (scripts/check-parity.mjs,
//! docs/spec/host-parity.md#parity-facts). The standard input is a JSON array of objects {file, text, router, test}; the output holds
//! one object for each of them, in their order: the file, and either the error of syn that refused the text or these facts, read
//! from the syntax tree by the rules that scripts/parity/facts-js.mjs states for JavaScript and scripts/parity-go.go for Go:
//!   routed, refused: in a router file, the string patterns of the arms of a match command in the function route; an arm whose body
//!     names Route::Refused refuses its calls, and an arm with a guard names no call.
//!   hostEvents: in a function of the parameters name: &str and payload: &Value, the string patterns of the arms of a match name.
//!   sidecarEvents: the strings of a pattern bound to event (event @ ...), the strings that == or != compares with event, and the
//!     string patterns of the arms of a match event.
//!   requests: the dotted strings that == or != compares with method or a field .method, or that a match of them (also through
//!     .as_str()) has as patterns.
//!   members: the string index of manifest[...] and the string argument of manifest.get(...), and exposes.<name> for the string
//!     index or the string argument of .get(...) of a value named exposes (a path or a field).
//!   listeners: each function or method that calls a pointer or key listener method of GPUI and builds no binder element
//!     (Bound::new, Bound::absent or a method bound), with its line; closures belong to the function that holds them.
//!   drawing: each element-builder chain that sets a look, with the function that holds it and the line of its root. A chain is a
//!     call of an element builder of GPUI (div, svg, img, canvas, anchored, deferred, list, uniform_list) with the methods chained
//!     on it, the methods chained on a variable of the function that holds it (let, or an assignment), and the chains on the
//!     parameter of a closure argument of one of them (when, when_some, map, ...). It draws when one of those methods is a drawing
//!     setter of scripts/parity/drawing-setters.json or its root is img, which draws a source; a chain of placement methods only
//!     draws nothing. A builder in an argument of a chain is a chain of its own. A local `list` data reader such as
//!     `crate::declarations::list` is no builder; `gpui_kit::list` is the list element builder.
//!   strings: in a test file, every string literal; contracts: in a test file, the ids of each comment // contract: <id>, ....
//! Outside a test file the items that only test builds compile, under #[cfg(test)] or #[cfg(all(test, ...))], have no facts.

use proc_macro2::Span;
use regex::Regex;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use syn::visit::{self, Visit};
use syn::{BinOp, Expr, Lit, Pat};

const LISTENERS: &[&str] = &[
    "on_click",
    "on_mouse_down",
    "on_mouse_up",
    "on_mouse_move",
    "on_mouse_down_out",
    "on_mouse_up_out",
    "on_any_mouse_down",
    "on_scroll_wheel",
    "on_key_down",
    "on_key_up",
    "on_action",
    "on_hover",
    "on_drag",
    "on_drag_move",
    "on_drop",
    "on_modifiers_changed",
    "capture_any_mouse_down",
    "capture_key_down",
];

const BUILDERS: &[&str] = &[
    "div",
    "svg",
    "img",
    "canvas",
    "anchored",
    "deferred",
    "list",
    "uniform_list",
];

/// The drawing setters of a chain and the builders that draw by themselves, from scripts/parity/drawing-setters.json.
static DRAWING: LazyLock<(Regex, Vec<String>)> = LazyLock::new(|| {
    let file: Value = serde_json::from_str(include_str!("../../parity/drawing-setters.json"))
        .expect("scripts/parity/drawing-setters.json is JSON");
    let strings = |value: &Value| -> Vec<String> {
        value
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(String::from)
                    .collect()
            })
            .unwrap_or_default()
    };
    let mut names = vec![
        file["setters"]["rs"]
            .as_str()
            .expect("setters.rs")
            .to_string(),
    ];
    names.extend(strings(&file["parity"]["rs"]["methods"]));
    let setters = Regex::new(&format!("^(?:{})$", names.join("|")))
        .expect("the drawing setters are a pattern");
    (setters, strings(&file["parity"]["rs"]["roots"]))
});

/// One element-builder chain: the function that holds it, the builder, the line of the root call and whether it draws.
struct Chain {
    holder: String,
    call: String,
    line: usize,
    draws: bool,
}

/// The parts of a method chain walked down its receivers: the root builder call, or the variable that it starts from, and the
/// method calls of the chain from the outermost in.
struct ChainParts<'ast> {
    root: Option<&'ast syn::ExprCall>,
    start: Option<String>,
    links: Vec<&'ast syn::ExprMethodCall>,
}

/// Whether a `list` path resolves to gpui_kit's element builder rather than the local data reader.
fn is_element_builder(path: &syn::Path) -> bool {
    let Some(last) = path.segments.last() else {
        return false;
    };
    let segments: Vec<_> = path
        .segments
        .iter()
        .map(|segment| segment.ident.to_string())
        .collect();
    if last.ident == "list" {
        return segments == ["gpui_kit", "list"];
    }
    let last = last.ident.to_string();
    BUILDERS.contains(&last.as_str())
        && (segments.len() == 1 || (segments.len() == 2 && segments[0] == "gpui_kit"))
}

fn line(span: Span) -> usize {
    span.start().line
}

/// The value of a string literal expression.
fn string_of(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Lit(syn::ExprLit {
            lit: Lit::Str(text),
            ..
        }) => Some(text.value()),
        Expr::Paren(inner) => string_of(&inner.expr),
        Expr::Group(inner) => string_of(&inner.expr),
        _ => None,
    }
}

/// The strings of a pattern of string literals, alone or joined by |, or None for another pattern.
fn pattern_strings(pat: &Pat) -> Option<Vec<String>> {
    match pat {
        Pat::Lit(syn::ExprLit {
            lit: Lit::Str(text),
            ..
        }) => Some(vec![text.value()]),
        Pat::Or(or) => {
            let mut found = Vec::new();
            for case in &or.cases {
                found.extend(pattern_strings(case)?);
            }
            Some(found)
        }
        Pat::Paren(inner) => pattern_strings(&inner.pat),
        _ => None,
    }
}

/// Whether an expression is the single-segment path name.
fn is_path(expr: &Expr, name: &str) -> bool {
    match expr {
        Expr::Path(path) => path.qself.is_none() && path.path.is_ident(name),
        Expr::Paren(inner) => is_path(&inner.expr, name),
        Expr::Reference(reference) => is_path(&reference.expr, name),
        _ => false,
    }
}

/// Whether an expression is the path exposes or a field .exposes, also through a reference or parentheses.
fn is_exposes(expr: &Expr) -> bool {
    match expr {
        Expr::Field(field) => {
            matches!(&field.member, syn::Member::Named(ident) if ident == "exposes")
        }
        Expr::Paren(inner) => is_exposes(&inner.expr),
        Expr::Reference(reference) => is_exposes(&reference.expr),
        _ => is_path(expr, "exposes"),
    }
}

/// Whether an expression is the path method or a field .method, also through .as_str().
fn is_method(expr: &Expr) -> bool {
    match expr {
        Expr::Field(field) => {
            matches!(&field.member, syn::Member::Named(ident) if ident == "method")
        }
        Expr::MethodCall(call) if call.method == "as_str" && call.args.is_empty() => {
            is_method(&call.receiver)
        }
        Expr::Paren(inner) => is_method(&inner.expr),
        Expr::Reference(reference) => is_method(&reference.expr),
        _ => is_path(expr, "method"),
    }
}

fn dotted(value: &str) -> bool {
    let parts: Vec<&str> = value.split('.').collect();
    parts.len() > 1
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase()))
}

/// Whether an expression names the path Route::Refused.
struct NamesRefused(bool);

impl<'ast> Visit<'ast> for NamesRefused {
    fn visit_path(&mut self, path: &'ast syn::Path) {
        let segments: Vec<String> = path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect();
        if segments.ends_with(&["Route".to_string(), "Refused".to_string()]) {
            self.0 = true;
        }
        visit::visit_path(self, path);
    }
}

struct Function {
    id: String,
    line: usize,
    listens: bool,
    bound: bool,
}

#[derive(Default)]
struct Facts {
    router: bool,
    test: bool,
    owner: Option<String>,
    functions: Vec<Function>,
    in_route: bool,
    handles_name: bool,
    routed: Vec<String>,
    refused: Vec<String>,
    host_events: Vec<String>,
    sidecar_events: Vec<String>,
    requests: Vec<String>,
    members: Vec<String>,
    listeners: Vec<Value>,
    chains: Vec<Chain>,
    // The chain that each variable of the function holds, and the calls that a chain already holds.
    held: HashMap<String, usize>,
    linked: HashSet<usize>,
    strings: Vec<String>,
}

impl Facts {
    /// Whether a builder path is an element builder of GPUI in the current function.
    fn is_builder(&self, path: &syn::Path) -> bool {
        is_element_builder(path)
            && !(path
                .segments
                .last()
                .is_some_and(|segment| segment.ident == "list")
                && self
                    .functions
                    .last()
                    .is_some_and(|function| function.id == "declarations::list"))
    }

    /// The root builder call of an expression, through parentheses, groups and references.
    fn root_call<'ast>(&self, expr: &'ast Expr) -> Option<&'ast syn::ExprCall> {
        match expr {
            Expr::Call(call) => match &*call.func {
                Expr::Path(path) if path.qself.is_none() && self.is_builder(&path.path) => {
                    Some(call)
                }
                _ => None,
            },
            Expr::Paren(inner) => self.root_call(&inner.expr),
            Expr::Group(inner) => self.root_call(&inner.expr),
            _ => None,
        }
    }

    /// The parts of the chain whose outermost method call is first, or of the expression expr when first is None.
    fn parts<'ast>(
        &self,
        first: Option<&'ast syn::ExprMethodCall>,
        mut expr: &'ast Expr,
    ) -> ChainParts<'ast> {
        let mut links = Vec::new();
        if let Some(first) = first {
            links.push(first);
            expr = &first.receiver;
        }
        loop {
            match expr {
                Expr::MethodCall(call) => {
                    links.push(call);
                    expr = &call.receiver;
                }
                Expr::Paren(inner) => expr = &inner.expr,
                Expr::Group(inner) => expr = &inner.expr,
                Expr::Path(path) if path.qself.is_none() && path.path.segments.len() == 1 => {
                    let start = path.path.segments[0].ident.to_string();
                    return ChainParts {
                        root: None,
                        start: Some(start),
                        links,
                    };
                }
                _ => {
                    return ChainParts {
                        root: self.root_call(expr),
                        start: None,
                        links,
                    };
                }
            }
        }
    }

    /// Reads the chain of an expression that no outer chain holds: it records a chain of a root builder, or joins the methods to
    /// the chain of the variable that it starts from, and gives the parameters of its closure arguments that chain. Returns the
    /// index of the chain.
    fn chain<'ast>(&mut self, parts: ChainParts<'ast>) -> Option<usize> {
        let key = match (parts.links.first(), parts.root) {
            (Some(first), _) => std::ptr::from_ref(*first) as usize,
            (None, Some(root)) => std::ptr::from_ref(root) as usize,
            (None, None) => return None,
        };
        if self.linked.contains(&key) {
            return None;
        }
        let index = match (parts.root, &parts.start) {
            (Some(root), _) => {
                let Expr::Path(path) = &*root.func else {
                    return None;
                };
                let last = path
                    .path
                    .segments
                    .last()
                    .expect("a path has a last segment");
                let call = last.ident.to_string();
                self.linked.insert(std::ptr::from_ref(root) as usize);
                self.chains.push(Chain {
                    holder: self.holder(),
                    draws: DRAWING.1.contains(&call),
                    call,
                    line: line(last.ident.span()),
                });
                self.chains.len() - 1
            }
            (None, Some(start)) if !parts.links.is_empty() => *self.held.get(start)?,
            _ => return None,
        };
        for link in &parts.links {
            self.linked.insert(std::ptr::from_ref(*link) as usize);
            if DRAWING.0.is_match(&link.method.to_string()) {
                self.chains[index].draws = true;
            }
            for arg in &link.args {
                if let Expr::Closure(closure) = arg {
                    for input in &closure.inputs {
                        if let Pat::Ident(ident) = input {
                            self.held.insert(ident.ident.to_string(), index);
                        }
                    }
                }
            }
        }
        Some(index)
    }

    fn holder(&self) -> String {
        self.functions
            .last()
            .map_or_else(|| "<file>".to_string(), |function| function.id.clone())
    }

    /// Runs body inside the function name at line, whose parameters are inputs.
    fn function(
        &mut self,
        name: String,
        at: usize,
        inputs: &syn::punctuated::Punctuated<syn::FnArg, syn::token::Comma>,
        body: impl FnOnce(&mut Self),
    ) {
        let id = match &self.owner {
            Some(owner) => format!("{owner}::{name}"),
            None => name.clone(),
        };
        let takes = |wanted: &str| {
            inputs.iter().any(|input| match input {
                syn::FnArg::Typed(typed) => {
                    matches!(&*typed.pat, Pat::Ident(ident) if ident.ident == wanted)
                }
                syn::FnArg::Receiver(_) => false,
            })
        };
        // An event handler takes the name of the event and its payload, as (name string, data []any) of the Go reader.
        let parameter = |wanted: &str, ty: &str| {
            inputs.iter().any(|input| match input {
                syn::FnArg::Typed(typed) => {
                    matches!(&*typed.pat, Pat::Ident(ident) if ident.ident == wanted)
                        && matches!(&*typed.ty, syn::Type::Reference(reference) if matches!(&*reference.elem, syn::Type::Path(path) if path.path.is_ident(ty)))
                }
                syn::FnArg::Receiver(_) => false,
            })
        };
        let name_str = parameter("name", "str") && parameter("payload", "Value");
        let (in_route, handles_name) = (self.in_route, self.handles_name);
        let held = std::mem::take(&mut self.held);
        self.in_route = self.router && name == "route" && takes("command");
        self.handles_name = name_str;
        self.functions.push(Function {
            id,
            line: at,
            listens: false,
            bound: false,
        });
        body(self);
        let function = self
            .functions
            .pop()
            .expect("the function that this call pushed");
        if function.listens && !function.bound {
            self.listeners
                .push(json!({ "where": function.id, "call": "listener", "line": function.line }));
        }
        self.in_route = in_route;
        self.handles_name = handles_name;
        self.held = held;
    }
}

fn only_in_tests(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| match &attr.meta {
        syn::Meta::List(list) if list.path.is_ident("cfg") => {
            crate::names_test(list.tokens.clone())
        }
        _ => false,
    })
}

impl<'ast> Visit<'ast> for Facts {
    fn visit_item(&mut self, item: &'ast syn::Item) {
        if !self.test && only_in_tests(crate::item_attrs(item)) {
            return;
        }
        visit::visit_item(self, item);
    }

    fn visit_impl_item(&mut self, item: &'ast syn::ImplItem) {
        if !self.test && only_in_tests(crate::impl_item_attrs(item)) {
            return;
        }
        visit::visit_impl_item(self, item);
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        let owner = self.owner.take();
        self.owner = Some(match &*item.self_ty {
            syn::Type::Path(path) => path
                .path
                .segments
                .last()
                .map_or_else(|| "<impl>".to_string(), |segment| segment.ident.to_string()),
            _ => "<impl>".to_string(),
        });
        visit::visit_item_impl(self, item);
        self.owner = owner;
    }

    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        let owner = self.owner.take();
        self.function(
            item.sig.ident.to_string(),
            line(item.sig.ident.span()),
            &item.sig.inputs,
            |facts| {
                visit::visit_item_fn(facts, item);
            },
        );
        self.owner = owner;
    }

    fn visit_impl_item_fn(&mut self, item: &'ast syn::ImplItemFn) {
        self.function(
            item.sig.ident.to_string(),
            line(item.sig.ident.span()),
            &item.sig.inputs,
            |facts| {
                visit::visit_impl_item_fn(facts, item);
            },
        );
    }

    fn visit_expr_match(&mut self, matched: &'ast syn::ExprMatch) {
        for arm in &matched.arms {
            if arm.guard.is_some() {
                continue;
            }
            let Some(names) = pattern_strings(&arm.pat) else {
                continue;
            };
            if self.in_route && is_path(&matched.expr, "command") {
                let mut refused = NamesRefused(false);
                refused.visit_expr(&arm.body);
                if refused.0 {
                    self.refused.extend(names.iter().cloned());
                } else {
                    self.routed.extend(names.iter().cloned());
                }
            }
            if self.handles_name && is_path(&matched.expr, "name") {
                self.host_events.extend(names.iter().cloned());
            }
            if is_path(&matched.expr, "event") {
                self.sidecar_events.extend(names.iter().cloned());
            }
            if is_method(&matched.expr) {
                self.requests
                    .extend(names.iter().filter(|name| dotted(name)).cloned());
            }
        }
        visit::visit_expr_match(self, matched);
    }

    fn visit_pat_ident(&mut self, pat: &'ast syn::PatIdent) {
        if pat.ident == "event"
            && let Some((_, sub)) = &pat.subpat
        {
            let mut inner: &Pat = sub;
            while let Pat::Paren(paren) = inner {
                inner = &paren.pat;
            }
            if let Some(names) = pattern_strings(inner) {
                self.sidecar_events.extend(names);
            }
        }
        visit::visit_pat_ident(self, pat);
    }

    fn visit_expr_binary(&mut self, binary: &'ast syn::ExprBinary) {
        if matches!(binary.op, BinOp::Eq(_) | BinOp::Ne(_)) {
            for (side, other) in [
                (&*binary.left, &*binary.right),
                (&*binary.right, &*binary.left),
            ] {
                let Some(value) = string_of(other) else {
                    continue;
                };
                if is_path(side, "event") {
                    self.sidecar_events.push(value.clone());
                }
                if is_method(side) && dotted(&value) {
                    self.requests.push(value);
                }
            }
        }
        visit::visit_expr_binary(self, binary);
    }

    fn visit_expr_index(&mut self, index: &'ast syn::ExprIndex) {
        if is_path(&index.expr, "manifest")
            && let Some(member) = string_of(&index.index)
        {
            self.members.push(member);
        }
        if is_exposes(&index.expr)
            && let Some(member) = string_of(&index.index)
        {
            self.members.push(format!("exposes.{member}"));
        }
        visit::visit_expr_index(self, index);
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        if let Some(init) = &local.init {
            let mut pat = &local.pat;
            if let Pat::Type(typed) = pat {
                pat = &typed.pat;
            }
            let parts = self.parts(None, &init.expr);
            match (self.chain(parts), pat) {
                (Some(index), Pat::Ident(ident)) => {
                    self.held.insert(ident.ident.to_string(), index);
                }
                (None, Pat::Ident(ident)) => {
                    self.held.remove(&ident.ident.to_string());
                }
                _ => {}
            }
        }
        visit::visit_local(self, local);
    }

    fn visit_expr_assign(&mut self, assign: &'ast syn::ExprAssign) {
        if let Expr::Path(path) = &*assign.left
            && path.qself.is_none()
            && let Some(name) = path.path.get_ident()
            && let Some(index) = self.chain(self.parts(None, &assign.right))
        {
            self.held.insert(name.to_string(), index);
        }
        visit::visit_expr_assign(self, assign);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        self.chain(self.parts(Some(call), &call.receiver));
        let method = call.method.to_string();
        if method == "get"
            && is_path(&call.receiver, "manifest")
            && let Some(member) = call.args.first().and_then(string_of)
        {
            self.members.push(member);
        }
        if method == "get"
            && is_exposes(&call.receiver)
            && let Some(member) = call.args.first().and_then(string_of)
        {
            self.members.push(format!("exposes.{member}"));
        }
        if let Some(function) = self.functions.last_mut() {
            if LISTENERS.contains(&method.as_str()) {
                function.listens = true;
            }
            if method == "bound" {
                function.bound = true;
            }
        }
        visit::visit_expr_method_call(self, call);
    }

    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        if let Expr::Path(path) = &*call.func
            && path.qself.is_none()
        {
            let segments: Vec<String> = path
                .path
                .segments
                .iter()
                .map(|segment| segment.ident.to_string())
                .collect();
            // A builder that no chain holds is a chain of no method.
            if self.is_builder(&path.path) {
                self.chain(ChainParts {
                    root: Some(call),
                    start: None,
                    links: Vec::new(),
                });
            }
            if segments.len() >= 2
                && segments[segments.len() - 2] == "Bound"
                && matches!(segments[segments.len() - 1].as_str(), "new" | "absent")
                && let Some(function) = self.functions.last_mut()
            {
                function.bound = true;
            }
        }
        visit::visit_expr_call(self, call);
    }

    fn visit_lit_str(&mut self, text: &'ast syn::LitStr) {
        if self.test {
            self.strings.push(text.value());
        }
        visit::visit_lit_str(self, text);
    }
}

/// The ids of the comments // contract: <id>, ... of a text, which syn does not read.
fn contracts(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| line.trim_start().strip_prefix("//").map(str::trim_start))
        .filter_map(|comment| comment.strip_prefix("contract:"))
        .flat_map(|ids| {
            ids.split(',')
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .map(String::from)
                .collect::<Vec<_>>()
        })
        .collect()
}

pub fn facts(source: &Value) -> Result<Value, String> {
    let (Some(file), Some(text)) = (source["file"].as_str(), source["text"].as_str()) else {
        return Err(format!(
            "a source of the standard input has no file and text: {source}"
        ));
    };
    let test = source["test"].as_bool().unwrap_or(false);
    let syntax = match syn::parse_file(text) {
        Ok(syntax) => syntax,
        Err(error) => {
            let start = error.span().start();
            return Ok(
                json!({ "file": file, "error": format!("{}:{}: {error}", start.line, start.column + 1) }),
            );
        }
    };
    let mut facts = Facts {
        router: source["router"].as_bool().unwrap_or(false),
        test,
        ..Facts::default()
    };
    facts.visit_file(&syntax);
    Ok(json!({
        "file": file,
        "routed": facts.routed,
        "refused": facts.refused,
        "hostEvents": facts.host_events,
        "sidecarEvents": facts.sidecar_events,
        "requests": facts.requests,
        "members": facts.members,
        "listeners": facts.listeners,
        "drawing": facts
            .chains
            .iter()
            .filter(|chain| chain.draws)
            .map(|chain| json!({ "where": chain.holder, "call": chain.call, "line": chain.line }))
            .collect::<Vec<_>>(),
        "strings": facts.strings,
        "contracts": if test { contracts(text) } else { Vec::new() },
    }))
}
