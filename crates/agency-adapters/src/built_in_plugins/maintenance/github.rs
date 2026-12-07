//! The reads of GitHub's REST API that the maintenance plugin makes: the open Dependabot alerts of a repository and its
//! open pull requests. Every call is one of `Https` (fixed origin, no redirect, no proxy, the key in one header), and a
//! next page is asked for by number, never by the link an answer gives. Nothing GitHub says is kept but the fields
//! read here: its words (an error's message) never leave this module.
use super::repository::Repository;
use crate::built_in_http::{Https, Reply};
use agency_core::ports::BuiltInKey;
use serde_json::Value;

const ACCEPT: &str = "application/vnd.github+json";
/// A page of alerts, and a page of pull requests, are asked for with this many items: a page is read up to the 256 KiB
/// a plugin's body is bounded at, and a pull request carries its description.
const ALERTS_PER_PAGE: usize = 20;
const PULLS_PER_PAGE: usize = 10;
/// At most this many pages of one list: more is not read, so that a list is never counted short.
const MAX_PAGES: usize = 20;

/// A list was not read. It says no more: nothing GitHub says is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotRead;

pub struct GitHub {
    https: Https,
}

impl GitHub {
    pub fn new(https: Https) -> Self {
        Self { https }
    }

    /// The open Dependabot alerts of `repository`, each as GitHub gives it.
    pub async fn open_alerts(
        &self,
        key: &BuiltInKey,
        repository: &Repository,
    ) -> Result<Vec<Value>, NotRead> {
        let segments = segments_of(repository, "dependabot", Some("alerts"));
        self.list(key, &segments, ALERTS_PER_PAGE).await
    }

    /// The open pull requests of `repository`.
    pub async fn open_pulls(
        &self,
        key: &BuiltInKey,
        repository: &Repository,
    ) -> Result<Vec<Value>, NotRead> {
        let segments = segments_of(repository, "pulls", None);
        self.list(key, &segments, PULLS_PER_PAGE).await
    }

    async fn list(
        &self,
        key: &BuiltInKey,
        segments: &[&str],
        per_page: usize,
    ) -> Result<Vec<Value>, NotRead> {
        let per_page_text = per_page.to_string();
        let mut items = Vec::new();
        for page in 1..=MAX_PAGES {
            let page_text = page.to_string();
            let query = [
                ("state", "open"),
                ("per_page", per_page_text.as_str()),
                ("page", page_text.as_str()),
            ];
            let reply = self
                .https
                .get(segments, &query, Some(key), ACCEPT)
                .await
                .map_err(|_| NotRead)?;
            let mut got = items_of(&reply)?;
            let is_more = has_next(&reply) || got.len() >= per_page;
            items.append(&mut got);
            if !is_more {
                return Ok(items);
            }
        }
        Err(NotRead)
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

/// Whether the `Link` header names a `rel="next"` page. The page after is asked for by number whatever it names.
fn has_next(reply: &Reply) -> bool {
    reply
        .header("link")
        .is_some_and(|link| link.split(',').any(|part| part.contains("rel=\"next\"")))
}
