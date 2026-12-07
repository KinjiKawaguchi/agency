//! The owner's plugin routes ("Plugins" in docs/protocol.md, "The routes"): the list of what `config.json` makes
//! available, the switches, the attachments to units, and the panels of a unit and the marks of an org. The owner's
//! alone, a read too, since what a plugin reads is business data. A request names a plugin by its id; the use cases are
//! `agency_core::plugins`.
use super::{json_body, parse_id, respond, ClientApi, Route, Shared};
use agency_core::plugins;
use agency_proto::plugin::{Language, PluginAttachInput, MIN_KEY_CHARS};
use axum::body::Bytes;
use axum::extract::{Path, Query};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use axum::Router;
use std::collections::HashMap;
use std::sync::Arc;

const LIST: &str = "/api/plugins";
const ON: &str = "/api/plugins/{plugin}/on";
const OFF: &str = "/api/plugins/{plugin}/off";
const ATTACHMENT: &str = "/api/orgs/{org}/units/{unit}/plugins/{plugin}";
const ORG_PLUGINS: &str = "/api/orgs/{org}/plugins";
const UNIT_PLUGINS: &str = "/api/orgs/{org}/units/{unit}/plugins";
const OWNER_ONLY: &str = "only the node's owner reads and changes its plugins";

pub(super) const ROUTES: &[Route] = &[
    Route::get(LIST).owner_only(OWNER_ONLY),
    Route::post(ON).owner_only(OWNER_ONLY),
    Route::post(OFF).owner_only(OWNER_ONLY),
    Route::put(ATTACHMENT).owner_only(OWNER_ONLY),
    Route::delete(ATTACHMENT).owner_only(OWNER_ONLY),
    Route::get(ORG_PLUGINS).owner_only(OWNER_ONLY),
    Route::get(UNIT_PLUGINS).owner_only(OWNER_ONLY),
];

pub(super) fn routes() -> Router<Arc<ClientApi>> {
    Router::new()
        .route(LIST, get(get_list))
        .route(ON, post(post_on))
        .route(OFF, post(post_off))
        .route(ATTACHMENT, put(put_attachment).delete(delete_attachment))
        .route(ORG_PLUGINS, get(get_org_plugins))
        .route(UNIT_PLUGINS, get(get_unit_plugins))
}

/// Whether the variable `env` of the node's process holds a key: set, and long enough to be passed.
fn is_key_set(env: &str) -> bool {
    std::env::var(env).is_ok_and(|value| value.chars().count() >= MIN_KEY_CHARS)
}

async fn get_list(api: Shared) -> Response {
    respond(plugins::list(&api.node, &is_key_set))
}

async fn post_on(api: Shared, Path(plugin): Path<String>) -> Response {
    switch(&api, &plugin, true).await
}

async fn post_off(api: Shared, Path(plugin): Path<String>) -> Response {
    switch(&api, &plugin, false).await
}

/// The body, if any, is not read: the path says it all.
async fn switch(api: &ClientApi, plugin: &str, is_on: bool) -> Response {
    let plugin = match parse_id(plugin) {
        Ok(plugin) => plugin,
        Err(error) => return respond::<()>(Err(error)),
    };
    respond(plugins::switch(&api.node, &plugin, is_on, &is_key_set).await)
}

async fn put_attachment(
    api: Shared,
    Path((org, unit, plugin)): Path<(String, String, String)>,
    bytes: Bytes,
) -> Response {
    let parsed = (|| {
        let input: PluginAttachInput = json_body(&bytes, "plugin attachment")?;
        Ok((parse_id(&org)?, parse_id(&unit)?, parse_id(&plugin)?, input))
    })();
    let (org, unit, plugin, input) = match parsed {
        Ok(parsed) => parsed,
        Err(error) => return respond::<()>(Err(error)),
    };
    respond(plugins::attach(&api.node, &org, &unit, &plugin, input).await)
}

async fn delete_attachment(
    api: Shared,
    Path((org, unit, plugin)): Path<(String, String, String)>,
) -> Response {
    let parsed = (|| Ok((parse_id(&org)?, parse_id(&unit)?, parse_id(&plugin)?)))();
    let (org, unit, plugin) = match parsed {
        Ok(parsed) => parsed,
        Err(error) => return respond::<()>(Err(error)),
    };
    match plugins::detach(&api.node, &org, &unit, &plugin).await {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(error) => respond::<()>(Err(error)),
    }
}

async fn get_org_plugins(api: Shared, Path(org): Path<String>) -> Response {
    match parse_id(&org) {
        Ok(org) => respond(plugins::org_plugins(&api.node, &org)),
        Err(error) => respond::<()>(Err(error)),
    }
}

async fn get_unit_plugins(
    api: Shared,
    Path((org, unit)): Path<(String, String)>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let language = Language::from_query(query.get("lang").map(String::as_str));
    match (|| Ok((parse_id(&org)?, parse_id(&unit)?)))() {
        Ok((org, unit)) => respond(plugins::unit_plugins(&api.node, &org, &unit, language)),
        Err(error) => respond::<()>(Err(error)),
    }
}
