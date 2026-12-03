use crate::{AuthorKey, Content, Group, OrgKey, Row, TeamKey};
use regex::{Regex, RegexBuilder};
use std::{collections::BTreeSet, ops::Range};

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Scope {
    Org(OrgKey),
    Team(TeamKey),
}

impl Scope {
    fn matches(&self, row: &Row) -> bool {
        match self {
            Self::Org(org) => org == row.key.org(),
            Self::Team(team) => Some(team) == row.key.team(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Filters {
    query: String,
    scopes: BTreeSet<Scope>,
    authors: BTreeSet<AuthorKey>,
    group: Option<Group>,
}

impl Filters {
    pub fn query(&self) -> &str {
        &self.query
    }
    pub fn scopes(&self) -> &BTreeSet<Scope> {
        &self.scopes
    }
    pub fn authors(&self) -> &BTreeSet<AuthorKey> {
        &self.authors
    }
    pub fn group(&self) -> Option<Group> {
        self.group
    }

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

    /// The open request's place tag, as the web's: narrows the list to the request's team, in place of its whole
    /// org, and takes that off again.
    pub fn toggle_only_team(&self, team: &TeamKey) -> Self {
        let here = Scope::Team(team.clone());
        if self.scopes.contains(&here) {
            return self.toggle_scope(here);
        }
        Self {
            scopes: self
                .scopes
                .iter()
                .filter(|scope| **scope != Scope::Org(team.org.clone()))
                .cloned()
                .chain([here])
                .collect(),
            ..self.clone()
        }
    }

    pub fn toggle_author(&self, author: AuthorKey) -> Self {
        Self {
            authors: toggled(&self.authors, author),
            ..self.clone()
        }
    }

    pub fn with_group(&self, group: Option<Group>) -> Self {
        Self {
            group,
            ..self.clone()
        }
    }

    pub fn count(&self) -> usize {
        usize::from(!self.query.trim().is_empty())
            + self.scopes.len()
            + self.authors.len()
            + usize::from(self.group.is_some())
    }

    pub(crate) fn select<'a>(&self, rows: &'a [Row]) -> Vec<&'a Row> {
        let pattern = pattern(&self.query);
        rows.iter()
            .filter(|row| self.matches(row, pattern.as_ref()))
            .collect()
    }

    fn matches(&self, row: &Row, pattern: Option<&Regex>) -> bool {
        let scope_matches = self.scopes.is_empty() || self.scopes.iter().any(|s| s.matches(row));
        let author_matches = self.authors.is_empty()
            || row
                .author
                .as_ref()
                .is_some_and(|author| self.authors.contains(author));
        scope_matches
            && author_matches
            && self.group.is_none_or(|group| group == row.group)
            && pattern
                .is_none_or(|pattern| search_texts(row).iter().any(|text| pattern.is_match(text)))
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

fn search_texts(row: &Row) -> Vec<&str> {
    let metadata = [row.title(), &row.org_label, &row.key.org().org]
        .into_iter()
        .chain(row.team_label.as_deref())
        .chain(row.key.team().map(|team| team.team.as_str()))
        .chain(row.author_label.as_deref())
        .chain(
            row.author
                .as_ref()
                .map(|author| author.participant.as_str()),
        );
    match &row.content {
        Content::Request(request) => metadata
            .chain([request.context.as_str()])
            .chain(request.document.as_deref())
            .chain(request.options.iter().flat_map(|option| {
                [Some(option.text.as_str()), option.detail.as_deref()]
                    .into_iter()
                    .flatten()
            }))
            .chain(
                request
                    .thread
                    .iter()
                    .flatten()
                    .map(|post| post.text.as_str()),
            )
            .collect(),
        Content::RootChange(_) => metadata.collect(),
    }
}

fn pattern(query: &str) -> Option<Regex> {
    if query.trim().is_empty() {
        return None;
    }
    // The query is literal, and its length is bounded at input.
    RegexBuilder::new(&regex::escape(query.trim()))
        .case_insensitive(true)
        .build()
        .ok()
}

/// UTF-8 byte ranges in the original text, including case-folded Unicode matches.
pub fn highlights(text: &str, query: &str) -> Vec<Range<usize>> {
    pattern(&query.chars().take(160).collect::<String>())
        .map(|pattern| pattern.find_iter(text).map(|found| found.range()).collect())
        .unwrap_or_default()
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Excerpt {
    pub text: String,
    /// An index in the oldest-first wire thread, if the match is in a post.
    pub post: Option<usize>,
    pub cut_before: bool,
    pub cut_after: bool,
}

impl Filters {
    /// Prefer the newest matching post; otherwise explain a body/document/option hit.
    pub fn excerpt(&self, row: &Row) -> Option<Excerpt> {
        let pattern = pattern(&self.query)?;
        let Content::Request(request) = &row.content else {
            return None;
        };
        let posts = request.thread.as_deref().unwrap_or(&[]);
        let post = posts
            .iter()
            .enumerate()
            .rev()
            .find(|(_, post)| pattern.is_match(&post.text));
        let (text, index) = match post {
            Some((index, post)) => (post.text.as_str(), Some(index)),
            None => (
                search_texts(row)
                    .into_iter()
                    .find(|text| pattern.is_match(text))?,
                None,
            ),
        };
        let at = pattern.find(text)?.start();
        let start = text[..at]
            .char_indices()
            .rev()
            .nth(39)
            .map_or(0, |(i, _)| i);
        let excerpt: String = text[start..].chars().take(200).collect();
        Some(Excerpt {
            cut_before: start > 0,
            cut_after: start + excerpt.len() < text.len(),
            text: excerpt,
            post: index,
        })
    }
}
