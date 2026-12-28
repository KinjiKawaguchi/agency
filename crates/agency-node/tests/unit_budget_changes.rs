//! A unit's weekly budget asked for by the owner's app (agency#1679, docs/protocol.md, "A unit's budget, from the owner's
//! client"): held for `agency root-sign` when the root key asks for presence, signed at once when it does not, checked
//! again at signing, worded with the old and the new budget, and answered with the units left given more than they
//! have, which is told and never refused. Alice's node is behind Access, with carol as a guest.
mod common;

use agency_core::pending_root::{self, MOST_HELD_AIMS_PER_ORG};
use agency_core::unit_budget_changes::{self, UnitBudgetAnswer, UnitBudgetChange};
use agency_core::units::set_budgets;
use agency_core::ErrorKind;
use agency_proto::org::{Allocation, TeamPlan};
use agency_proto::refusal::RefusalCode;
use agency_proto::root_change::RootAnswer;
use agency_proto::Id;
use common::access::{access_token, PUBLIC_HOST};
use common::guests::{with_guest, CAROL};
use common::{id, put_org_in_units, Running, TOKEN};
use reqwest::Method;
use serde_json::{json, Value};

const OWNER: &str = "alice@example.com";

/// product ("Product") > app ("App", a team, here), web ("Web") and studio ("Studio"), written in units, with no budget;
/// carol a guest.
async fn alice_in_units() -> Running {
    let (alice, _) = with_guest().await;
    put_org_in_units(
        &alice,
        units(&alice, "App"),
        json!([]),
        &[("alice", "product")],
        "product",
    );
    alice
}

fn units(alice: &Running, app_label: &str) -> Value {
    json!([
        { "id": "product", "label": "Product", "head": "alice" },
        { "id": "app", "label": app_label, "parent": "product", "team": { "node": alice.url() } },
        { "id": "web", "label": "Web", "parent": "product" },
        { "id": "studio", "label": "Studio", "parent": "product" },
    ])
}

fn body(alice: &Running) -> agency_proto::OrgDefinition {
    alice
        .node
        .store()
        .load_org(&id("acme"))
        .unwrap()
        .unwrap()
        .body
}

fn budget_of(alice: &Running, unit: &str) -> Option<u32> {
    body(alice).unit_budget(&id(unit))
}

/// Sets budgets on the terminal, as `agency unit-budget` does.
fn given(alice: &Running, entries: &[(&str, u32)]) {
    let budgets: Vec<(Id, Option<u32>)> = entries
        .iter()
        .map(|(unit, usd)| (id(unit), Some(*usd)))
        .collect();
    set_budgets(&alice.node, &id("acme"), budgets).unwrap();
}

fn set(unit: &str, usd: u32) -> UnitBudgetChange {
    UnitBudgetChange {
        unit: id(unit),
        weekly_budget_usd: Some(usd),
    }
}

fn clear(unit: &str) -> UnitBudgetChange {
    UnitBudgetChange {
        unit: id(unit),
        weekly_budget_usd: None,
    }
}

fn request(alice: &Running, change: UnitBudgetChange) -> agency_core::Result<UnitBudgetAnswer> {
    unit_budget_changes::request(&alice.node, &id("acme"), change)
}

fn pending(answered: UnitBudgetAnswer) -> String {
    match answered.answer {
        RootAnswer::Pending(held) => held.pending,
        RootAnswer::Signed(_) => panic!("signed at once, wanted held"),
    }
}

fn held_ids(alice: &Running) -> Vec<String> {
    pending_root::waiting(&alice.node)
        .unwrap()
        .into_iter()
        .map(|one| one.id)
        .collect()
}

async fn sign_all(alice: &Running) -> pending_root::SignRun {
    pending_root::sign_held(&alice.node, &id("acme"), &held_ids(alice))
        .await
        .unwrap()
}

fn plan_app(alice: &Running) {
    let allocation = Allocation {
        new_feature: 100,
        improvement: 0,
        maintenance: 0,
        debt: 0,
        incident: 0,
    };
    let plan = TeamPlan::new(allocation, 120);
    agency_core::departments::plan_team(&alice.node, &id("acme"), &id("app"), Some(plan)).unwrap();
}

#[tokio::test]
async fn with_a_root_key_that_asks_for_presence_a_budget_is_held_named_and_signed_by_root_sign() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    let before = body(&alice).version;
    let handle = pending(request(&alice, set("web", 500)).unwrap());
    assert_eq!(
        body(&alice).version,
        before,
        "nothing is signed by the request"
    );
    assert_eq!(held_ids(&alice), [handle]);
    assert!(
        alice.root_keys.prompts().is_empty(),
        "no prompt for a request"
    );

    let run = sign_all(&alice).await;
    assert_eq!(run.signed.len(), 1, "{:?}", run.dropped);
    assert_eq!(
        alice.root_keys.prompts(),
        [r#"Sign 1 change for acme: set the weekly budget of unit "Web" to 500 USD"#]
    );
    assert_eq!(body(&alice).version, before + 1);
    assert_eq!(budget_of(&alice, "web"), Some(500));
}

#[tokio::test]
async fn a_budget_is_changed_and_taken_away_with_prompts_that_name_the_old_and_the_new() {
    let alice = alice_in_units().await;
    given(&alice, &[("web", 500)]);
    alice.root_keys.ask_presence(true);
    pending(request(&alice, set("web", 800)).unwrap());
    sign_all(&alice).await;
    assert_eq!(budget_of(&alice, "web"), Some(800));
    pending(request(&alice, clear("web")).unwrap());
    sign_all(&alice).await;
    assert_eq!(budget_of(&alice, "web"), None);
    assert_eq!(
        alice.root_keys.prompts(),
        [
            r#"Sign 1 change for acme: change the weekly budget of unit "Web" from 500 USD to 800 USD"#,
            r#"Sign 1 change for acme: take the weekly budget of 800 USD off unit "Web""#,
        ]
    );
}

#[tokio::test]
async fn a_root_key_that_asks_for_nothing_signs_the_version_at_once() {
    let alice = alice_in_units().await;
    let before = body(&alice).version;
    let answered = request(&alice, set("web", 300)).unwrap();
    let RootAnswer::Signed(doc) = answered.answer else {
        panic!("wanted a signed version")
    };
    assert_eq!(doc.body.version, before + 1);
    assert_eq!(budget_of(&alice, "web"), Some(300));
    assert!(answered.exceeded.is_empty());
    assert!(held_ids(&alice).is_empty());
}

#[tokio::test]
async fn the_same_request_again_while_one_waits_answers_the_same_handle() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    let first = pending(request(&alice, set("web", 300)).unwrap());
    let again = pending(request(&alice, set("web", 300)).unwrap());
    assert_eq!(first, again);
    let other = pending(request(&alice, set("web", 301)).unwrap());
    assert_ne!(first, other);
    let cleared = pending(request(&alice, set("studio", 300)).unwrap());
    assert_ne!(first, cleared, "another unit is another change");
    assert_eq!(held_ids(&alice).len(), 3);
}

/// Budgets given below that pass a unit's own are told in `exceeded`, for the unit changed and the one above it, and
/// the change is made all the same.
#[tokio::test]
async fn units_given_more_than_they_have_are_told_and_the_change_is_made() {
    let alice = alice_in_units().await;
    given(&alice, &[("product", 1000), ("studio", 300)]);
    let within = request(&alice, set("web", 700)).unwrap();
    assert!(within.exceeded.is_empty(), "1000 given of 1000");

    let over = request(&alice, set("web", 800)).unwrap();
    assert_eq!(
        over.exceeded,
        [id("product")],
        "the unit above, given 1100 of 1000"
    );
    assert!(matches!(over.answer, RootAnswer::Signed(_)));
    assert_eq!(budget_of(&alice, "web"), Some(800), "made all the same");

    let lowered = request(&alice, set("product", 900)).unwrap();
    assert_eq!(
        lowered.exceeded,
        [id("product")],
        "the unit changed, now below what it gave"
    );
    assert_eq!(budget_of(&alice, "product"), Some(900));

    let taken = request(&alice, clear("product")).unwrap();
    assert!(
        taken.exceeded.is_empty(),
        "a unit with no budget gives nothing over it"
    );

    alice.root_keys.ask_presence(true);
    given(&alice, &[("product", 1000)]);
    let held = request(&alice, set("studio", 900)).unwrap();
    assert_eq!(held.exceeded, [id("product")], "told while it is held too");
    pending(held);
}

#[tokio::test]
async fn a_request_the_definition_cannot_take_is_refused_at_once_with_its_reason() {
    let alice = alice_in_units().await;
    given(&alice, &[("web", 300)]);
    plan_app(&alice);
    alice.root_keys.ask_presence(true);
    let refused = |change| request(&alice, change).unwrap_err();
    let same = refused(set("web", 300));
    assert_eq!(same.kind, ErrorKind::Conflict, "the budget it has");
    assert_eq!(same.code, Some(RefusalCode::BudgetAlreadySet));
    assert!(same.message.contains("already has"), "{}", same.message);
    let none = refused(clear("studio"));
    assert_eq!(none.kind, ErrorKind::Conflict, "no budget to take away");
    assert_eq!(none.code, Some(RefusalCode::BudgetNotSet));
    assert!(
        none.message.contains("has no weekly budget"),
        "{}",
        none.message
    );
    let planned = refused(set("app", 50));
    assert_eq!(planned.kind, ErrorKind::Conflict, "a unit with a plan");
    assert!(planned.message.contains("team-plan"), "{}", planned.message);
    let no_unit = refused(set("nonesuch", 5));
    assert_eq!(no_unit.kind, ErrorKind::NotFound);
    let too_much = refused(set("web", agency_proto::org::MAX_WEEKLY_BUDGET_USD + 1));
    assert_eq!(too_much.kind, ErrorKind::BadRequest);
    assert!(held_ids(&alice).is_empty(), "nothing held");
}

#[tokio::test]
async fn an_org_written_with_departments_has_no_unit_budget_to_ask_for() {
    let (alice, _) = common::alice().await;
    let refused = request(&alice, set("app", 5)).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::NotFound);
}

#[tokio::test]
async fn a_node_that_does_not_hold_the_root_key_takes_no_budget_change() {
    let (alice, _) = common::alice().await;
    let bob = common::joined_bob(&alice).await;
    let refused = unit_budget_changes::request(&bob.node, &id("acme"), set("app", 5)).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert!(
        refused.message.contains("does not hold the root key"),
        "{}",
        refused.message
    );
}

#[tokio::test]
async fn a_held_change_is_checked_again_when_it_is_signed() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    pending(request(&alice, set("app", 50)).unwrap());
    pending(request(&alice, set("web", 60)).unwrap());
    // The owner gives app a plan on the terminal while the first waits: it is dropped, the second is signed.
    alice.root_keys.ask_presence(false);
    plan_app(&alice);
    alice.root_keys.ask_presence(true);
    let run = sign_all(&alice).await;
    assert_eq!(run.signed.len(), 1);
    assert!(
        run.dropped[0].1.contains("team-plan"),
        "{}",
        run.dropped[0].1
    );
    assert_eq!(budget_of(&alice, "app"), Some(120), "the plan's");
    assert_eq!(budget_of(&alice, "web"), Some(60));
}

/// The held change `handle` as its file is.
fn held_file(alice: &Running, handle: &str) -> pending_root::PendingRootChange {
    let all = alice.node.store().pending_roots().unwrap();
    all.into_iter().find(|one| one.id == handle).unwrap()
}

/// A run of `agency root-sign` that stops after the version is kept and before the held change is settled: here the
/// version cannot be queued for the other team's node (the outbox cannot be written), so `sign_held` ends at that point,
/// as a node that stopped there would. The change is read as signed, so a later run does not sign it again, even once a
/// command has taken the budget back to what it was (TLC's counterexample to `AppliedOnce` in spec/owner-changes).
#[tokio::test]
async fn a_change_whose_version_is_out_is_not_signed_again_after_a_stop_before_it_was_settled() {
    use std::os::unix::fs::PermissionsExt;
    let (alice, _) = with_guest().await;
    put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } },
            { "id": "site", "label": "Site", "parent": "product", "team": { "node": "https://bob.example" } },
            { "id": "web", "label": "Web", "parent": "product" },
        ]),
        json!([]),
        &[("alice", "product")],
        "product",
    );
    // bob's node lists every capability, so the version may be signed and is queued for it.
    let at = agency_proto::clock::format(alice.node.now());
    let bob = agency_core::peer_about::PeerAbout {
        about: Some(agency_proto::about::About::of_release("0.2.0")),
        read_at: Some(at.clone()),
        tried_at: at,
        ..agency_core::peer_about::PeerAbout::default()
    };
    let abouts = std::collections::BTreeMap::from([("https://bob.example".to_owned(), bob)]);
    alice
        .node
        .store()
        .save_peer_abouts(&id("acme"), &abouts)
        .unwrap();
    alice.root_keys.ask_presence(true);
    let handle = pending(request(&alice, set("web", 50)).unwrap());
    let version = body(&alice).version;
    let outbox = alice.data_dir().join("outbox");
    std::fs::create_dir_all(&outbox).unwrap();
    std::fs::set_permissions(&outbox, std::fs::Permissions::from_mode(0o555)).unwrap();
    let stopped =
        pending_root::sign_held(&alice.node, &id("acme"), std::slice::from_ref(&handle)).await;
    std::fs::set_permissions(&outbox, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert!(stopped.is_err(), "the run ends before it settles");
    assert_eq!(body(&alice).version, version + 1, "the version is kept");
    assert_eq!(budget_of(&alice, "web"), Some(50));
    assert!(held_ids(&alice).is_empty(), "it is signed, not waiting");
    alice.root_keys.ask_presence(false);
    set_budgets(&alice.node, &id("acme"), vec![(id("web"), None)]).unwrap();
    alice.root_keys.ask_presence(true);
    let again = pending_root::sign_held(&alice.node, &id("acme"), std::slice::from_ref(&handle))
        .await
        .unwrap();
    assert!(again.signed.is_empty());
    assert_eq!(budget_of(&alice, "web"), None, "the command's");
    assert_eq!(
        body(&alice).version,
        version + 2,
        "the command's version only"
    );
    assert!(
        pending_root::refuse(&alice.node, &handle).is_err(),
        "a signed change is not refused"
    );
}

/// A mark names a version only with its digest: a node that stopped before the version was published, and a version a
/// command wrote later under the same number, leave the change waiting, and it is signed as any other.
#[tokio::test]
async fn a_mark_whose_version_was_never_published_leaves_the_change_waiting() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    let handle = pending(request(&alice, set("app", 50)).unwrap());
    let next = body(&alice).version + 1;
    let stopped = pending_root::PendingRootChange {
        signing: Some(pending_root::SigningMark {
            version: next,
            digest: "a version that was never published".into(),
        }),
        ..held_file(&alice, &handle)
    };
    alice.node.store().put_pending_root(&stopped).unwrap();
    assert_eq!(held_ids(&alice), vec![handle.clone()]);
    alice.root_keys.ask_presence(false);
    given(&alice, &[("web", 70)]);
    alice.root_keys.ask_presence(true);
    assert_eq!(
        body(&alice).version,
        next,
        "a command wrote the version the mark names"
    );
    assert_eq!(
        held_ids(&alice),
        vec![handle],
        "another version under the same number"
    );
    assert_eq!(sign_all(&alice).await.signed.len(), 1);
    assert_eq!(budget_of(&alice, "app"), Some(50));
}

/// A mark names a version this node kept and cannot read: whether the change was signed is not known, so it is not
/// listed as waiting, not refused (a refused change is dropped, and it may have been signed), and not signed again.
#[tokio::test]
async fn a_change_whose_marked_version_cannot_be_read_is_neither_listed_refused_nor_dropped() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    let handle = pending(request(&alice, set("app", 50)).unwrap());
    let marked = body(&alice).version;
    let held = pending_root::PendingRootChange {
        signing: Some(pending_root::SigningMark {
            version: marked,
            digest: "the digest of the version".into(),
        }),
        ..held_file(&alice, &handle)
    };
    alice.node.store().put_pending_root(&held).unwrap();
    let path = alice
        .data_dir()
        .join("orgs/acme.history")
        .join(format!("{marked:06}.json"));
    std::fs::write(&path, "{ not a version").unwrap();

    let listed = pending_root::waiting(&alice.node).unwrap_err();
    let refused = pending_root::refuse(&alice.node, &handle).unwrap_err();

    for error in [listed, refused] {
        assert!(error.message.contains("could not be read"), "{error:?}");
    }
    assert_eq!(
        held_file(&alice, &handle).id,
        handle,
        "the held change stays"
    );
}

/// A unit's label is text someone wrote: it stays inside its quotes in the presence prompt and cannot read as a change.
#[tokio::test]
async fn a_crafted_unit_label_stays_inside_its_quotes_in_the_prompt() {
    let alice = alice_in_units().await;
    let crafted = "App\" to 1 USD; take the weekly budget off unit \"Web\u{202e}";
    put_org_in_units(
        &alice,
        units(&alice, crafted),
        json!([]),
        &[("alice", "product")],
        "product",
    );
    alice.root_keys.ask_presence(true);
    pending(request(&alice, set("app", 40)).unwrap());
    sign_all(&alice).await;
    assert_eq!(
        alice.root_keys.prompts(),
        [
            r#"Sign 1 change for acme: set the weekly budget of unit "App\" to 1 USD; take the weekly budget off unit \"Web?" to 40 USD"#
        ]
    );
}

/// Budget changes share the aims' and targets' limit of their own: a process on this machine that the node serves as
/// its owner fills those places and none that a join or a device change needs.
#[tokio::test]
async fn budget_changes_share_the_limit_of_the_owners_app() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    for usd in 0..MOST_HELD_AIMS_PER_ORG {
        pending(request(&alice, set("web", 1 + usd as u32)).unwrap());
    }
    let refused = request(&alice, set("web", 999)).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert!(
        refused
            .message
            .contains("too many changes from the owner's app"),
        "{}",
        refused.message
    );
    let key = agency_proto::AccountKey::from_seed([0x41; 32]);
    agency_core::devices::add_device_kept(&alice.node, "Phone", &key.public(), None, None)
        .await
        .unwrap();
    assert_eq!(
        held_ids(&alice).len(),
        MOST_HELD_AIMS_PER_ORG + 1,
        "a device change is still held"
    );
}

/// Gives the org a unit on `http://ext.example`, a node read lately whose `about` does not list `unitBudgets`: it would
/// refuse a version that carries a unit's budget.
fn with_a_node_that_cannot_read_unit_budgets(alice: &Running) {
    use agency_core::peer_about::PeerAbout;
    use agency_proto::about::{About, Capability};
    let url = "http://ext.example";
    let mut about = About::of_release("0.2.0");
    about
        .capabilities
        .retain(|name| name != Capability::UnitBudgets.name());
    let at = agency_proto::clock::format(alice.node.now());
    let entry = PeerAbout {
        about: Some(about),
        read_at: Some(at.clone()),
        tried_at: at,
        ..PeerAbout::default()
    };
    let abouts = std::collections::BTreeMap::from([(url.to_owned(), entry)]);
    alice
        .node
        .store()
        .save_peer_abouts(&id("acme"), &abouts)
        .unwrap();
    let mut units = units(alice, "App");
    units
        .as_array_mut()
        .unwrap()
        .push(json!({ "id": "ext", "label": "Ext", "parent": "product", "team": { "node": url } }));
    put_org_in_units(alice, units, json!([]), &[("alice", "product")], "product");
}

/// The request is refused at once, as `agency unit-budget` refuses it, and names the capability.
#[tokio::test]
async fn a_budget_is_refused_while_a_node_of_the_org_cannot_read_unit_budgets() {
    let alice = alice_in_units().await;
    with_a_node_that_cannot_read_unit_budgets(&alice);
    alice.root_keys.ask_presence(true);
    let refused = request(&alice, set("web", 40)).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert!(
        refused.message.contains("unitBudgets"),
        "{}",
        refused.message
    );
    assert!(held_ids(&alice).is_empty());
}

/// A node that the org gains while a change waits, and that does not list `unitBudgets`, makes it fail at signing.
#[tokio::test]
async fn a_held_budget_is_checked_for_the_nodes_of_the_org_again_when_it_is_signed() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    pending(request(&alice, set("web", 40)).unwrap());
    with_a_node_that_cannot_read_unit_budgets(&alice);
    let run = sign_all(&alice).await;
    assert!(run.signed.is_empty());
    assert!(
        run.dropped[0].1.contains("unitBudgets"),
        "{}",
        run.dropped[0].1
    );
}

// The routes.

async fn call(running: &Running, path: &str, email: &str, body: Option<Value>) -> (u16, Value) {
    let method = if body.is_some() {
        Method::POST
    } else {
        Method::GET
    };
    let mut request = reqwest::Client::new()
        .request(method, format!("{}{path}", running.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header("cf-access-jwt-assertion", access_token(email, |_| {}))
        .header("x-agency-token", TOKEN);
    if let Some(body) = body {
        request = request.json(&body);
    }
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    (status, response.json().await.unwrap_or(Value::Null))
}

const SET: &str = "/api/orgs/acme/units/web/budget";
const CLEAR: &str = "/api/orgs/acme/units/web/budget/clear";

#[tokio::test]
async fn the_owner_asks_over_the_route_and_gets_the_handle_and_sees_the_change() {
    let alice = alice_in_units().await;
    given(&alice, &[("product", 100)]);
    alice.root_keys.ask_presence(true);
    let (status, answer) = call(&alice, SET, OWNER, Some(json!({ "weeklyBudgetUsd": 500 }))).await;
    assert_eq!(status, 202, "{answer}");
    let handle = answer["pending"].as_str().unwrap().to_owned();
    assert_eq!(held_ids(&alice), std::slice::from_ref(&handle));
    assert!(
        answer["message"].as_str().unwrap().contains("root-sign"),
        "{answer}"
    );
    assert_eq!(answer["exceeded"], json!(["product"]), "500 given of 100");

    let (status, me) = call(&alice, "/api/me", OWNER, None).await;
    assert_eq!(status, 200, "{me}");
    let change = &me["rootChanges"][0];
    assert_eq!(change["id"], handle.as_str());
    assert_eq!(change["kind"], "setUnitBudget");
    assert_eq!(change["member"], "alice");
    assert_eq!(
        (&change["unit"], &change["weeklyBudgetUsd"]),
        (&json!("web"), &json!(500))
    );
    for absent in ["team", "epic", "kpi", "value", "by"] {
        assert!(change.get(absent).is_none(), "{absent}: {change}");
    }

    // The terminal signs while the request waits, so that there is a budget to ask to take away.
    alice.root_keys.ask_presence(false);
    given(&alice, &[("web", 70)]);
    alice.root_keys.ask_presence(true);
    let (status, answer) = call(&alice, CLEAR, OWNER, Some(json!({}))).await;
    assert_eq!(status, 202, "{answer}");
    assert_eq!(answer["exceeded"], json!([]));
    let (_, me) = call(&alice, "/api/me", OWNER, None).await;
    let cleared = &me["rootChanges"][1];
    assert_eq!(cleared["kind"], "clearUnitBudget");
    assert_eq!(cleared["unit"], "web");
    assert!(cleared.get("weeklyBudgetUsd").is_none(), "{cleared}");
}

#[tokio::test]
async fn over_the_route_a_root_key_that_asks_for_nothing_answers_the_version() {
    let alice = alice_in_units().await;
    let before = body(&alice).version;
    let (status, answer) = call(&alice, SET, OWNER, Some(json!({ "weeklyBudgetUsd": 40 }))).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        answer,
        json!({ "org": "acme", "unit": "web", "version": before + 1, "exceeded": [] })
    );
}

#[tokio::test]
async fn nobody_but_the_owner_changes_a_budget_and_the_refusal_says_nothing_of_the_org() {
    let alice = alice_in_units().await;
    given(&alice, &[("web", 70)]);
    alice.root_keys.ask_presence(true);
    for (path, body) in [(SET, json!({ "weeklyBudgetUsd": 40 })), (CLEAR, json!({}))] {
        let (status, answer) = call(&alice, path, CAROL, Some(body.clone())).await;
        assert_eq!(status, 403, "{path}: {answer}");
        assert!(!answer.to_string().contains("web"), "{answer}");
        let (status, _) = call(&alice, path, "dave@example.com", Some(body)).await;
        assert_eq!(status, 403, "{path}: a stranger");
    }
    assert!(held_ids(&alice).is_empty());
    assert_eq!(budget_of(&alice, "web"), Some(70));
}

#[tokio::test]
async fn the_route_refuses_what_the_request_refuses_with_the_status_the_protocol_names() {
    let alice = alice_in_units().await;
    plan_app(&alice);
    let post = |path: &'static str, body: Value| call(&alice, path, OWNER, Some(body));
    assert_eq!(
        post(SET, json!({ "weeklyBudgetUsd": 40, "other": 1 }))
            .await
            .0,
        400,
        "an unknown field"
    );
    assert_eq!(
        post(SET, json!({ "weeklyBudgetUsd": "40" })).await.0,
        400,
        "a string"
    );
    assert_eq!(
        post(SET, json!({ "weeklyBudgetUsd": -1 })).await.0,
        400,
        "below zero"
    );
    assert_eq!(
        post(SET, json!({ "weeklyBudgetUsd": 1.5 })).await.0,
        400,
        "not whole"
    );
    assert_eq!(post(SET, json!({})).await.0, 400, "no budget");
    let (status, above) = post(SET, json!({ "weeklyBudgetUsd": 1_000_001 })).await;
    assert_eq!(status, 400, "above the most");
    assert_eq!(above["code"], "budgetAboveLimit");
    assert_eq!(
        post(SET, json!({})).await.1["code"],
        "invalid",
        "a body that is no budget"
    );
    assert_eq!(
        post(CLEAR, json!({ "weeklyBudgetUsd": 1 })).await.0,
        400,
        "nothing in a clear"
    );
    let (status, none) = post(CLEAR, json!({})).await;
    assert_eq!(status, 409, "no budget to take away");
    assert_eq!(none["code"], "budgetNotSet");
    let (status, answer) = call(
        &alice,
        "/api/orgs/acme/units/app/budget",
        OWNER,
        Some(json!({ "weeklyBudgetUsd": 40 })),
    )
    .await;
    assert_eq!(status, 409, "a unit with a plan");
    assert_eq!(
        answer["code"], "conflict",
        "a refusal with no reason of its own in the list says the generic code"
    );
    for path in [
        "/api/orgs/acme/units/nonesuch/budget",
        "/api/orgs/nonesuch/units/web/budget",
    ] {
        let (status, _) = call(&alice, path, OWNER, Some(json!({ "weeklyBudgetUsd": 40 }))).await;
        assert_eq!(status, 404, "{path}");
    }
}
