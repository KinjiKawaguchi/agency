//! A request's page (`Explanation.page`, capability `requestPages`): the main body of a request, as a whole HTML page
//! with its CSS and scripts, and a plain-text fallback that stands for it wherever it is not drawn. The node checks the
//! shape and the limits only and never reads the page: what keeps it from reaching the app or the network is how a
//! client draws it. The libraries a page names are the exact addresses of `library`, which the owner's home node fetches
//! and serves (`GET /api/page-libs`). See "Request pages" in docs/protocol.md.
use crate::org::hidden_in;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub mod library;

pub use library::{LibraryHost, LibraryKind, LibraryUrl};

/// The limits of a page and of its libraries. A view whose request has a page beyond them keeps the request and
/// leaves the page out; where a request is filed, a page beyond them is refused, naming the bound.
pub mod limits {
    /// The page, in characters.
    pub const HTML: usize = 200_000;
    /// The fallback, in characters.
    pub const FALLBACK: usize = 2_000;
    /// The libraries of the list one page is given: a client gives a page no more than this.
    pub const LIBRARIES: usize = 8;
    /// The pages of one view together, in bytes of canonical JSON: a view's pages beyond it are left out, in the order
    /// of its requests, so that a view with many stays well within what a node takes from another (2 MiB).
    pub const PAGES_IN_VIEW_BYTES: usize = 1024 * 1024;
    /// One library's file, in bytes, as the home node fetches it: a larger answer is not served.
    pub const LIBRARY_FILE_BYTES: usize = 4 * 1024 * 1024;
    /// The files of one page's libraries together, in bytes: a client gives a page no more than this.
    pub const LIBRARIES_PER_PAGE_BYTES: usize = 8 * 1024 * 1024;
    /// The home node's kept library files together, in bytes: the least recently served go first.
    pub const LIBRARY_CACHE_BYTES: u64 = 256 * 1024 * 1024;
    /// The reads of `GET /api/page-libs` one member makes in a minute: those beyond are refused (429).
    pub const LIBRARY_READS_PER_MINUTE: u32 = 60;
    /// How long the home node waits to connect to a library's CDN, in seconds.
    pub const LIBRARY_CONNECT_SECONDS: u64 = 5;
    /// How long the home node waits for a whole library file, in seconds.
    pub const LIBRARY_FETCH_SECONDS: u64 = 20;
}

/// A request's page: `html` is a whole HTML page, its CSS and scripts inline or libraries of the list; `fallback` says
/// in plain text what it shows, for every screen that does not draw it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Page {
    pub html: String,
    pub fallback: String,
}

impl Page {
    /// Checks the page against `limits`, and says what is over, naming the bound.
    pub fn check_limits(&self) -> Result<(), String> {
        if self.html.trim().is_empty() {
            return Err("a request's page is empty".into());
        }
        within("a request's page", &self.html, limits::HTML)?;
        if hidden_in(&self.html)
            .iter()
            .any(|c| !matches!(c, '\n' | '\t' | '\r'))
        {
            return Err(
                "a request's page holds a control character other than a newline or a tab".into(),
            );
        }
        if self.fallback.trim().is_empty() {
            return Err("a page's fallback is empty".into());
        }
        within("a page's fallback", &self.fallback, limits::FALLBACK)?;
        if hidden_in(&self.fallback).iter().any(|c| *c != '\n') {
            return Err("a page's fallback holds a control or hidden character".into());
        }
        Ok(())
    }

    /// The bytes the page takes in canonical JSON, which a view counts against `PAGES_IN_VIEW_BYTES`.
    pub fn bytes(&self) -> usize {
        crate::canonical::canonical_of(self).map_or(usize::MAX, |text| text.len())
    }
}

fn within(what: &str, text: &str, limit: usize) -> Result<(), String> {
    if text.chars().count() > limit {
        return Err(format!("{what} is longer than {limit} characters"));
    }
    Ok(())
}

/// An explanation's page as a lenient read takes it: one that does not parse is none, as one beyond the limits is left
/// out by `TeamView::settled`, and the rest of the explanation stays.
pub(crate) fn page_or_none<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Page>, D::Error> {
    let value = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(value.and_then(|value| Page::deserialize(value).ok()))
}

#[cfg(test)]
mod tests;
