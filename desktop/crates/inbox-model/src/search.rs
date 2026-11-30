use crate::Request;
use regex::{Regex, RegexBuilder};
use std::{collections::BTreeSet, ops::Range};

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Scope {
    Org(String),
    Team(String, String),
}

impl Scope {
    pub fn label(&self) -> String {
        match self {
            Self::Org(org) => format!("{org}: all teams"),
            Self::Team(org, team) => format!("{org} / {team}"),
        }
    }

    fn matches(&self, request: &Request) -> bool {
        match self {
            Self::Org(org) => org == &request.org,
            Self::Team(org, team) => org == &request.org && team == &request.team,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Filters {
    pub query: String,
    pub scopes: BTreeSet<Scope>,
    pub authors: BTreeSet<String>,
}

impl Filters {
    pub fn with_query(&self, query: &str) -> Self {
        Self {
            query: query.chars().take(160).collect(),
            ..self.clone()
        }
    }

    pub fn toggle_scope(&self, scope: Scope) -> Self {
        Self {
            scopes: toggled(&self.scopes, scope),
            ..self.clone()
        }
    }

    pub fn toggle_author(&self, author: String) -> Self {
        Self {
            authors: toggled(&self.authors, author),
            ..self.clone()
        }
    }

    pub fn count(&self) -> usize {
        usize::from(!self.query.trim().is_empty()) + self.scopes.len() + self.authors.len()
    }

    pub fn matches(&self, request: &Request) -> bool {
        let scope_matches =
            self.scopes.is_empty() || self.scopes.iter().any(|s| s.matches(request));
        let author_matches = self.authors.is_empty() || self.authors.contains(&request.author);
        scope_matches && author_matches && query_matches(request, &self.query)
    }
}

pub(crate) fn toggled<T: Clone + Ord>(values: &BTreeSet<T>, value: T) -> BTreeSet<T> {
    if values.contains(&value) {
        values
            .iter()
            .filter(|item| *item != &value)
            .cloned()
            .collect()
    } else {
        values.iter().cloned().chain([value]).collect()
    }
}

fn pattern(query: &str) -> Option<Regex> {
    let query = query.trim();
    if query.is_empty() {
        return None;
    }
    RegexBuilder::new(&regex::escape(query))
        .case_insensitive(true)
        .build()
        .ok()
}

fn query_matches(request: &Request, query: &str) -> bool {
    let Some(pattern) = pattern(query) else {
        return true;
    };
    [
        &request.title,
        &request.body,
        &request.org,
        &request.team,
        &request.author,
    ]
    .into_iter()
    .chain(request.posts.iter())
    .any(|text| pattern.is_match(text))
}

pub fn highlights(text: &str, query: &str) -> Vec<Range<usize>> {
    pattern(query)
        .map(|p| p.find_iter(text).map(|m| m.range()).collect())
        .unwrap_or_default()
}

/// A matching post takes precedence so a match outside the title remains visible.
pub fn matching_excerpt(request: &Request, query: &str) -> String {
    let post = pattern(query).and_then(|p| request.posts.iter().find(|text| p.is_match(text)));
    let text = post.unwrap_or(&request.body);
    let first = highlights(text, query)
        .first()
        .map(|range| range.start)
        .unwrap_or(0);
    let before: Vec<_> = text[..first].char_indices().collect();
    let start = before
        .get(before.len().saturating_sub(40))
        .map(|(i, _)| *i)
        .unwrap_or(0);
    let excerpt: String = text[start..].chars().take(150).collect();
    format!(
        "{}{}{}",
        if start > 0 { "…" } else { "" },
        excerpt,
        if start + excerpt.len() < text.len() {
            "…"
        } else {
            ""
        }
    )
}
