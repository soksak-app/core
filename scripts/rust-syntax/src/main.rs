//! Prints the syntax facts of Rust sources as a JSON array, for the component check (scripts/check-components.mjs) and the binding
//! audit of the Linux layer of the Rust language host library (scripts/check-host-files.mjs). The standard
//! input is a JSON array of objects {file, text}; the output holds one object for each of them, in their order: the file, and
//! either the error of syn that refused the text or these facts, each with its 1-based line:
//!   uses: each path of each use item, as its segments, with its alias, whether it ends in a glob and whether the item is public
//!     (any visibility other than the inherited one); self in a group names the path of the group, and a leading self is left out.
//!   externCrates: each extern crate item, with its crate, its alias and whether it is public.
//!   paths: each path of the code outside the use items, as its segments, with the item that holds it and whether a public type
//!     alias, constant or static holds it.
//!   methods: each method call, with its method and the item that holds it.
//!   foreignFunctions: each function of an extern block, with the symbol that it binds: the value of its link_name attribute, or
//!     its name.
//! The item that holds a fact is the function, the type of the impl block or the other item at the top of the file or of a module,
//! and <file> for a fact outside them. syn reads no tokens of a macro call, so the paths (a::b) and the method calls (.name( ) of the
//! tokens of a macro call are read from its tokens. The items that only test builds compile, under #[cfg(test)] or
//! #[cfg(all(test, ...))], have no facts.
//!
//!   cargo run -q --locked -p soksak-rust-syntax < sources.json
//!
//! With the argument --parity it prints the parity facts of the sources instead (parity.rs).

use proc_macro2::{Delimiter, Spacing, Span, TokenStream, TokenTree};
use serde_json::{Value, json};
use std::io::Read;
use syn::visit::{self, Visit};
use syn::{Attribute, ImplItem, Item, Meta, UseTree, Visibility};

mod parity;

fn line(span: Span) -> usize {
    span.start().line
}

/// Whether the tokens of a cfg attribute name test alone or as an operand of all(...).
fn names_test(tokens: TokenStream) -> bool {
    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    match trees.as_slice() {
        [TokenTree::Ident(ident)] => ident == "test",
        [TokenTree::Ident(ident), TokenTree::Group(group)] if ident == "all" => group
            .stream()
            .into_iter()
            .any(|tree| matches!(tree, TokenTree::Ident(ident) if ident == "test")),
        _ => false,
    }
}

/// Whether the attributes of an item compile it only in test builds.
fn only_in_tests(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| match &attr.meta {
        Meta::List(list) if list.path.is_ident("cfg") => names_test(list.tokens.clone()),
        _ => false,
    })
}

fn item_attrs(item: &Item) -> &[Attribute] {
    match item {
        Item::Const(item) => &item.attrs,
        Item::Enum(item) => &item.attrs,
        Item::ExternCrate(item) => &item.attrs,
        Item::Fn(item) => &item.attrs,
        Item::ForeignMod(item) => &item.attrs,
        Item::Impl(item) => &item.attrs,
        Item::Macro(item) => &item.attrs,
        Item::Mod(item) => &item.attrs,
        Item::Static(item) => &item.attrs,
        Item::Struct(item) => &item.attrs,
        Item::Trait(item) => &item.attrs,
        Item::TraitAlias(item) => &item.attrs,
        Item::Type(item) => &item.attrs,
        Item::Union(item) => &item.attrs,
        Item::Use(item) => &item.attrs,
        _ => &[],
    }
}

fn impl_item_attrs(item: &ImplItem) -> &[Attribute] {
    match item {
        ImplItem::Const(item) => &item.attrs,
        ImplItem::Fn(item) => &item.attrs,
        ImplItem::Macro(item) => &item.attrs,
        ImplItem::Type(item) => &item.attrs,
        _ => &[],
    }
}

/// The name of the item that holds the facts of an item at the top of a file or a module; a module holds none.
fn item_name(item: &Item) -> Option<String> {
    let ident = match item {
        Item::Fn(item) => &item.sig.ident,
        Item::Impl(item) => match &*item.self_ty {
            syn::Type::Path(path) => &path.path.segments.last()?.ident,
            _ => return Some("<impl>".into()),
        },
        Item::Const(item) => &item.ident,
        Item::Enum(item) => &item.ident,
        Item::Static(item) => &item.ident,
        Item::Struct(item) => &item.ident,
        Item::Trait(item) => &item.ident,
        Item::Type(item) => &item.ident,
        Item::Union(item) => &item.ident,
        Item::Mod(_) => return None,
        _ => return Some("<file>".into()),
    };
    Some(ident.to_string())
}

#[derive(Default)]
struct Facts {
    uses: Vec<Value>,
    extern_crates: Vec<Value>,
    paths: Vec<Value>,
    methods: Vec<Value>,
    foreign_functions: Vec<Value>,
    holder: String,
    depth: usize,
    in_export: bool,
}

impl Facts {
    fn path(&mut self, segments: Vec<String>, line: usize) {
        self.paths.push(json!({ "line": line, "where": self.holder, "segments": segments, "export": self.in_export }));
    }

    fn method(&mut self, name: String, line: usize) {
        self.methods
            .push(json!({ "line": line, "where": self.holder, "name": name }));
    }

    fn use_tree(&mut self, tree: &UseTree, prefix: &[String], public: bool, line: usize) {
        let entry = |path: &[String], alias: Option<String>, glob: bool| json!({ "line": line, "path": path, "alias": alias, "glob": glob, "public": public });
        match tree {
            UseTree::Path(path) => {
                let mut next = prefix.to_vec();
                // self at the start of a use path names the module of the item, whose items a path names without it.
                if !(prefix.is_empty() && path.ident == "self") {
                    next.push(path.ident.to_string());
                }
                self.use_tree(&path.tree, &next, public, line);
            }
            UseTree::Name(name) => {
                let mut path = prefix.to_vec();
                if name.ident != "self" {
                    path.push(name.ident.to_string());
                }
                self.uses.push(entry(&path, None, false));
            }
            UseTree::Rename(rename) => {
                let mut path = prefix.to_vec();
                if rename.ident != "self" {
                    path.push(rename.ident.to_string());
                }
                self.uses
                    .push(entry(&path, Some(rename.rename.to_string()), false));
            }
            UseTree::Glob(_) => self.uses.push(entry(prefix, None, true)),
            UseTree::Group(group) => {
                for tree in &group.items {
                    self.use_tree(tree, prefix, public, line);
                }
            }
        }
    }

    /// The paths and the method calls of the tokens of a macro call, which syn does not read as code.
    fn tokens(&mut self, tokens: TokenStream) {
        let trees: Vec<TokenTree> = tokens.into_iter().collect();
        let colons = |index: usize| {
            matches!((trees.get(index), trees.get(index + 1)),
                (Some(TokenTree::Punct(a)), Some(TokenTree::Punct(b)))
                    if a.as_char() == ':' && a.spacing() == Spacing::Joint && b.as_char() == ':')
        };
        let mut index = 0;
        while index < trees.len() {
            match &trees[index] {
                TokenTree::Group(group) => {
                    self.tokens(group.stream());
                    index += 1;
                }
                TokenTree::Punct(dot) if dot.as_char() == '.' => {
                    if let (Some(TokenTree::Ident(name)), Some(TokenTree::Group(group))) =
                        (trees.get(index + 1), trees.get(index + 2))
                        && group.delimiter() == Delimiter::Parenthesis
                    {
                        self.method(name.to_string(), line(name.span()));
                    }
                    index += 1;
                }
                TokenTree::Ident(first) => {
                    let mut segments = vec![first.to_string()];
                    let mut next = index + 1;
                    while colons(next) {
                        let Some(TokenTree::Ident(segment)) = trees.get(next + 2) else {
                            break;
                        };
                        segments.push(segment.to_string());
                        next += 3;
                    }
                    if segments.len() > 1 {
                        self.path(segments, line(first.span()));
                    }
                    index = next;
                }
                _ => index += 1,
            }
        }
    }
}

impl<'ast> Visit<'ast> for Facts {
    fn visit_item(&mut self, item: &'ast Item) {
        if only_in_tests(item_attrs(item)) {
            return;
        }
        let holder = self.holder.clone();
        let in_export = self.in_export;
        let module = matches!(item, Item::Mod(_));
        if self.depth == 0
            && let Some(name) = item_name(item)
        {
            self.holder = name;
        }
        let public_value = match item {
            Item::Type(item) => !matches!(item.vis, Visibility::Inherited),
            Item::Const(item) => !matches!(item.vis, Visibility::Inherited),
            Item::Static(item) => !matches!(item.vis, Visibility::Inherited),
            _ => false,
        };
        self.in_export = in_export || public_value;
        if !module {
            self.depth += 1;
        }
        visit::visit_item(self, item);
        if !module {
            self.depth -= 1;
        }
        self.in_export = in_export;
        self.holder = holder;
    }

    fn visit_impl_item(&mut self, item: &'ast ImplItem) {
        if !only_in_tests(impl_item_attrs(item)) {
            visit::visit_impl_item(self, item);
        }
    }

    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        let public = !matches!(item.vis, Visibility::Inherited);
        self.use_tree(&item.tree, &[], public, line(item.use_token.span));
    }

    fn visit_item_extern_crate(&mut self, item: &'ast syn::ItemExternCrate) {
        self.extern_crates.push(json!({
            "line": line(item.extern_token.span),
            "name": item.ident.to_string(),
            "alias": item.rename.as_ref().map(|(_, alias)| alias.to_string()),
            "public": !matches!(item.vis, Visibility::Inherited),
        }));
    }

    fn visit_item_foreign_mod(&mut self, block: &'ast syn::ItemForeignMod) {
        for item in &block.items {
            let syn::ForeignItem::Fn(function) = item else {
                continue;
            };
            if only_in_tests(&function.attrs) {
                continue;
            }
            let link_name = function.attrs.iter().find_map(|attr| match &attr.meta {
                Meta::NameValue(pair) if pair.path.is_ident("link_name") => match &pair.value {
                    syn::Expr::Lit(syn::ExprLit {
                        lit: syn::Lit::Str(text),
                        ..
                    }) => Some(text.value()),
                    _ => None,
                },
                _ => None,
            });
            self.foreign_functions.push(json!({
                "line": line(function.sig.ident.span()),
                "name": function.sig.ident.to_string(),
                "symbol": link_name.unwrap_or_else(|| function.sig.ident.to_string()),
            }));
        }
        visit::visit_item_foreign_mod(self, block);
    }

    fn visit_path(&mut self, path: &'ast syn::Path) {
        let segments: Vec<String> = path
            .segments
            .iter()
            .map(|segment| segment.ident.to_string())
            .collect();
        if let Some(first) = path.segments.first() {
            self.path(segments, line(first.ident.span()));
        }
        visit::visit_path(self, path);
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        self.method(call.method.to_string(), line(call.method.span()));
        visit::visit_expr_method_call(self, call);
    }

    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        visit::visit_macro(self, mac);
        self.tokens(mac.tokens.clone());
    }
}

fn facts(file: &str, text: &str) -> Value {
    let syntax = match syn::parse_file(text) {
        Ok(syntax) => syntax,
        Err(error) => {
            let start = error.span().start();
            return json!({ "file": file, "error": format!("{}:{}: {error}", start.line, start.column + 1) });
        }
    };
    let mut facts = Facts {
        holder: "<file>".into(),
        ..Facts::default()
    };
    facts.visit_file(&syntax);
    json!({
        "file": file,
        "uses": facts.uses,
        "externCrates": facts.extern_crates,
        "paths": facts.paths,
        "methods": facts.methods,
        "foreignFunctions": facts.foreign_functions,
    })
}

fn main() {
    let mut input = String::new();
    if let Err(error) = std::io::stdin().read_to_string(&mut input) {
        eprintln!("rust-syntax: the standard input is not text: {error}");
        std::process::exit(1);
    }
    let sources: Vec<Value> = match serde_json::from_str(&input) {
        Ok(Value::Array(sources)) => sources,
        Ok(other) => {
            eprintln!("rust-syntax: the standard input is no array of sources but {other}");
            std::process::exit(1);
        }
        Err(error) => {
            eprintln!("rust-syntax: the standard input is no JSON: {error}");
            std::process::exit(1);
        }
    };
    let parity = std::env::args().skip(1).any(|argument| argument == "--parity");
    let mut output = Vec::new();
    for source in &sources {
        if parity {
            match parity::facts(source) {
                Ok(facts) => output.push(facts),
                Err(error) => {
                    eprintln!("rust-syntax: {error}");
                    std::process::exit(1);
                }
            }
            continue;
        }
        let (Some(file), Some(text)) = (source["file"].as_str(), source["text"].as_str()) else {
            eprintln!("rust-syntax: a source of the standard input has no file and text: {source}");
            std::process::exit(1);
        };
        output.push(facts(file, text));
    }
    println!("{}", Value::Array(output));
}
