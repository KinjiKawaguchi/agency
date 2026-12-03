//! Prints, for each Rust file named on the command line, where the items written inside a function body are (a function, an `impl`, a
//! `macro_rules!`, a `const`, ...), as the parser cargo-mutants reads the source with sees them. scripts/ci/mutants_unjudged.py asks it,
//! because a function body's mutant spans the items inside it while cargo-mutants makes none of a nested function under `mutants::skip` or of
//! the body of a `macro_rules!`.
//!
//! rust-items <file.rs>...
//!
//! stdout is one JSON object: each file name maps to a list of `{"kind": "fn" | "item", "start": [line, column], "end": [line, column]}`.
//! The span is the one cargo-mutants gives a function (attributes included): lines count from 1 by `\n` alone, columns from 1 and the end
//! column is the one after the last character. A file that does not parse ends the run with exit 1 and a line on stderr.
use std::process::ExitCode;
use std::{env, fs};

use proc_macro2::Span;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};

#[derive(Default)]
struct Nested {
    block_depth: usize,
    found: Vec<String>,
}

impl Nested {
    fn record(&mut self, kind: &str, span: Span) {
        if self.block_depth == 0 {
            return;
        }
        let (start, end) = (span.start(), span.end());
        self.found.push(format!(
            r#"{{"kind":"{kind}","start":[{},{}],"end":[{},{}]}}"#,
            start.line,
            start.column + 1,
            end.line,
            end.column + 1
        ));
    }
}

impl<'ast> Visit<'ast> for Nested {
    fn visit_block(&mut self, block: &'ast syn::Block) {
        self.block_depth += 1;
        visit::visit_block(self, block);
        self.block_depth -= 1;
    }

    fn visit_item(&mut self, item: &'ast syn::Item) {
        let kind = if matches!(item, syn::Item::Fn(_)) {
            "fn"
        } else {
            "item"
        };
        self.record(kind, item.span());
        visit::visit_item(self, item);
    }

    fn visit_impl_item_fn(&mut self, method: &'ast syn::ImplItemFn) {
        self.record("fn", method.span());
        visit::visit_impl_item_fn(self, method);
    }

    fn visit_trait_item_fn(&mut self, method: &'ast syn::TraitItemFn) {
        self.record("fn", method.span());
        visit::visit_trait_item_fn(self, method);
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
    let mut nested = Nested::default();
    nested.visit_file(&file);
    Ok(format!(
        "{}:[{}]",
        json_string(path),
        nested.found.join(",")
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
