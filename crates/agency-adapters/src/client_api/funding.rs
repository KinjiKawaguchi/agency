//! The owner's view of the funding of every node the account works on (docs/protocol.md, "Funding read by another
//! node"): this node's sources and each other node's answer to this node's signed read, or why it shows nothing.
//! Owner-only, a read too: it says which nodes the owner works on.
use super::{json_response, refuse, ClientApi, Route, Shared};
use agency_core::config::Tool;
use agency_core::funding_forecast::{forecast_of_node, Ask};
use agency_core::funding_overview::funding_overview;
use agency_proto::clock::Duration;
use axum::extract::Query;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use std::sync::Arc;

const FUNDING: &str = "/api/funding";
const FORECAST: &str = "/api/funding/forecast";

/// The routes below.
pub(super) const ROUTES: &[Route] = &[
    Route::get(FUNDING)
        .reported()
        .owner_only("only the node's owner may read the nodes' funding"),
    Route::get(FORECAST)
        .reported()
        .owner_only("only the node's owner may read the nodes' funding"),
];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new()
        .route(FUNDING, get(get_funding))
        .route(FORECAST, get(get_forecast))
}

/// The most hours back a forecast's rate looks: the whole window.
const MOST_HOURS: i64 = 168;

/// What the query asks: `tool` (`claude` or `codex`), `hours` (1 to 168, default 6), and `running=<source>=<n>` once for each source.
fn asked(query: &[(String, String)]) -> Result<Ask, String> {
    let mut ask = Ask::default();
    for (name, value) in query {
        match name.as_str() {
            "tool" => {
                ask.tool = Some(match value.as_str() {
                    "claude" => Tool::Claude,
                    "codex" => Tool::Codex,
                    _ => return Err("tool is claude or codex".into()),
                });
            }
            "hours" => {
                let hours: i64 = value.parse().map_err(|_| "hours must be a number")?;
                if !(1..=MOST_HOURS).contains(&hours) {
                    return Err(format!("hours is from 1 to {MOST_HOURS}"));
                }
                ask.lookback = Duration::hours(hours);
            }
            "running" => {
                let (source, count) = value.split_once('=').ok_or("running is <source>=<n>")?;
                let count: u32 = count.parse().map_err(|_| "running is <source>=<n>")?;
                if ask.running.insert(source.to_owned(), count).is_some() {
                    return Err(format!("running names \"{source}\" twice"));
                }
            }
            _ => {
                return Err(format!(
                    "no query \"{}\" here",
                    agency_proto::org::printable(name)
                ))
            }
        }
    }
    Ok(ask)
}

/// Each source's rate and where it goes: `GET /api/funding/forecast` (docs/protocol.md, "Funding forecast").
async fn get_forecast(api: Shared, Query(query): Query<Vec<(String, String)>>) -> Response {
    let ask = match asked(&query) {
        Ok(ask) => ask,
        Err(reason) => return refuse(StatusCode::BAD_REQUEST, &reason),
    };
    match forecast_of_node(&api.node, &ask).await {
        Ok(forecast) => json_response(StatusCode::OK, &forecast),
        Err(reason) => refuse(StatusCode::BAD_REQUEST, &reason),
    }
}

async fn get_funding(api: Shared) -> Response {
    json_response(StatusCode::OK, &funding_overview(&api.node).await)
}
