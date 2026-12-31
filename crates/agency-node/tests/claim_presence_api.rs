//! A claim confirmed from the owner's app while the root key asks for presence: the node puts the prompt on its own
//! screen and signs once the owner allows it (docs/protocol.md, "Claim link"). Alice's node is behind Access.
mod common;

use agency_core::agent_unit_changes::apply_as_agent;
use agency_core::reorganize::Reorganization;
use agency_core::unit_changes::Sent;
use agency_core::ErrorKind;
use agency_core::{claim_presence, claims, orgs, pending_root, seats};
use agency_proto::claim::ClaimInput;
use agency_proto::clock::Duration;
use agency_proto::seat::Seat;
use agency_proto::AccountKey;
use common::agent_unit::{agent_key, delegated_on_two_nodes, take_from};
use common::claims::{owner, phone, version, with_a_waiting_claim, DAVE};
use common::{body, get, id, post, Running, TOKEN};
use reqwest::Method;
use serde_json::{json, Value};

const CONFIRM: &str = "/api/claims/acme.dave/confirm";

/// Dave's claim waiting on a node whose root key asks for presence by a prompt on the screen.
async fn with_a_key_that_prompts() -> Running {
    let alice = with_a_waiting_claim().await;
    alice.root_keys.ask_presence(true);
    alice.root_keys.prompt_on_screen(true);
    alice
}

fn code() -> Value {
    json!({ "pairingCode": phone().public().pairing_code() })
}

async fn confirm(alice: &Running) -> (u16, Value) {
    owner(alice, Method::POST, CONFIRM, Some(code())).await
}

async fn waiting_claims(alice: &Running) -> Vec<Value> {
    let (status, list) = owner(alice, Method::GET, "/api/claims", None).await;
    assert_eq!(status, 200, "{list}");
    list["claims"].as_array().unwrap().clone()
}

/// Waits until no prompt is up for dave's claim, and answers what the list says of it then.
async fn after_the_prompt(alice: &Running) -> Vec<Value> {
    for _ in 0..500 {
        let claims = waiting_claims(alice).await;
        if claims.iter().all(|claim| claim["screenPrompt"] != "up") {
            return claims;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("the prompt stays up")
}

fn held(alice: &Running) -> usize {
    pending_root::waiting(&alice.node).unwrap().len()
}

fn is_a_member(alice: &Running) -> bool {
    let org = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    org.body.member(&id("dave")).is_some()
}

#[tokio::test]
async fn a_confirm_by_the_owners_sign_in_asks_on_the_screen_and_signs_once_allowed() {
    let alice = with_a_key_that_prompts().await;
    let gate = alice.root_keys.hold_next_prompt();
    let (status, answer) = confirm(&alice).await;
    assert_eq!(status, 202, "{answer}");
    let claims = waiting_claims(&alice).await;
    assert_eq!(claims[0]["screenPrompt"], "up", "{claims:?}");
    let code = phone().public().pairing_code();
    assert_eq!(
        alice.root_keys.prompts(),
        [format!(
            r#"Sign 1 change for acme: host seat dave ("Dave (finance)") as a member (pairing code {code})"#
        )]
    );
    gate.send(()).unwrap();
    assert!(after_the_prompt(&alice).await.is_empty(), "confirmed");
    assert!(is_a_member(&alice));
    assert_eq!(held(&alice), 0);
}

#[tokio::test]
async fn a_refused_prompt_keeps_the_claim_held_and_is_not_raised_again_for_ten_minutes() {
    let alice = with_a_key_that_prompts().await;
    alice.root_keys.refuse(true);
    let before = version(&alice);
    assert_eq!(confirm(&alice).await.0, 202);
    let claims = after_the_prompt(&alice).await;
    assert_eq!(claims.len(), 1, "it still waits");
    assert!(claims[0].get("screenPrompt").is_none(), "{claims:?}");
    assert_eq!((version(&alice), held(&alice)), (before, 1));

    assert_eq!(confirm(&alice).await.0, 202);
    assert_eq!(alice.root_keys.prompts().len(), 1, "not asked again");

    alice.clock.advance(Duration::minutes(10));
    assert_eq!(waiting_claims(&alice).await[0]["screenPrompt"], "ready");
    alice.root_keys.refuse(false);
    assert_eq!(confirm(&alice).await.0, 202);
    assert!(after_the_prompt(&alice).await.is_empty());
    assert_eq!(alice.root_keys.prompts().len(), 2);
    assert!(is_a_member(&alice));
}

#[tokio::test]
async fn the_node_goes_on_writing_while_its_prompt_is_up() {
    let alice = with_a_key_that_prompts().await;
    let gate = alice.root_keys.hold_next_prompt();
    assert_eq!(confirm(&alice).await.0, 202);
    // The same confirm again takes the node's write lock, and a new seat takes the lock of the org's versions.
    assert_eq!(confirm(&alice).await.0, 202);
    alice.root_keys.ask_presence(false);
    let seat = Seat::new(id("erin"), "Erin (sales)").with_relays(vec![id("alice")]);
    seats::add_seat(&alice.node, &id("acme"), seat).unwrap();
    alice.root_keys.ask_presence(true);
    assert_eq!(waiting_claims(&alice).await[0]["screenPrompt"], "up");
    assert_eq!(alice.root_keys.prompts().len(), 1, "one at a time");
    gate.send(()).unwrap();
    assert_eq!(after_the_prompt(&alice).await[0]["screenPrompt"], "ready");
    assert!(!is_a_member(&alice));
    assert_eq!(held(&alice), 1);
    assert_eq!(confirm(&alice).await.0, 202);
    assert!(after_the_prompt(&alice).await.is_empty());
    assert!(is_a_member(&alice));
}

#[tokio::test]
async fn a_claim_refused_while_its_prompt_is_up_is_not_signed() {
    let alice = with_a_key_that_prompts().await;
    let gate = alice.root_keys.hold_next_prompt();
    assert_eq!(confirm(&alice).await.0, 202);
    let reject = "/api/claims/acme.dave/reject";
    let (status, _) = owner(&alice, Method::POST, reject, Some(json!({}))).await;
    assert_eq!(status, 204);
    let before = version(&alice);
    gate.send(()).unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert_eq!(version(&alice), before);
    assert!(!is_a_member(&alice));
}

#[tokio::test]
async fn what_the_owner_allows_does_not_sign_a_claim_the_prompt_did_not_name() {
    let alice = with_a_key_that_prompts().await;
    let gate = alice.root_keys.hold_next_prompt();
    assert_eq!(confirm(&alice).await.0, 202);
    // Another browser takes the seat's place while the prompt names the first one.
    let reject = "/api/claims/acme.dave/reject";
    assert_eq!(
        owner(&alice, Method::POST, reject, Some(json!({}))).await.0,
        204
    );
    let invite = claims::seat_invite(&alice.node, &id("acme"), id("dave"), DAVE).unwrap();
    let link_code = invite.link.split("code=").nth(1).unwrap().to_owned();
    let second = AccountKey::from_seed([0x72; 32]);
    let input = ClaimInput::signed(&link_code, &second, "Laptop");
    claims::redeem(&alice.node, &input, DAVE).await.unwrap();
    let body = json!({ "pairingCode": second.public().pairing_code() });
    assert_eq!(
        owner(&alice, Method::POST, CONFIRM, Some(body)).await.0,
        202
    );
    gate.send(()).unwrap();
    for _ in 0..500 {
        if waiting_claims(&alice).await[0]["screenPrompt"] == "ready" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert_eq!(waiting_claims(&alice).await[0]["screenPrompt"], "ready");
    assert!(!is_a_member(&alice));
    assert_eq!(held(&alice), 1, "the second one still waits");
}

#[tokio::test]
async fn what_the_owner_allowed_signs_nothing_once_the_root_key_has_moved() {
    let alice = with_a_key_that_prompts().await;
    let code = phone().public().pairing_code();
    claims::confirm_from_client(&alice.node, &id("acme"), &id("dave"), &code)
        .await
        .unwrap();
    let handle = pending_root::waiting(&alice.node).unwrap()[0].id.clone();
    let mut prompt = claim_presence::raise(&alice.node, &id("acme"), &handle)
        .unwrap()
        .unwrap();
    let signer = claim_presence::answer(&alice.node, &mut prompt).unwrap();
    orgs::rotate_root(&alice.node, &id("acme")).unwrap();
    let moved = version(&alice);
    assert!(claim_presence::sign(&alice.node, prompt, signer)
        .await
        .is_err());
    assert_eq!(version(&alice), moved);
    assert!(!is_a_member(&alice));
}

async fn hold_delegated_claim(alice: &Running) -> String {
    let browser = AccountKey::from_seed([0x72; 32]);
    let org = id("acme");
    let seat = id("dave");
    let invite = claims::seat_invite(&alice.node, &org, seat.clone(), DAVE).unwrap();
    let link_code = invite.link.split("code=").nth(1).unwrap();
    claims::redeem(
        &alice.node,
        &ClaimInput::signed(link_code, &browser, "Browser"),
        DAVE,
    )
    .await
    .unwrap();
    alice.root_keys.ask_presence(true);
    alice.root_keys.prompt_on_screen(true);
    let code = browser.public().pairing_code();
    claims::confirm_from_client(&alice.node, &org, &seat, &code)
        .await
        .unwrap();
    pending_root::waiting(&alice.node).unwrap()[0].id.clone()
}

#[tokio::test]
async fn a_changed_seat_waits_for_confirmation_of_its_current_details() {
    let (alice, agent_home) = delegated_on_two_nodes(5, 0).await;
    let org = id("acme");
    let dev = id("dev");
    seats::add_seat_in(
        &alice.node,
        &org,
        Seat::new(id("dave"), "Finance seat").with_relays(vec![id("alice")]),
        Some(dev.clone()),
    )
    .unwrap();
    take_from(&alice, &agent_home).await;
    let handle = hold_delegated_claim(&alice).await;
    let mut prompt = claim_presence::raise(&alice.node, &org, &handle)
        .unwrap()
        .unwrap();
    let change: Reorganization = serde_json::from_value(json!({
        "units": [{"id": "qa", "label": "QA", "parent": "dev"}],
        "seats": [{"id": "dave", "label": "QA seat", "unit": "qa"}]
    }))
    .unwrap();
    let updated = apply_as_agent(
        &agent_home.node,
        &org,
        &dev,
        &id("scout"),
        &agent_key(),
        None,
        &change,
    )
    .await
    .unwrap();
    assert!(matches!(updated, Sent::Marked(_)));
    let before = version(&alice);
    let signer = claim_presence::answer(&alice.node, &mut prompt).unwrap();
    let error = claim_presence::sign(&alice.node, prompt, signer)
        .await
        .unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict);
    assert_eq!(version(&alice), before);
    assert!(!is_a_member(&alice));
    assert_eq!(held(&alice), 1);
}

#[tokio::test]
async fn a_key_the_node_cannot_prompt_for_leaves_the_claim_held() {
    let alice = with_a_waiting_claim().await;
    alice.root_keys.ask_presence(true);
    assert_eq!(confirm(&alice).await.0, 202);
    let claims = waiting_claims(&alice).await;
    assert!(claims[0].get("screenPrompt").is_none(), "{claims:?}");
    assert!(alice.root_keys.prompts().is_empty());
    assert_eq!(held(&alice), 1);
}

#[tokio::test]
async fn a_local_confirm_never_raises_the_prompt() {
    let (alice, _) = common::alice().await;
    let seat = Seat::new(id("dave"), "Dave (finance)").with_relays(vec![id("alice")]);
    seats::add_seat(&alice.node, &id("acme"), seat).unwrap();
    let invite = claims::seat_invite(&alice.node, &id("acme"), id("dave"), DAVE).unwrap();
    let link_code = invite.link.split("code=").nth(1).unwrap().to_owned();
    let input = ClaimInput::signed(&link_code, &phone(), "Phone");
    claims::redeem(&alice.node, &input, DAVE).await.unwrap();
    alice.root_keys.ask_presence(true);
    alice.root_keys.prompt_on_screen(true);
    let request = post(&alice, CONFIRM, &code()).header("x-agency-token", TOKEN);
    let status = request.send().await.unwrap().status();
    assert_eq!(status.as_u16(), 202);
    assert!(alice.root_keys.prompts().is_empty());
    assert_eq!(held(&alice), 1);
    let (_, list) = body(get(&alice, "/api/claims").send().await.unwrap()).await;
    assert_eq!(list["claims"][0]["id"], "acme.dave", "{list}");
    assert!(list["claims"][0].get("screenPrompt").is_none(), "{list}");
}

#[tokio::test]
async fn the_pause_after_a_no_is_the_orgs_so_a_new_claim_waits_too() {
    let alice = with_a_key_that_prompts().await;
    alice.root_keys.refuse(true);
    assert_eq!(confirm(&alice).await.0, 202);
    after_the_prompt(&alice).await;
    assert_eq!(alice.root_keys.prompts().len(), 1);
    let second = AccountKey::from_seed([0x72; 32]);
    let invite = claims::seat_invite(&alice.node, &id("acme"), id("dave"), DAVE).unwrap();
    let link_code = invite.link.split("code=").nth(1).unwrap();
    let input = ClaimInput::signed(link_code, &second, "Phone");
    claims::redeem(&alice.node, &input, DAVE).await.unwrap();
    let again = json!({ "pairingCode": second.public().pairing_code() });
    let (status, answer) = owner(&alice, Method::POST, CONFIRM, Some(again)).await;
    assert_eq!(status, 202, "{answer}");
    let claims = after_the_prompt(&alice).await;
    assert_eq!(alice.root_keys.prompts().len(), 1);
    assert!(claims[0].get("screenPrompt").is_none(), "{claims:?}");
}
