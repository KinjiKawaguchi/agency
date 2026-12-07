//! The reads of GitHub's REST API that the maintenance plugin makes: the open Dependabot alerts of a repository and its
//! open pull requests. Every call is one of `Https` (fixed origin, no redirect, no proxy, the key in one header). The
//! alerts are paged with the cursor GitHub documents for that list (`after`), taken from the `Link` header and sent
//! on the same fixed path, and the pull requests with page numbers; a link is never followed. Nothing GitHub says is
//! kept but the fields read here: its words (an error's message) never leave this module.
use super::repository::Repository;
use crate::built_in_http::{Https, Reply};
use agency_core::ports::BuiltInKey;
use reqwest::Url;
use serde_json::Value;

const ACCEPT: &str = "application/vnd.github+json";
/// A page of alerts, and a page of pull requests, are asked for with this many items: a page is read up to the 256 KiB
/// a plugin's body is bounded at, and a pull request carries its description.
const ALERTS_PER_PAGE: usize = 20;
const PULLS_PER_PAGE: usize = 10;
/// At most this many pages of one list: more is not read, so that a list is never counted short.
const MAX_PAGES: usize = 20;
/// A cursor is at most this long.
const MAX_CURSOR_CHARS: usize = 512;

/// A list was not read. It says no more: nothing GitHub says is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotRead;

pub struct GitHub {
    https: Https,
}

/// Where the list goes on from.
#[derive(Debug, PartialEq, Eq)]
enum Next {
    /// There is no next page.
    End,
    /// The cursor the next page is asked for with.
    After(String),
    /// A next page is named, but not by a cursor that can be sent.
    Unreadable,
}

impl GitHub {
    pub fn new(https: Https) -> Self {
        Self { https }
    }

    /// The open Dependabot alerts of `repository`, each as GitHub gives it, paged by cursor.
    pub async fn open_alerts(
        &self,
        key: &BuiltInKey,
        repository: &Repository,
    ) -> Result<Vec<Value>, NotRead> {
        let segments = segments_of(repository, "dependabot", Some("alerts"));
        let per_page = ALERTS_PER_PAGE.to_string();
        let mut items = Vec::new();
        let mut cursor: Option<String> = None;
        for _ in 0..MAX_PAGES {
            let mut query = vec![("state", "open"), ("per_page", per_page.as_str())];
            query.extend(cursor.as_deref().map(|after| ("after", after)));
            let reply = self.get(key, &segments, &query).await?;
            items.append(&mut items_of(&reply)?);
            match next_of(&reply) {
                Next::End => return Ok(items),
                Next::After(after) => cursor = Some(after),
                Next::Unreadable => return Err(NotRead),
            }
        }
        Err(NotRead)
    }

    /// The open pull requests of `repository`, paged by number: while the answer has a `rel="next"` link or a full page.
    pub async fn open_pulls(
        &self,
        key: &BuiltInKey,
        repository: &Repository,
    ) -> Result<Vec<Value>, NotRead> {
        let segments = segments_of(repository, "pulls", None);
        let per_page = PULLS_PER_PAGE.to_string();
        let mut items = Vec::new();
        for page in 1..=MAX_PAGES {
            let page_text = page.to_string();
            let query = [
                ("state", "open"),
                ("per_page", per_page.as_str()),
                ("page", page_text.as_str()),
            ];
            let reply = self.get(key, &segments, &query).await?;
            let mut got = items_of(&reply)?;
            let is_more = has_next(&reply) || got.len() >= PULLS_PER_PAGE;
            items.append(&mut got);
            if !is_more {
                return Ok(items);
            }
        }
        Err(NotRead)
    }

    async fn get(
        &self,
        key: &BuiltInKey,
        segments: &[&str],
        query: &[(&str, &str)],
    ) -> Result<Reply, NotRead> {
        self.https
            .get(segments, query, Some(key), ACCEPT)
            .await
            .map_err(|_| NotRead)
    }
}

fn segments_of<'a>(
    repository: &'a Repository,
    first: &'a str,
    second: Option<&'a str>,
) -> Vec<&'a str> {
    let mut segments = vec!["repos", repository.owner(), repository.name(), first];
    segments.extend(second);
    segments
}

/// The array of a `200` reply; anything else is a list not read.
fn items_of(reply: &Reply) -> Result<Vec<Value>, NotRead> {
    if reply.status != 200 {
        return Err(NotRead);
    }
    match serde_json::from_slice::<Value>(&reply.body) {
        Ok(Value::Array(items)) => Ok(items),
        _ => Err(NotRead),
    }
}

/// The target of the `rel="next"` part of the `Link` header, when there is one.
fn next_target(reply: &Reply) -> Option<&str> {
    reply.header("link")?.split(',').find_map(|part| {
        let (target, rest) = part.split_once(';')?;
        rest.contains("rel=\"next\"")
            .then(|| target.trim().trim_start_matches('<').trim_end_matches('>'))
    })
}

fn has_next(reply: &Reply) -> bool {
    next_target(reply).is_some()
}

/// Where the list goes on: only the cursor of the next link's query is taken, and only when it is a value the node
/// sends as a query value; the link's own host and path are never used.
fn next_of(reply: &Reply) -> Next {
    let Some(target) = next_target(reply) else {
        return Next::End;
    };
    let cursor = Url::parse(target).ok().and_then(|url| {
        url.query_pairs()
            .find_map(|(name, value)| (name == "after").then(|| value.into_owned()))
    });
    match cursor {
        Some(cursor) if is_cursor(&cursor) => Next::After(cursor),
        _ => Next::Unreadable,
    }
}

/// Whether `text` is a cursor: 1 to 512 characters of letters, digits and `-_=.+/`, as a base64 text is.
fn is_cursor(text: &str) -> bool {
    !text.is_empty()
        && text.chars().count() <= MAX_CURSOR_CHARS
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '=' | '.' | '+' | '/'))
}
