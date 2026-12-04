//! Where the code is pure syntax: a line that names things and holds nothing a test could be asked about, and that cargo-mutants makes no mutant of
//! (`declarations` in main.rs). Narrow on purpose: whatever can change what the program does is left out, so that a reviewer reads it.
//!
//! In: a `use` with no `as` and no `*`; a field, or a variant, that is a name and a type; the header of a `struct`, `enum`, `trait`, `mod` or
//! `impl` that has no attribute, no `where` clause, no default for a generic parameter and is not `unsafe`; a `mod name;` of that kind; and every
//! closing brace of a body.
//!
//! Out (so that they are named): every attribute line (`derive`, `serde`, `cfg`, `repr`, `path`, `allow`, ...: only a doc comment is not
//! one), an `as` or a glob in a `use`, a field whose type holds an expression (an array length, a const argument), a macro or an associated
//! binding, a variant with a discriminant, a header with an attribute, a `where` clause or a default parameter, an `unsafe impl` or
//! `unsafe trait`, an impl with no member (a marker: `impl Eq for Key {}`), and a line that an attribute shares with the declaration.
use proc_macro2::{LineColumn, Span};
use syn::spanned::Spanned;
use syn::token::Brace;
use syn::visit::{self, Visit};

/// From the start of the first token to the end of the last one.
pub type Range = (LineColumn, LineColumn);

fn range(span: Span) -> Range {
    (span.start(), span.end())
}

/// Whether a type or a list of generics holds more than names: an expression (`[u8; N]`, `Foo<{ N }>`), a macro, an associated binding
/// (`Item = u8`) or tokens the parser did not read.
#[derive(Default)]
struct HoldsAValue(bool);

impl<'ast> Visit<'ast> for HoldsAValue {
    fn visit_expr(&mut self, _: &'ast syn::Expr) {
        self.0 = true;
    }
    fn visit_type_macro(&mut self, _: &'ast syn::TypeMacro) {
        self.0 = true;
    }
    fn visit_assoc_type(&mut self, _: &'ast syn::AssocType) {
        self.0 = true;
    }
    fn visit_assoc_const(&mut self, _: &'ast syn::AssocConst) {
        self.0 = true;
    }
    fn visit_type(&mut self, ty: &'ast syn::Type) {
        if matches!(ty, syn::Type::Verbatim(_)) {
            self.0 = true;
        }
        visit::visit_type(self, ty);
    }
}

fn is_plain_type(ty: &syn::Type) -> bool {
    let mut found = HoldsAValue::default();
    found.visit_type(ty);
    !found.0
}

fn has_plain_generics(generics: &syn::Generics) -> bool {
    let mut found = HoldsAValue::default();
    found.visit_generics(generics);
    let no_default = generics.params.iter().all(|parameter| match parameter {
        syn::GenericParam::Type(parameter) => parameter.default.is_none(),
        syn::GenericParam::Const(parameter) => parameter.default.is_none(),
        syn::GenericParam::Lifetime(_) => true,
    });
    !found.0 && no_default && generics.where_clause.is_none()
}

/// The attributes that can change what a declaration means: all but a doc comment.
fn behavioural(attributes: &[syn::Attribute]) -> impl Iterator<Item = &syn::Attribute> {
    attributes
        .iter()
        .filter(|attribute| !attribute.path().is_ident("doc"))
}

fn has_no_attribute(attributes: &[syn::Attribute]) -> bool {
    behavioural(attributes).next().is_none()
}

/// Whether no attribute is written on the line where the declaration starts (`#[serde(skip)] pub key: K,`).
fn starts_after_attributes(attributes: &[syn::Attribute], start: LineColumn) -> bool {
    behavioural(attributes).all(|attribute| attribute.span().end().line < start.line)
}

/// The header of an item with a body, from its start to the opening brace, and its closing brace: each only when no member shares its line.
/// `header` is false for an item whose header carries behaviour; the closing brace is syntax whatever the header says.
fn braces(start: LineColumn, brace: &Brace, members: &[Span], header: bool) -> Vec<Range> {
    let (open, close) = (brace.span.open(), brace.span.close());
    let member_on = |line: usize| {
        members
            .iter()
            .any(|member| member.start().line <= line && line <= member.end().line)
    };
    let mut found = Vec::new();
    if header && !member_on(open.start().line) {
        found.push((start, open.end()));
    } else if header && open.start().line > start.line {
        found.push((
            start,
            LineColumn {
                line: open.start().line - 1,
                column: 0,
            },
        ));
    }
    if close.start().line > open.start().line && !member_on(close.start().line) {
        found.push(range(close));
    }
    found
}

fn is_plain_use(tree: &syn::UseTree) -> bool {
    match tree {
        syn::UseTree::Path(path) => is_plain_use(&path.tree),
        syn::UseTree::Group(group) => group.items.iter().all(is_plain_use),
        syn::UseTree::Name(_) => true,
        syn::UseTree::Rename(_) | syn::UseTree::Glob(_) => false,
    }
}

pub fn of_use(item: &syn::ItemUse) -> Vec<Range> {
    let first = match item.vis {
        syn::Visibility::Inherited => item.use_token.span.start(),
        _ => item.vis.span().start(),
    };
    if is_plain_use(&item.tree) && starts_after_attributes(&item.attrs, first) {
        vec![(first, item.span().end())]
    } else {
        Vec::new()
    }
}

fn whole_item_range(item: Span) -> Range {
    range(item)
}

pub fn of_struct(item: &syn::ItemStruct) -> Vec<Range> {
    let header = has_no_attribute(&item.attrs) && has_plain_generics(&item.generics);
    match &item.fields {
        syn::Fields::Named(fields) => {
            let members: Vec<Span> = fields.named.iter().map(Spanned::span).collect();
            braces(item.span().start(), &fields.brace_token, &members, header)
        }
        syn::Fields::Unnamed(fields) => {
            let plain = fields
                .unnamed
                .iter()
                .all(|field| field.attrs.is_empty() && is_plain_type(&field.ty));
            if header && plain {
                vec![whole_item_range(item.span())]
            } else {
                Vec::new()
            }
        }
        syn::Fields::Unit if header => vec![whole_item_range(item.span())],
        syn::Fields::Unit => Vec::new(),
    }
}

/// A named field: its name and its type, when the type is only names and no attribute shares the line.
pub fn of_field(field: &syn::Field) -> Vec<Range> {
    let Some(name) = &field.ident else {
        return Vec::new();
    };
    let first = match field.vis {
        syn::Visibility::Inherited => name.span().start(),
        _ => field.vis.span().start(),
    };
    if is_plain_type(&field.ty) && starts_after_attributes(&field.attrs, first) {
        vec![(first, field.ty.span().end())]
    } else {
        Vec::new()
    }
}

pub fn of_enum(item: &syn::ItemEnum) -> Vec<Range> {
    let header = has_no_attribute(&item.attrs) && has_plain_generics(&item.generics);
    let members: Vec<Span> = item.variants.iter().map(Spanned::span).collect();
    braces(item.span().start(), &item.brace_token, &members, header)
}

/// A variant with no discriminant: its name (and the parentheses of its types, or the opening and the closing line of its braces).
pub fn of_variant(variant: &syn::Variant) -> Vec<Range> {
    let name = variant.ident.span();
    if variant.discriminant.is_some() || !starts_after_attributes(&variant.attrs, name.start()) {
        return Vec::new();
    }
    match &variant.fields {
        syn::Fields::Unit => vec![range(name)],
        syn::Fields::Unnamed(fields) => {
            let plain = fields
                .unnamed
                .iter()
                .all(|field| field.attrs.is_empty() && is_plain_type(&field.ty));
            if plain {
                vec![(name.start(), fields.paren_token.span.close().end())]
            } else {
                Vec::new()
            }
        }
        syn::Fields::Named(fields) => {
            let members: Vec<Span> = fields.named.iter().map(Spanned::span).collect();
            braces(name.start(), &fields.brace_token, &members, true)
        }
    }
}

pub fn of_mod(item: &syn::ItemMod) -> Vec<Range> {
    let header = has_no_attribute(&item.attrs);
    match &item.content {
        Some((brace, members)) => {
            let spans: Vec<Span> = members.iter().map(Spanned::span).collect();
            braces(item.span().start(), brace, &spans, header)
        }
        None if header => vec![whole_item_range(item.span())],
        None => Vec::new(),
    }
}

/// An impl with no member is a marker (`impl Eq for Key {}`, `impl Send for Key {}`): what it states is behaviour, and nothing is skipped of it.
pub fn of_impl(item: &syn::ItemImpl) -> Vec<Range> {
    let negative = item
        .trait_
        .as_ref()
        .is_some_and(|(bang, _, _)| bang.is_some());
    let header = has_no_attribute(&item.attrs)
        && has_plain_generics(&item.generics)
        && item.unsafety.is_none()
        && item.defaultness.is_none()
        && !negative;
    if item.items.is_empty() {
        return Vec::new();
    }
    let members: Vec<Span> = item.items.iter().map(Spanned::span).collect();
    braces(item.span().start(), &item.brace_token, &members, header)
}

pub fn of_trait(item: &syn::ItemTrait) -> Vec<Range> {
    let header = has_no_attribute(&item.attrs)
        && has_plain_generics(&item.generics)
        && item.unsafety.is_none()
        && item.auto_token.is_none();
    let members: Vec<Span> = item.items.iter().map(Spanned::span).collect();
    braces(item.span().start(), &item.brace_token, &members, header)
}
