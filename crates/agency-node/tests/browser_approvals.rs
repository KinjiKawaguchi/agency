//! What a browser's key approves of an org's teams, agents and seats, on a node (docs/browser-approval.md): what the node
//! reads for the rule (the ids the org had, the seats someone is on the way to), and the way of a person into a seat that
//! a browser added, which only a key the hardware keeps, or the owner at the terminal, lets end in a member.
mod common;

use agency_core::claims::{self, ClientConfirmation};
use agency_core::draft_presence::Asker;
use agency_core::invites::{invite_for_seat, open_invites, withdraw_invite};
use agency_core::{draft_approvals, held_approvals, pending_root, ErrorKind};
use agency_proto::claim::ClaimInput;
use agency_proto::held_approval::{held_change_digest, HeldApproval};
use agency_proto::{AccountKey, Custody, Kind, OrgDefinition, Role, Signed, Timestamp};
use common::drafts::{approve, draft, listed, newest, once};
use common::{id, put_org_in_units, Running};
use serde_json::{json, Value};

const DAVE: &str = "dave@example.com";

/// Alice's org in units with approvals on: the team `app` under `product`, the group `lab` beside it, the agent `scout`.
async fn ready() -> (Running, AccountKey, AccountKey) {
    let (alice, phone, browser, _) = listed().await;
    let units = json!([
        { "id": "product", "label": "Product" },
        { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } },
        { "id": "lab", "label": "Lab" },
    ]);
    let agents = json!([{ "id": "scout", "label": "Scout", "unit": "lab" }]);
    put_org_in_units(&alice, units, agents, &[("alice", "product")], "product");
    held_approvals::set(&alice.node, &id("acme"), true).unwrap();
    (alice, phone, browser)
}

fn add(list: &'static str, entry: Value) -> impl FnOnce(&mut Value) {
    move |body| match body[list].as_array_mut() {
        Some(entries) => entries.push(entry),
        None => body[list] = json!([entry]),
    }
}

fn custody_of(alice: &Running, draft: &OrgDefinition) -> Custody {
    draft_approvals::terms(&alice.node, &id("acme"), draft, Asker::default())
        .unwrap()
        .custody
}

async fn add_seat(alice: &Running, browser: &AccountKey) {
    let seat = json!({ "id": "finance", "label": "Finance", "unit": "lab" });
    let draft = draft(alice, add("seats", seat));
    approve(alice, &draft, browser).await.unwrap();
}

fn renamed_seat(alice: &Running) -> OrgDefinition {
    draft(alice, |body| body["seats"][0]["label"] = json!("Money"))
}

/// Dave redeems a link for the seat with `key`.
async fn claim(alice: &Running, key: &AccountKey) {
    let made = claims::seat_invite(&alice.node, &id("acme"), id("finance"), DAVE).unwrap();
    let code = made.link.split("code=").nth(1).unwrap().to_owned();
    claims::redeem(
        &alice.node,
        &ClaimInput::signed(&code, key, "Firefox"),
        DAVE,
    )
    .await
    .unwrap();
}

async fn confirm(alice: &Running, key: &AccountKey) -> ClientConfirmation {
    let code = key.public().pairing_code();
    claims::confirm_from_client(&alice.node, &id("acme"), &id("finance"), &code)
        .await
        .unwrap()
}

/// Has `key`'s device approve the one change that is held.
async fn approve_held(alice: &Running, key: &AccountKey) -> agency_core::Result<u64> {
    let handle = pending_root::waiting(&alice.node).unwrap()[0].id.clone();
    let terms = held_approvals::terms(&alice.node, &id("acme"), &handle)?;
    let now = agency_proto::clock::parse(&alice.node.now_text()).unwrap();
    let at = |minutes| {
        let time = now + agency_proto::clock::Duration::minutes(minutes);
        Timestamp::parse(&agency_proto::clock::format(time)).unwrap()
    };
    let device = key.public().device_id();
    let approval = HeldApproval {
        org: terms.org.clone(),
        root: terms.root.clone(),
        account: terms.account.clone(),
        device: device.clone(),
        handle: handle.clone(),
        change: held_change_digest(&terms.change).unwrap(),
        after: terms.after,
        after_digest: terms.after_digest.clone(),
        once: once(),
        at: at(0),
        ends: at(5),
    };
    let signed = Signed::sign(Kind::HeldApproval, approval, device, key).unwrap();
    held_approvals::approve(&alice.node, &id("acme"), &handle, &signed)
        .await
        .map(|approved| approved.version)
}

/// The whole way: a browser adds a seat, a person claims it, the client's confirmation is held, no browser approves it,
/// and the phone does.
#[tokio::test]
async fn a_seat_a_browser_added_is_taken_only_with_a_key_the_hardware_keeps() {
    let (alice, phone, browser) = ready().await;
    add_seat(&alice, &browser).await;
    let dave = AccountKey::generate();
    claim(&alice, &dave).await;
    let before = newest(&alice).body.version;
    assert!(matches!(
        confirm(&alice, &dave).await,
        ClientConfirmation::Held(_)
    ));
    assert_eq!(newest(&alice).body.version, before, "nothing signed");

    let error = approve_held(&alice, &browser).await.unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden, "{error:?}");
    assert_eq!(newest(&alice).body.version, before, "nothing signed");

    assert_eq!(approve_held(&alice, &phone).await.unwrap(), before + 1);
    let body = newest(&alice).body;
    assert!(body.member(&id("finance")).is_some(), "dave is a member");
    assert!(body.seats.is_empty(), "the seat is taken");
}

/// `agency root-sign` signs the held confirmation too, with no device.
#[tokio::test]
async fn the_owner_signs_the_held_confirmation_at_the_terminal() {
    let (alice, _, browser) = ready().await;
    add_seat(&alice, &browser).await;
    let dave = AccountKey::generate();
    claim(&alice, &dave).await;
    confirm(&alice, &dave).await;
    let handle = pending_root::waiting(&alice.node).unwrap()[0].id.clone();
    let run = pending_root::sign_held(&alice.node, &id("acme"), &[handle])
        .await
        .unwrap();
    assert_eq!(run.signed.len(), 1);
    assert!(newest(&alice).body.member(&id("finance")).is_some());
}

/// With approvals off, the same confirmation is signed at once, as on any root key that asks for nothing.
#[tokio::test]
async fn with_approvals_off_the_confirmation_is_signed_at_once() {
    let (alice, _, browser) = ready().await;
    add_seat(&alice, &browser).await;
    held_approvals::set(&alice.node, &id("acme"), false).unwrap();
    let dave = AccountKey::generate();
    claim(&alice, &dave).await;
    assert!(matches!(
        confirm(&alice, &dave).await,
        ClientConfirmation::Signed(_)
    ));
    assert!(newest(&alice).body.member(&id("finance")).is_some());
}

/// The words of a held confirmation name the unit, as the version it is signed over calls it.
#[tokio::test]
async fn a_held_confirmation_names_the_unit_as_it_is_called_now() {
    let (alice, _, browser) = ready().await;
    add_seat(&alice, &browser).await;
    let dave = AccountKey::generate();
    claim(&alice, &dave).await;
    confirm(&alice, &dave).await;
    let words = |alice: &Running| {
        let held = &pending_root::waiting(&alice.node).unwrap()[0];
        let shown = held_approvals::terms(&alice.node, &id("acme"), &held.id).unwrap();
        (shown.change.what, held.named(&newest(alice).body))
    };
    let expected = |unit: &str| {
        format!(
            r#"host seat finance ("Finance") as a member of lab ("{unit}"), with device "Firefox" ({})"#,
            dave.public().device_id()
        )
    };
    let (what, named) = words(&alice);
    assert_eq!(what, expected("Lab"));
    let code = dave.public().pairing_code();
    assert_eq!(named, format!("{what} (pairing code {code})"));
    let next = draft(&alice, |body| body["units"][2]["label"] = json!("Research"));
    approve(&alice, &next, &browser).await.unwrap();
    assert_eq!(words(&alice).0, expected("Research"));
}

/// While a claim link for the seat is open, and while its claim waits, a browser does not rename it.
#[tokio::test]
async fn a_seat_with_an_open_claim_link_or_a_waiting_claim_is_not_renamed_by_a_browser() {
    let (alice, _, browser) = ready().await;
    add_seat(&alice, &browser).await;
    assert_eq!(custody_of(&alice, &renamed_seat(&alice)), Custody::Browser);
    claims::seat_invite(&alice.node, &id("acme"), id("finance"), DAVE).unwrap();
    let error = approve(&alice, &renamed_seat(&alice), &browser)
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden, "an open link: {error:?}");
    claim(&alice, &AccountKey::generate()).await;
    assert_eq!(custody_of(&alice, &renamed_seat(&alice)), Custody::Hardware);
    alice
        .clock
        .advance(agency_proto::clock::Duration::days(claims::CLAIM_DAYS));
    assert_eq!(
        custody_of(&alice, &renamed_seat(&alice)),
        Custody::Browser,
        "once the claim ended"
    );
}

/// The same for a join invite that names the seat, until it is withdrawn.
#[tokio::test]
async fn a_seat_with_an_open_join_invite_is_not_renamed_by_a_browser() {
    let (alice, _, browser) = ready().await;
    add_seat(&alice, &browser).await;
    invite_for_seat(&alice.node, &id("acme"), id("finance"), Role::Member).unwrap();
    let error = approve(&alice, &renamed_seat(&alice), &browser)
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Forbidden, "{error:?}");
    let open = open_invites(&alice.node, &id("acme")).unwrap();
    withdraw_invite(&alice.node, &id("acme"), &open[0].id)
        .await
        .unwrap();
    approve(&alice, &renamed_seat(&alice), &browser)
        .await
        .unwrap();
}

/// An agent that was removed does not come back under its id with a browser's key, though the newest version does not
/// have it; and nothing is added by a browser once a version of the org is missing here.
#[tokio::test]
async fn an_id_from_an_earlier_version_is_not_new_and_a_missing_version_makes_none_new() {
    let (alice, _, browser) = ready().await;
    let removed = draft(&alice, |body| {
        body.as_object_mut().unwrap().remove("agents");
    });
    approve(&alice, &removed, &browser).await.unwrap();
    let back = add("agents", json!({ "id": "scout", "label": "Scout" }));
    assert_eq!(custody_of(&alice, &draft(&alice, back)), Custody::Hardware);
    let other = || add("agents", json!({ "id": "writer", "label": "Writer" }));
    assert_eq!(
        custody_of(&alice, &draft(&alice, other())),
        Custody::Browser
    );
    std::fs::remove_file(alice.data_dir().join("orgs/acme.history/000002.json")).unwrap();
    assert_eq!(
        custody_of(&alice, &draft(&alice, other())),
        Custody::Hardware
    );
}
