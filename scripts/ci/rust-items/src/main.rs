//! Prints, for each Rust file named on the command line, where the items written inside a function body are (a function, an `impl`, a
//! `macro_rules!`, a `const`, ...) and what an attribute naming `mutants` is on, as the parser cargo-mutants reads the source with sees them. scripts/ci/mutants_unjudged.py asks it,
//! because a function body's mutant spans the items inside it while cargo-mutants makes none of a nested function under `mutants::skip` or of
//! the body of a `macro_rules!`.
//!
//! rust-items <file.rs>...
//!
//! stdout is one JSON object: each file name maps to `{"nested": [...], "marked": [...]}`.
//!
//! `nested` lists the items written inside a function body as `{"kind": "fn" | "item", "start": [line, column], "end": [line, column]}`.
//! `marked` lists, as `{"start": [line, column], "end": [line, column]}`, every attribute that names `mutants` (`mutants::skip`,
//! `cfg_attr(miri, mutants::skip)`, however spelled) and the node it belongs to, be it an item, a statement or an expression: cargo-mutants
//! makes no mutant of what such an attribute is on, whichever kind of node that is, so no added line inside one is judged by a mutant.
//!
//! A span is the one cargo-mutants gives a function (attributes included): lines count from 1 by `\n` alone, columns from 1 and the end
//! column is the one after the last character. A file that does not parse ends the run with exit 1 and a line on stderr.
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
    /// The spans of the nodes being visited that can carry an attribute, the innermost last.
    owners: Vec<Span>,
    /// The line after the last one of the file, for an attribute that belongs to the whole file.
    file_end: usize,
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

/// An attribute that names `mutants` anywhere: `mutants::skip`, `cfg_attr(miri, mutants::skip)`, however spelled.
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

    fn record_whole_file(&mut self) {
        self.marked
            .push(format!(r#"{{"start":[1,1],"end":[{},1]}}"#, self.file_end));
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
        if names_mutants(attribute) {
            self.record_marked(attribute.span());
            match self.owners.last().copied() {
                Some(owner) => self.record_marked(owner),
                None => self.record_whole_file(),
            }
        }
        visit::visit_attribute(self, attribute);
    }

    fn visit_item(&mut self, item: &'ast syn::Item) {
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
        visit_field(syn::Field) => visit::visit_field,
        visit_field_value(syn::FieldValue) => visit::visit_field_value,
        visit_variant(syn::Variant) => visit::visit_variant,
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
    walk.visit_file(&file);
    Ok(format!(
        r#"{}:{{"nested":[{}],"marked":[{}]}}"#,
        json_string(path),
        walk.nested.join(","),
        walk.marked.join(",")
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
