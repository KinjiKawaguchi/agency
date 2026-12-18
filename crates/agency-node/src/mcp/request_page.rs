//! A request's page in `ask_owner` (agency#4114): the member of an explanation that is the request's main body, with
//! its limits from `agency_proto::page::limits`, and `page_guide`, the tool that gives an agent the short guide to
//! writing one (docs/request-page-guide.md). The guide is a read: it calls no node. Before a request with a page is
//! filed, the page's scripts are checked for a loop that never ends (`crate::page_check`, agency#4642).
use super::page_check;
use super::tools::said;
use crate::page_check::PageCheck;
use agency_proto::agent_tools::{Ask, AskKind};
use agency_proto::page::{limits, Page};
use serde_json::{json, Map, Value};

pub(super) const PAGE_GUIDE: &str = "page_guide";

/// The guide the tool gives, as docs/request-page-guide.md has it.
pub(super) const GUIDE: &str = include_str!("../../../../docs/request-page-guide.md");

/// The block of the app's colour tokens, as the guide's section 2 writes it: the one `:root` rule a page starts its
/// style with.
pub(super) fn tokens() -> &'static str {
    let start = GUIDE
        .find(":root {")
        .expect("the guide holds the token block");
    let end = GUIDE[start..]
        .find("\n}")
        .expect("the token block is closed")
        + start
        + 2;
    &GUIDE[start..end]
}

/// `explanation.page`: the page and its fallback, each with its bound.
pub(super) fn schema() -> Value {
    json!({
        "type": "object",
        "description": "The request's main body as one whole HTML page, with its CSS and scripts, that the app draws in a frame of its own under your name: the body of every request but a plain question. It can run scripts, switch views (tabs, toggles, sliders, a working mock of a screen) and draw charts from data written into it. Read page_guide before writing one. The summary still says in one sentence what is to be decided.",
        "properties": {
            "html": {
                "type": "string",
                "description": format!(
                    "The whole page, up to {} characters: the decision first, the app's colour tokens only, a named place for each part worth a comment, no control that decides. It fetches nothing: data inline, images inline SVG or data: URIs, libraries only by the addresses page_guide lists. Not counted in the explanation's 30000",
                    limits::HTML
                )
            },
            "fallback": {
                "type": "string",
                "description": format!(
                    "What the page shows, in plain text, up to {} characters: the decision, the option you propose and the figures that decide. It stands for the page wherever the page is not drawn, and comes right after the summary in context when you leave context empty",
                    limits::FALLBACK
                )
            }
        },
        "required": ["html", "fallback"]
    })
}

/// The tool, as `tools/list` gives it.
pub(super) fn tool() -> Value {
    json!({
        "name": PAGE_GUIDE,
        "description": "Read the short guide to writing a request's page (explanation.page of ask_owner) before you write one: what a page can do (scripts, interactive views, charts from its own data, libraries) and two shapes that work, then the rules: put the decision first, use the app's own colour tokens only, give each part worth a comment a named place, propose without deciding, and keep to the rules the page runs under (no network, libraries from a short list only, readable with its scripts off, within the limits). It takes no arguments and calls nothing.",
        "inputSchema": { "type": "object", "properties": {} }
    })
}

/// The check of the request's page, if it has one, before the request is filed: a tool error that names each place,
/// never the page's text. A page over its limit is left to the node, which refuses it naming the limit.
pub(super) async fn check(given: &Map<String, Value>, pages: &PageCheck) -> Result<(), Value> {
    let html = given
        .get("explanation")
        .and_then(|explanation| explanation.get("page"))
        .and_then(|page| page.get("html"))
        .and_then(Value::as_str);
    let Some(html) = html.filter(|html| html.chars().count() <= limits::HTML) else {
        return Ok(());
    };
    match crate::page_check::refusal(&pages.outcome(html).await) {
        Some(refused) => Err(said(refused, true)),
        None => Ok(()),
    }
}

/// What `ask_owner` answers instead of sending a request whose page breaks the rules that a reading of it can find:
/// each problem with its line and its place, and how to fix it. None when the page has none, or when there is no page
/// (or one that does not parse, which the node refuses naming it).
pub(super) fn refusal(ask: &Ask) -> Option<String> {
    let page: Page = serde_json::from_value(ask.explanation.as_ref()?.get("page")?.clone()).ok()?;
    let problems = page_check::problems(&page, &ask.options);
    if problems.is_empty() {
        return None;
    }
    let listed: Vec<String> = problems
        .iter()
        .enumerate()
        .map(|(index, problem)| format!("{}. {}", index + 1, problem.said()))
        .collect();
    Some(format!(
        "The request was not sent: its page has {} problem{}. Fix each one and call ask_owner again; the request-page skill (or page_guide) has the rules, and page_template gives a page that keeps them.\n{}",
        problems.len(),
        if problems.len() == 1 { "" } else { "s" },
        listed.join("\n")
    ))
}

/// What `ask_owner` adds to its answer when it filed a proposal without a page.
pub(super) fn filed_note(ask: &Ask) -> Option<&'static str> {
    let has_page = ask
        .explanation
        .as_ref()
        .is_some_and(|explanation| explanation.get("page").is_some());
    (ask.kind == AskKind::Proposal && !has_page).then_some(
        "It was filed without a page. A request's body is a page by default: for your next proposal, read the request-page skill (or page_guide), start from page_template, and send the page as explanation.page.",
    )
}
