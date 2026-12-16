//! The landing page of a claim link, served at exactly `/claim` to anyone, outside the guard: no sign-in, no write
//! token (docs/protocol.md, "Who is let in"). A claim link's code is in the address's fragment, which a sign-in on the
//! way may lose; this page takes the code into the tab before any sign-in and sends the person on to
//! `/claim/continue`, which is behind the sign-in like every other page.
//!
//! The page is one document, so that the only path a gateway in front of the node has to let through is `/claim`:
//! the node puts the web client's `claim.html` together with its style and script (`landing/claim.css`,
//! `landing/claim.js`) inline, and lets the browser run exactly those two by their SHA-256 and nothing else. Nothing
//! in it comes from the node's data or from the request.
use super::pages::{page_response, response_with, NO_PERMISSIONS};
use super::Shared;
use axum::body::Body;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use sha2::{Digest, Sha256};

pub(crate) const CLAIM_PATH: &str = "/claim";

const PAGE: &str = "claim.html";
const STYLE: &str = "landing/claim.css";
const SCRIPT: &str = "landing/claim.js";
/// The tags of `claim.html` that the node puts the style and the script in place of.
const STYLE_TAG: &str = "<link rel=\"stylesheet\" href=\"/landing/claim.css\" />";
const SCRIPT_TAG: &str = "<script src=\"/landing/claim.js\"></script>";

/// The page and its policy: only its own inline style and script, by hash; no fetch, no frame, no form, no base.
struct Shell {
    html: String,
    policy: String,
}

fn hash_source(text: &str) -> String {
    format!(
        "'sha256-{}'",
        STANDARD.encode(Sha256::digest(text.as_bytes()))
    )
}

fn text_of(assets: &dyn super::Assets, path: &str) -> Option<String> {
    String::from_utf8(assets.get(path)?.into_owned()).ok()
}

/// Whether a text can go inside `<style>` or `<script>` as it is: one that holds `</` could close the element early.
fn is_inlinable(text: &str) -> bool {
    !text.contains("</")
}

/// The one document, or nothing when the build lacks a file or a tag, or a file cannot be put inline.
fn compose(assets: &dyn super::Assets) -> Option<Shell> {
    let page = text_of(assets, PAGE)?;
    let style = text_of(assets, STYLE)?;
    let script = text_of(assets, SCRIPT)?;
    let is_composable = page.matches(STYLE_TAG).count() == 1
        && page.matches(SCRIPT_TAG).count() == 1
        && is_inlinable(&style)
        && is_inlinable(&script);
    if !is_composable {
        return None;
    }
    let html = page
        .replacen(STYLE_TAG, &format!("<style>{style}</style>"), 1)
        .replacen(SCRIPT_TAG, &format!("<script>{script}</script>"), 1);
    let policy = format!(
        "default-src 'none'; script-src {}; style-src {}; connect-src 'none'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'",
        hash_source(&script),
        hash_source(&style)
    );
    Some(Shell { html, policy })
}

/// `GET` and `HEAD /claim`: the landing page, the same for everyone.
pub(super) async fn claim(State(api): Shared) -> Response {
    match compose(api.assets.as_ref()) {
        Some(shell) => response_with(
            "text/html; charset=utf-8",
            Body::from(shell.html),
            &shell.policy,
            NO_PERMISSIONS,
        ),
        None => {
            let mut response = page_response("text/plain; charset=utf-8", Body::from("not found"));
            *response.status_mut() = StatusCode::NOT_FOUND;
            response
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::borrow::Cow;
    use std::collections::HashMap;

    struct Files(HashMap<&'static str, &'static str>);

    impl super::super::Assets for Files {
        fn get(&self, path: &str) -> Option<Cow<'static, [u8]>> {
            self.0.get(path).map(|text| Cow::Borrowed(text.as_bytes()))
        }
    }

    const WEB_PAGE: &str = include_str!("../../../../web/public/claim.html");
    const WEB_STYLE: &str = include_str!("../../../../web/public/landing/claim.css");
    const WEB_SCRIPT: &str = include_str!("../../../../web/public/landing/claim.js");

    fn files(page: &'static str, style: &'static str, script: &'static str) -> Files {
        Files(HashMap::from([
            (PAGE, page),
            (STYLE, style),
            (SCRIPT, script),
        ]))
    }

    #[test]
    fn the_web_clients_landing_page_is_one_document_that_runs_only_its_own_style_and_script() {
        let shell = compose(&files(WEB_PAGE, WEB_STYLE, WEB_SCRIPT))
            .expect("the web client's files compose");
        assert!(shell.html.contains(&format!("<style>{WEB_STYLE}</style>")));
        assert!(shell
            .html
            .contains(&format!("<script>{WEB_SCRIPT}</script>")));
        assert!(!shell.html.contains("/landing/"), "it loads no other path");
        assert!(shell.policy.starts_with("default-src 'none'; "));
        assert!(shell
            .policy
            .contains(&format!("script-src {};", hash_source(WEB_SCRIPT))));
        assert!(shell
            .policy
            .contains(&format!("style-src {};", hash_source(WEB_STYLE))));
    }

    #[test]
    fn a_build_without_a_file_or_a_tag_or_with_a_text_that_would_close_its_element_has_no_page() {
        assert!(compose(&Files(HashMap::from([
            (PAGE, WEB_PAGE),
            (STYLE, WEB_STYLE)
        ])))
        .is_none());
        assert!(compose(&Files(HashMap::from([
            (PAGE, WEB_PAGE),
            (SCRIPT, WEB_SCRIPT)
        ])))
        .is_none());
        assert!(compose(&Files(HashMap::from([
            (STYLE, WEB_STYLE),
            (SCRIPT, WEB_SCRIPT)
        ])))
        .is_none());
        assert!(compose(&files("<html><body></body></html>", WEB_STYLE, WEB_SCRIPT)).is_none());
        assert!(
            compose(&files(SCRIPT_TAG, WEB_STYLE, WEB_SCRIPT)).is_none(),
            "no style tag"
        );
        assert!(
            compose(&files(STYLE_TAG, WEB_STYLE, WEB_SCRIPT)).is_none(),
            "no script tag"
        );
        assert!(compose(&files(WEB_PAGE, WEB_STYLE, "x = '</script><script>evil()'")).is_none());
        assert!(compose(&files(
            WEB_PAGE,
            "a{}</style><script>evil()</script>",
            WEB_SCRIPT
        ))
        .is_none());
    }

    #[test]
    fn a_tag_that_appears_twice_is_no_page() {
        const TWICE: &str = "<link rel=\"stylesheet\" href=\"/landing/claim.css\" /><link rel=\"stylesheet\" href=\"/landing/claim.css\" /><script src=\"/landing/claim.js\"></script>";
        assert!(compose(&files(TWICE, WEB_STYLE, WEB_SCRIPT)).is_none());
    }
}
