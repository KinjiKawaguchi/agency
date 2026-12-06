//! The owner's plugin routes for the integration tests: alice's org `acme` in units, and her calls behind Access.
use super::guests::call;
use super::{put_org_in_units, Running};
use reqwest::Method;
use serde_json::{json, Value};

pub const OWNER: &str = "alice@example.com";

/// The org in units: `product` at the top with alice, and `units` under it.
pub fn in_units(alice: &Running, units: &[&str]) {
    let mut written = vec![json!({ "id": "product", "label": "Product", "head": "alice" })];
    written.extend(units.iter().map(|unit| {
        let team = (*unit == "app").then(|| json!({ "node": alice.url() }));
        let mut one = json!({ "id": unit, "label": unit, "parent": "product" });
        if let Some(team) = team {
            one["team"] = team;
        }
        one
    }));
    put_org_in_units(
        alice,
        json!(written),
        json!([]),
        &[("alice", "product")],
        "product",
    );
}

/// The owner's call. A write with no body of its own (`on`, `off`) carries `{}`, since every write is JSON.
pub async fn owner(
    alice: &Running,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> (u16, Value) {
    let body = body.or_else(|| (method == Method::POST).then(|| json!({})));
    call(alice, method, path, OWNER, body).await
}

pub fn entry<'a>(list: &'a Value, plugin: &str) -> &'a Value {
    list["plugins"]
        .as_array()
        .unwrap()
        .iter()
        .find(|one| one["id"] == plugin)
        .unwrap()
}
