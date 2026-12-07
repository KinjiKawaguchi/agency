//! Prints, for each Rust file named on the command line, where the items written inside a function body are (a function, an `impl`, a
//! `macro_rules!`, a `const`, ...) and what an attribute naming `mutants` is on, as the parser cargo-mutants reads the source with sees them. scripts/ci/mutants_unjudged.py asks it,
//! because a function body's mutant spans the items inside it while cargo-mutants makes none of a nested function under `mutants::skip` or of
//! the body of a `macro_rules!`.
//!
//! rust-items <file.rs>...
//!
//! stdout is one JSON object: each file name maps to `{"nested": [...], "marked": [...], "tests": [...], "declarations": [...], "imports": [...]}`.
//!
//! A sixth part, `imports`, lists in the same form the part of `declarations` that is a `use` or a `mod name;`: a name brought in, nothing written. The
//! lines of a multi-line `use` are in it from its first to its last. mutants_unjudged.py reads it to tell an added `use` or `mod` line from the other
//! pure syntax, which it takes in a file that removes a line.
//!
//! `nested` lists the items written inside a function body as `{"kind": "fn" | "item", "start": [line, column], "end": [line, column]}`.
//! `marked` lists, as `{"start": [line, column], "end": [line, column]}`, every attribute that cargo-mutants reads as an exclusion
//! (`#[cfg(test)]` and an attribute whose path ends with `test`, copied below, and `mutants::skip` or a `cfg_attr` that holds it, which is
//! covered by the next part) or that names `mutants` anywhere, and the node it belongs to, be it an item, a statement or an expression:
//! cargo-mutants makes no mutant of what such an attribute is on, whichever kind of node that is, so no added line inside one is judged.
//!
//! `tests` lists, in the same form, the test attributes (`#[cfg(test)]`, `#[test]`, a path that ends with `test`) that sit directly on an item or
//! on the whole file (`#![cfg(test)]`), and that item: code compiled for tests only, which no mutant can be made of and which holds no decision of
//! the program. A test attribute anywhere else (on a statement, an expression, a field, a generic parameter, ...) is in `marked` and not here: the
//! span of the nearest node around such an attribute may be wider than what it is on, and a line must not pass as test code because of that.
//!
//! `declarations` lists, in the same form, the code that is pure syntax and holds nothing a test could be asked about (declarations.rs says which,
//! and which it leaves out): a `use` with no `as` and no `*`, a field or a variant that is a name and a type, the header of an item that has no
//! attribute, no `where` clause and no default parameter, and every closing brace. cargo-mutants makes no mutant of these. An attribute line, a
//! discriminant, an `unsafe impl` and anything else that can change what the program does is not listed, so that it is named for a reviewer.
//!
//! A span is the one cargo-mutants gives a function (attributes included): lines count from 1 by `\n` alone, columns from 1 and the end
//! column is the one after the last character. A file that does not parse ends the run with exit 1 and a line on stderr.
mod declarations;

use std::collections::HashSet;
use std::process::ExitCode;
use std::{env, fs};

use proc_macro2::{Span, TokenStream, TokenTree};
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

#[derive(Default)]
struct Walk {
    block_depth: usize,
    nested: Vec<String>,
    marked: Vec<String>,
    tests: Vec<String>,
    declarations: Vec<String>,
    imports: Vec<String>,
    /// Where the attributes are that sit directly on an item or on the file (line, column of their start): the only ones whose owner is known to be
    /// exactly what the attribute is on.
    on_item: HashSet<(usize, usize)>,
    /// The spans of the nodes being visited that can carry an attribute, the innermost last.
    owners: Vec<Span>,
    /// The line after the last one of the file, for an attribute that belongs to the whole file.
    file_end: usize,
}

fn range_json(start: proc_macro2::LineColumn, end: proc_macro2::LineColumn) -> String {
    format!(
        r#"{{"start":[{},{}],"end":[{},{}]}}"#,
        start.line,
        start.column + 1,
        end.line,
        end.column + 1
    )
}

fn span_json(span: Span) -> String {
    let (start, end) = (span.start(), span.end());
    format!(
        r#""start":[{},{}],"end":[{},{}]"#,
        start.line,
        start.column + 1,
        end.line,
        end.column + 1
    )
}

fn tokens_name_mutants(tokens: TokenStream) -> bool {
    tokens.into_iter().any(|token| match token {
        TokenTree::Ident(ident) => ident == "mutants",
        TokenTree::Group(group) => tokens_name_mutants(group.stream()),
        _ => false,
    })
}

fn path_names_mutants(path: &syn::Path) -> bool {
    path.segments
        .iter()
        .any(|segment| segment.ident == "mutants")
}

fn path_is(path: &syn::Path, idents: &[&str]) -> bool {
    path.segments
        .iter()
        .map(|segment| &segment.ident)
        .eq(idents.iter())
}

fn path_ends_with(path: &syn::Path, ident: &str) -> bool {
    path.segments
        .last()
        .is_some_and(|segment| segment.ident == ident)
}

// The predicates below are copied from cargo-mutants 27.1.0, src/visit.rs (`attrs_excluded`, line 862, which holds `attr_is_cfg_test` 875,
// `attr_is_test` 899 and `attr_is_mutants_skip` 921, and the helpers `path_is` 903 and `path_ends_with` 914). A node whose attributes satisfy
// one of them gets no mutant, and nothing inside it, whatever kind of node it is. scripts/test/test_mutants_unjudged.py fails when the pinned version of
// cargo-mutants changes, until these are read again.

/// `#[cfg(test)]`: the `cfg` list holds `test` at its top level (`cfg(any(test, ..))` fails the parse there, and is not an exclusion).
fn attr_is_cfg_test(attribute: &syn::Attribute) -> bool {
    if !path_is(attribute.path(), &["cfg"]) {
        return false;
    }
    let mut contains_test = false;
    let parsed = attribute.parse_nested_meta(|meta| {
        if meta.path.is_ident("test") {
            contains_test = true;
        }
        Ok(())
    });
    parsed.is_ok() && contains_test
}

/// An attribute whose path ends with `test`: `#[test]`, `#[tokio::test]`, `#[rustfmt::test]`.
fn attr_is_test(attribute: &syn::Attribute) -> bool {
    path_ends_with(attribute.path(), "test")
}

/// The first two predicates of `attrs_excluded`. Its third, `attr_is_mutants_skip` (921: the path `mutants::skip`, or a `cfg_attr` that holds
/// it), is held by `names_mutants` below, which takes any attribute with the identifier `mutants` in it.
fn is_excluded_by_cargo_mutants(attribute: &syn::Attribute) -> bool {
    attr_is_cfg_test(attribute) || attr_is_test(attribute)
}

/// An attribute that names `mutants` anywhere: `mutants::skip`, `cfg_attr(miri, mutants::skip)`, however spelled. Wider than what cargo-mutants
/// reads, which is the safe side.
fn names_mutants(attribute: &syn::Attribute) -> bool {
    match &attribute.meta {
        syn::Meta::Path(path) => path_names_mutants(path),
        syn::Meta::NameValue(pair) => path_names_mutants(&pair.path),
        syn::Meta::List(list) => {
            path_names_mutants(&list.path) || tokens_name_mutants(list.tokens.clone())
        }
    }
}

impl Walk {
    fn record_nested(&mut self, kind: &str, span: Span) {
        if self.block_depth > 0 {
            self.nested
                .push(format!(r#"{{"kind":"{kind}",{}}}"#, span_json(span)));
        }
    }

    fn record_marked(&mut self, span: Span) {
        self.marked.push(format!("{{{}}}", span_json(span)));
    }

    fn declare(&mut self, ranges: Vec<declarations::Range>) {
        for (start, end) in ranges {
            self.declarations.push(range_json(start, end));
        }
    }

    /// A declaration that only brings a name in (`use`, `mod name;`): it is a declaration, and it is also in `imports`.
    fn declare_import(&mut self, ranges: Vec<declarations::Range>) {
        for (start, end) in &ranges {
            self.imports.push(range_json(*start, *end));
        }
        self.declare(ranges);
    }

    fn record_whole_file(&mut self) {
        self.marked.push(self.whole_file());
    }

    fn whole_file(&self) -> String {
        format!(r#"{{"start":[1,1],"end":[{},1]}}"#, self.file_end)
    }

    fn remember_on_item(&mut self, attributes: &[syn::Attribute]) {
        for attribute in attributes {
            let start = attribute.span().start();
            self.on_item.insert((start.line, start.column));
        }
    }

    /// A test attribute on an item (or on the file) and what it is on: test code.
    fn record_test(&mut self, attribute: Span) {
        self.tests.push(format!("{{{}}}", span_json(attribute)));
        match self.owners.last().copied() {
            Some(owner) => self.tests.push(format!("{{{}}}", span_json(owner))),
            None => self.tests.push(self.whole_file()),
        }
    }
}

/// The attributes of an item, as written on it. A kind of item this does not know is answered with none, so that a test attribute on it is not
/// taken for test code (`marked`, the safe side).
fn item_attributes(item: &syn::Item) -> &[syn::Attribute] {
    match item {
        syn::Item::Const(item) => &item.attrs,
        syn::Item::Enum(item) => &item.attrs,
        syn::Item::ExternCrate(item) => &item.attrs,
        syn::Item::Fn(item) => &item.attrs,
        syn::Item::ForeignMod(item) => &item.attrs,
        syn::Item::Impl(item) => &item.attrs,
        syn::Item::Macro(item) => &item.attrs,
        syn::Item::Mod(item) => &item.attrs,
        syn::Item::Static(item) => &item.attrs,
        syn::Item::Struct(item) => &item.attrs,
        syn::Item::Trait(item) => &item.attrs,
        syn::Item::TraitAlias(item) => &item.attrs,
        syn::Item::Type(item) => &item.attrs,
        syn::Item::Union(item) => &item.attrs,
        syn::Item::Use(item) => &item.attrs,
        _ => &[],
    }
}

/// Visits a kind of node that can carry attributes with its span on the stack of owners, so that an attribute naming `mutants` marks the node it
/// belongs to (or the nearest one of these kinds around it, for a kind not listed: a wider mark is the safe side).
macro_rules! owners {
    ($($method:ident($node:ty) => $walk:path),* $(,)?) => {
        $(
            fn $method(&mut self, node: &'ast $node) {
                self.owners.push(node.span());
                $walk(self, node);
                self.owners.pop();
            }
        )*
    };
}

impl<'ast> Visit<'ast> for Walk {
    fn visit_block(&mut self, block: &'ast syn::Block) {
        self.block_depth += 1;
        visit::visit_block(self, block);
        self.block_depth -= 1;
    }

    fn visit_attribute(&mut self, attribute: &'ast syn::Attribute) {
        let start = attribute.span().start();
        let is_on_item = self.on_item.contains(&(start.line, start.column));
        if is_excluded_by_cargo_mutants(attribute) && is_on_item && !names_mutants(attribute) {
            self.record_test(attribute.span());
        } else if is_excluded_by_cargo_mutants(attribute) || names_mutants(attribute) {
            self.record_marked(attribute.span());
            match self.owners.last().copied() {
                Some(owner) => self.record_marked(owner),
                None => self.record_whole_file(),
            }
        }
        visit::visit_attribute(self, attribute);
    }

    fn visit_item(&mut self, item: &'ast syn::Item) {
        self.remember_on_item(item_attributes(item));
        let kind = if matches!(item, syn::Item::Fn(_)) {
            "fn"
        } else {
            "item"
        };
        self.record_nested(kind, item.span());
        self.owners.push(item.span());
        visit::visit_item(self, item);
        self.owners.pop();
    }

    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        self.declare_import(declarations::of_use(item));
        visit::visit_item_use(self, item);
    }

    fn visit_item_struct(&mut self, item: &'ast syn::ItemStruct) {
        self.declare(declarations::of_struct(item));
        visit::visit_item_struct(self, item);
    }

    fn visit_item_enum(&mut self, item: &'ast syn::ItemEnum) {
        self.declare(declarations::of_enum(item));
        visit::visit_item_enum(self, item);
    }

    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if item.content.is_none() {
            self.declare_import(declarations::of_mod(item));
        } else {
            self.declare(declarations::of_mod(item));
        }
        visit::visit_item_mod(self, item);
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        self.declare(declarations::of_impl(item));
        visit::visit_item_impl(self, item);
    }

    fn visit_item_trait(&mut self, item: &'ast syn::ItemTrait) {
        self.declare(declarations::of_trait(item));
        visit::visit_item_trait(self, item);
    }

    fn visit_field(&mut self, field: &'ast syn::Field) {
        self.declare(declarations::of_field(field));
        self.owners.push(field.span());
        visit::visit_field(self, field);
        self.owners.pop();
    }

    fn visit_variant(&mut self, variant: &'ast syn::Variant) {
        self.declare(declarations::of_variant(variant));
        self.owners.push(variant.span());
        visit::visit_variant(self, variant);
        self.owners.pop();
    }

    fn visit_impl_item_fn(&mut self, method: &'ast syn::ImplItemFn) {
        self.record_nested("fn", method.span());
        visit::visit_impl_item_fn(self, method);
    }

    fn visit_trait_item_fn(&mut self, method: &'ast syn::TraitItemFn) {
        self.record_nested("fn", method.span());
        visit::visit_trait_item_fn(self, method);
    }

    owners! {
        visit_expr(syn::Expr) => visit::visit_expr,
        visit_local(syn::Local) => visit::visit_local,
        visit_stmt_macro(syn::StmtMacro) => visit::visit_stmt_macro,
        visit_impl_item(syn::ImplItem) => visit::visit_impl_item,
        visit_trait_item(syn::TraitItem) => visit::visit_trait_item,
        visit_foreign_item(syn::ForeignItem) => visit::visit_foreign_item,
        visit_arm(syn::Arm) => visit::visit_arm,
        visit_field_value(syn::FieldValue) => visit::visit_field_value,
        visit_fn_arg(syn::FnArg) => visit::visit_fn_arg,
        visit_generic_param(syn::GenericParam) => visit::visit_generic_param,
    }
}

fn json_string(text: &str) -> String {
    let escaped: String = text
        .chars()
        .flat_map(|character| match character {
            '"' => vec!['\\', '"'],
            '\\' => vec!['\\', '\\'],
            control if control.is_control() => {
                format!("\\u{:04x}", control as u32).chars().collect()
            }
            other => vec![other],
        })
        .collect();
    format!("\"{escaped}\"")
}

fn items_of(path: &str) -> Result<String, String> {
    let source = fs::read_to_string(path).map_err(|error| format!("{path}: {error}"))?;
    let file = syn::parse_file(&source).map_err(|error| format!("{path}: {error}"))?;
    let mut walk = Walk {
        file_end: source.matches('\n').count() + 2,
        ..Walk::default()
    };
    walk.remember_on_item(&file.attrs);
    walk.visit_file(&file);
    Ok(format!(
        r#"{}:{{"nested":[{}],"marked":[{}],"tests":[{}],"declarations":[{}],"imports":[{}]}}"#,
        json_string(path),
        walk.nested.join(","),
        walk.marked.join(","),
        walk.tests.join(","),
        walk.declarations.join(","),
        walk.imports.join(",")
    ))
}

fn main() -> ExitCode {
    let entries: Result<Vec<String>, String> =
        env::args().skip(1).map(|path| items_of(&path)).collect();
    match entries {
        Ok(entries) => {
            println!("{{{}}}", entries.join(","));
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("rust-items: {message}");
            ExitCode::FAILURE
        }
    }
}
