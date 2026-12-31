//! A draft of the org that the owner's device approved, where the root key asks for the owner's presence (agency#5954,
//! docs/protocol.md, "A draft where the root key asks for the owner's presence"): the node puts the prompt on its own
//! screen, and what the owner allows there signs that draft and nothing else.
mod common;

use agency_core::draft_approvals::{self, Approved};
use agency_core::draft_presence::{self, Asker, DraftPrompt};
use agency_core::{held_approvals, orgs, pending_root, ErrorKind};
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::clock::Duration;
use agency_proto::root_approval::{
    draft_code, draft_digest, DraftApproval, DraftApprovalTerms, DraftAskedState, RootApproval,
};
use agency_proto::{AccountKey, Custody, OrgDefinition, Signed};
use common::drafts::*;
use common::{get, id, post, Running, TOKEN};
use serde_json::{json, Value};

const DRAFT: &str = "/api/orgs/acme/draft?presence=screen";
const APPROVE: &str = "/api/orgs/acme/draft/approve?presence=screen";

/// What an app that waits for the owner, signed in as the owner, asks as.
const APP: Asker = Asker {
    waits: true,
    is_owners_sign_in: true,
};

/// Alice's node with her phone and her browser listed, and a root key that asks for presence by a prompt on the screen.
/// Approvals are not turned on: such a key needs no switch.
async fn with_a_key_that_prompts() -> (Running, AccountKey, AccountKey) {
    let (alice, phone, browser, _) = listed().await;
    put_in_units(&alice);
    alice.root_keys.ask_presence(true);
    alice.root_keys.prompt_on_screen(true);
    (alice, phone, browser)
}

fn terms_of(alice: &Running, draft: &OrgDefinition) -> DraftApprovalTerms {
    draft_approvals::terms(&alice.node, &id("acme"), draft, APP).unwrap()
}

fn approved_by(alice: &Running, draft: &OrgDefinition, key: &AccountKey) -> Signed<RootApproval> {
    signed(approval_of(&terms_of(alice, draft), key, alice), key)
}

async fn post_approval(
    alice: &Running,
    draft: &OrgDefinition,
    approval: &Signed<RootApproval>,
) -> (u16, Value) {
    call(
        alice,
        APPROVE,
        &json!({ "draft": draft, "approval": approval }),
    )
    .await
}

/// Takes the place of the prompt for `draft`, through the use case.
async fn ask(
    alice: &Running,
    draft: &OrgDefinition,
    approval: &Signed<RootApproval>,
) -> agency_core::Result<DraftPrompt> {
    let input = DraftApproval {
        draft: draft.clone(),
        approval: approval.clone(),
    };
    match draft_approvals::approve(&alice.node, &id("acme"), &input, APP).await? {
        Approved::Asked(prompt) => Ok(*prompt),
        Approved::Signed(_) => panic!("signed with nobody asked"),
    }
}

/// The owner answers the prompt, then `between` happens, then the node goes on.
async fn answered_after(
    alice: &Running,
    mut prompt: DraftPrompt,
    between: impl FnOnce(),
) -> agency_proto::root_approval::DraftAsked {
    let once = prompt.once().to_owned();
    let answer = draft_presence::answer(&alice.node, &mut prompt);
    between();
    draft_presence::settle(&alice.node, prompt, answer).await;
    draft_presence::asked(&alice.node, &id("acme"), &once).unwrap()
}

async fn stands(alice: &Running, once: &str) -> Value {
    let (status, answer) = read(alice, &format!("/api/orgs/acme/draft/asked/{once}")).await;
    assert_eq!(status, 200, "{answer}");
    answer
}

/// Where the draft stands once it does not wait any more.
async fn outcome(alice: &Running, once: &str) -> Value {
    for _ in 0..500 {
        let answer = stands(alice, once).await;
        if answer["state"] != "waiting" {
            return answer;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("the draft waits for ever")
}

fn version(alice: &Running) -> u64 {
    newest(alice).body.version
}

/// The prompts that named a draft: those of the changes that set the test up are left out.
fn draft_prompts(alice: &Running) -> Vec<String> {
    let all = alice.root_keys.prompts();
    all.into_iter()
        .filter(|one| one.contains("draft code"))
        .collect()
}

fn log(alice: &Running) -> String {
    std::fs::read_to_string(alice.data_dir().join("logs/node.jsonl")).unwrap()
}

/// The ticket's case: made, worded and sent in the app as with any other key, allowed at the machine, and signed as it is.
#[tokio::test]
async fn an_approved_draft_is_signed_once_the_owner_allows_it_on_the_screen() {
    let (alice, phone, _) = with_a_key_that_prompts().await;
    let before = version(&alice);
    let (status, base) = read(&alice, DRAFT).await;
    assert_eq!(status, 200, "{base}");
    let host = alice.url().split_once("://").unwrap().1.to_owned();
    assert_eq!(
        base["presence"],
        json!({ "machine": host, "prompt": "ready" })
    );
    let next = renamed(&alice);
    let (status, terms) = call(&alice, DRAFT, &json!(next)).await;
    assert_eq!(status, 200, "{terms}");
    assert_eq!(terms["presence"], base["presence"]);

    let gate = alice.root_keys.hold_next_prompt();
    let approval = approved_by(&alice, &next, &phone);
    let (status, asked) = post_approval(&alice, &next, &approval).await;
    assert_eq!(status, 202, "{asked}");
    let code = draft_code(&draft_digest(&next).unwrap());
    let waiting = json!({
        "org": "acme", "once": approval.body.once, "state": "waiting", "code": code, "machine": host,
    });
    assert_eq!(asked, waiting);
    assert_eq!(stands(&alice, &approval.body.once).await, waiting);
    assert_eq!(version(&alice), before, "nothing signed yet");
    gate.send(()).unwrap();
    let end = outcome(&alice, &approval.body.once).await;
    assert_eq!(
        (&end["state"], &end["version"]),
        (&json!("signed"), &json!(before + 1))
    );
    assert_eq!(newest(&alice).body, next, "the draft, byte for byte");
    assert_eq!(
        draft_prompts(&alice),
        [format!(
            r#"Sign 1 change for acme (draft code {code}): units[app].label: "App" → "Mobile app""#
        )]
    );
    assert!(log(&alice).contains(&format!("signed a draft of acme as version {}", before + 1)));
}

/// A refusal signs nothing and is said; the pause is the whole org's, a claim's prompt too; then a new approval of the
/// same draft asks again.
#[tokio::test]
async fn a_refused_prompt_signs_nothing_and_the_draft_is_asked_about_again_after_the_pause() {
    let (alice, phone, _) = with_a_key_that_prompts().await;
    let before = version(&alice);
    let next = renamed(&alice);
    alice.root_keys.refuse(true);
    let approval = approved_by(&alice, &next, &phone);
    assert_eq!(post_approval(&alice, &next, &approval).await.0, 202);
    let end = outcome(&alice, &approval.body.once).await;
    assert_eq!(end["state"], "notAllowed", "{end}");
    assert_eq!(end["message"], "the owner did not confirm");
    assert!(end["askAgainAt"].is_string(), "{end}");
    assert_eq!(version(&alice), before);
    assert!(log(&alice).contains("signed nothing on the approval of a draft of acme"));

    alice.root_keys.refuse(false);
    let (_, terms) = call(&alice, DRAFT, &json!(next)).await;
    assert_eq!(terms["presence"]["askAgainAt"], end["askAgainAt"]);
    assert!(terms["presence"].get("prompt").is_none(), "{terms}");
    let again = approved_by(&alice, &next, &phone);
    let (status, refused) = post_approval(&alice, &next, &again).await;
    assert_eq!(
        (status, &refused["code"]),
        (409, &json!("promptPaused")),
        "{refused}"
    );
    alice.clock.advance(Duration::minutes(10));
    let late = approved_by(&alice, &next, &phone);
    assert_eq!(post_approval(&alice, &next, &late).await.0, 202);
    assert_eq!(outcome(&alice, &late.body.once).await["state"], "signed");
    assert_eq!(draft_prompts(&alice).len(), 2);
}

/// A prompt nobody answers ends as a refusal does: here the task that asked is gone.
#[tokio::test]
async fn a_forgotten_prompt_signs_nothing() {
    let (alice, phone, _) = with_a_key_that_prompts().await;
    let before = version(&alice);
    let next = renamed(&alice);
    let gate = alice.root_keys.hold_next_prompt();
    let approval = approved_by(&alice, &next, &phone);
    assert_eq!(post_approval(&alice, &next, &approval).await.0, 202);
    drop(gate);
    let end = outcome(&alice, &approval.body.once).await;
    assert_eq!(end["state"], "notAllowed");
    assert_eq!(end["message"], "nobody answered the prompt");

    alice.clock.advance(Duration::minutes(10));
    let approval = approved_by(&alice, &next, &phone);
    drop(ask(&alice, &next, &approval).await.unwrap());
    let asked = draft_presence::asked(&alice.node, &id("acme"), &approval.body.once).unwrap();
    assert_eq!(asked.state, DraftAskedState::NotAllowed);
    assert!(asked.ask_again_at.is_some(), "it pauses as a refusal does");
    assert_eq!(version(&alice), before);
}

/// One approval raises one prompt: it is spent on disk before anything is on the screen.
#[tokio::test]
async fn an_approval_is_spent_before_its_prompt_goes_up_and_raises_no_other() {
    let (alice, phone, _) = with_a_key_that_prompts().await;
    let next = renamed(&alice);
    let approval = approved_by(&alice, &next, &phone);
    let prompt = ask(&alice, &next, &approval).await.unwrap();
    assert!(
        draft_prompts(&alice).is_empty(),
        "nothing on the screen yet"
    );
    let spent = alice.node.store().draft_approvals().unwrap();
    assert!(spent.contains_key(&approval.body.once));
    alice.root_keys.refuse(true);
    answered_after(&alice, prompt, || {}).await;
    alice.root_keys.refuse(false);
    alice.clock.advance(Duration::minutes(4));
    let error = ask(&alice, &next, &approval).await.err().unwrap();
    assert_eq!(error.message, "this approval was used already");
}

/// What a draft came to is told under its own org only, also on a node that holds the root key of another.
#[tokio::test]
async fn an_approved_draft_is_not_told_of_under_another_org() {
    let (alice, phone, _) = with_a_key_that_prompts().await;
    alice.root_keys.ask_presence(false);
    orgs::create(&alice.node, id("beta"), "Beta".into()).unwrap();
    alice.root_keys.ask_presence(true);
    let next = renamed(&alice);
    let approval = approved_by(&alice, &next, &phone);
    let _prompt = ask(&alice, &next, &approval).await.unwrap();
    assert_eq!(
        stands(&alice, &approval.body.once).await["state"],
        "waiting"
    );
    let path = format!("/api/orgs/beta/draft/asked/{}", approval.body.once);
    assert_eq!(read(&alice, &path).await.0, 404);
}

/// Two drafts at once: the second is refused while the first prompt is up, its approval is not spent, and it signs
/// nothing after the first, which it does not follow.
#[tokio::test]
async fn of_two_drafts_at_once_one_is_asked_about() {
    let (alice, phone, browser) = with_a_key_that_prompts().await;
    let before = version(&alice);
    let (first, second) = (renamed(&alice), budget_to(&alice, 300));
    let gate = alice.root_keys.hold_next_prompt();
    let one = approved_by(&alice, &first, &phone);
    let other = approved_by(&alice, &second, &browser);
    assert_eq!(post_approval(&alice, &first, &one).await.0, 202);
    let (status, refused) = post_approval(&alice, &second, &other).await;
    assert_eq!(
        (status, &refused["code"]),
        (409, &json!("promptUp")),
        "{refused}"
    );
    let (_, terms) = call(&alice, DRAFT, &json!(second)).await;
    assert_eq!(terms["presence"]["prompt"], "up");
    let spent = alice.node.store().draft_approvals().unwrap();
    assert!(!spent.contains_key(&other.body.once));
    gate.send(()).unwrap();
    assert_eq!(outcome(&alice, &one.body.once).await["state"], "signed");
    let (status, refused) = post_approval(&alice, &second, &other).await;
    assert_eq!((status, &refused["code"]), (409, &json!("conflict")));
    assert_eq!(version(&alice), before + 1);
    assert_eq!(draft_prompts(&alice).len(), 1);
}

/// The node goes on writing while the prompt is up, and a newer version ends the wait at once: what the owner allows
/// after it signs nothing.
#[tokio::test]
async fn a_newer_version_ends_the_wait_and_the_press_signs_nothing() {
    let (alice, phone, _) = with_a_key_that_prompts().await;
    let next = renamed(&alice);
    let gate = alice.root_keys.hold_next_prompt();
    let approval = approved_by(&alice, &next, &phone);
    assert_eq!(post_approval(&alice, &next, &approval).await.0, 202);
    alice.root_keys.ask_presence(false);
    orgs::amend(&alice.node, &id("acme"), |body| {
        body.label = "Acme Inc".into();
        Ok(())
    })
    .unwrap();
    alice.root_keys.ask_presence(true);
    let newer = newest(&alice);
    assert_eq!(
        stands(&alice, &approval.body.once).await["state"],
        "outdated"
    );
    gate.send(()).unwrap();
    for _ in 0..500 {
        if log(&alice).contains("refused an approval of a draft") {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    assert!(log(&alice).contains("another version was signed since"));
    assert_eq!(
        stands(&alice, &approval.body.once).await["state"],
        "outdated"
    );
    assert_eq!(newest(&alice), newer);
}

/// After the press everything is checked again: an approval whose time ran out while the prompt was up signs nothing.
#[tokio::test]
async fn an_approval_that_ended_while_the_prompt_was_up_signs_nothing() {
    let (alice, phone, _) = with_a_key_that_prompts().await;
    let before = version(&alice);
    let next = renamed(&alice);
    let prompt = ask(&alice, &next, &approved_by(&alice, &next, &phone))
        .await
        .unwrap();
    let asked = answered_after(&alice, prompt, || {
        alice.clock.advance(Duration::minutes(6));
    })
    .await;
    assert_eq!(asked.state, DraftAskedState::Failed);
    assert_eq!(asked.message.as_deref(), Some("the approval has ended"));
    assert_eq!(version(&alice), before);
}

/// The device's removal is a version of its own, which the draft does not follow.
#[tokio::test]
async fn a_device_taken_out_while_the_prompt_was_up_signs_nothing() {
    let (alice, phone, _) = with_a_key_that_prompts().await;
    let next = renamed(&alice);
    let prompt = ask(&alice, &next, &approved_by(&alice, &next, &phone))
        .await
        .unwrap();
    let asked = answered_after(&alice, prompt, || {
        alice.root_keys.ask_presence(false);
        orgs::amend(&alice.node, &id("acme"), |body| {
            let device = phone.public().device_id();
            for person in &mut body.people {
                person.devices.retain(|one| one.id != device);
            }
            body.revoked.push(phone.public());
            Ok(())
        })
        .unwrap();
        alice.root_keys.ask_presence(true);
    })
    .await;
    assert_eq!(asked.state, DraftAskedState::Outdated);
    assert_eq!(newest(&alice).body.units().last().unwrap().label, "App");
}

/// What the owner allowed is for a key that asks: it signs nothing once the key is kept another way.
#[tokio::test]
async fn a_root_key_that_stopped_asking_while_the_prompt_was_up_signs_nothing() {
    let (alice, phone, _) = with_a_key_that_prompts().await;
    let before = version(&alice);
    let next = renamed(&alice);
    let prompt = ask(&alice, &next, &approved_by(&alice, &next, &phone))
        .await
        .unwrap();
    let asked = answered_after(&alice, prompt, || {
        alice.root_keys.ask_presence(false);
        held_approvals::set(&alice.node, &id("acme"), true).unwrap();
    })
    .await;
    assert_eq!(asked.state, DraftAskedState::Failed);
    assert_eq!(version(&alice), before);
}

/// The approval of the device is checked as for any other key, before any prompt: a browser cannot raise a budget.
#[tokio::test]
async fn no_prompt_goes_up_for_an_approval_the_node_does_not_take() {
    let (alice, phone, browser) = with_a_key_that_prompts().await;
    let next = budget_to(&alice, 600);
    let weak = approved_by(&alice, &next, &browser);
    assert_eq!(post_approval(&alice, &next, &weak).await.0, 403);
    let other = approved_by(&alice, &budget_to(&alice, 300), &phone);
    assert_eq!(post_approval(&alice, &next, &other).await.0, 401);
    assert!(draft_prompts(&alice).is_empty());
    let good = approved_by(&alice, &next, &phone);
    assert_eq!(post_approval(&alice, &next, &good).await.0, 202);
}

/// An earlier client does not know the wait: it is refused before it edits, with the reason in the node's words.
#[tokio::test]
async fn an_earlier_client_is_told_why_it_cannot_go_on() {
    let (alice, phone, _) = with_a_key_that_prompts().await;
    let next = renamed(&alice);
    let approval = approved_by(&alice, &next, &phone);
    let body = json!({ "draft": next, "approval": approval });
    let answers = [
        read(&alice, "/api/orgs/acme/draft").await,
        call(&alice, "/api/orgs/acme/draft", &json!(next)).await,
        call(&alice, "/api/orgs/acme/draft/approve", &body).await,
    ];
    for (status, refused) in answers {
        assert_eq!((status, &refused["code"]), (409, &json!("conflict")));
        let words = refused["error"].as_str().unwrap();
        assert!(words.contains("agency root-sign"), "{words}");
    }
    assert!(draft_prompts(&alice).is_empty());
    let (status, _) = read(&alice, "/api/orgs/acme/draft?presence=phone").await;
    assert_eq!(status, 400);
}

/// A key that asks for nothing is signed with at once, and the client that could wait is told of no prompt.
#[tokio::test]
async fn a_key_that_asks_for_nothing_signs_at_once_also_for_a_client_that_can_wait() {
    let (alice, phone, _, _) = ready().await;
    let next = renamed(&alice);
    let (_, base) = read(&alice, DRAFT).await;
    assert!(base.get("presence").is_none(), "{base}");
    let approval = approved_by(&alice, &next, &phone);
    let (status, answer) = post_approval(&alice, &next, &approval).await;
    assert_eq!(status, 200, "{answer}");
    let path = format!("/api/orgs/acme/draft/asked/{}", approval.body.once);
    assert_eq!(read(&alice, &path).await.0, 404, "nobody was asked");
    assert!(draft_prompts(&alice).is_empty());
}

/// A key under a passphrase is asked for at a terminal only: every client is told so.
#[tokio::test]
async fn a_key_under_a_passphrase_takes_no_draft_and_says_where_to_change_the_org() {
    let (alice, _, _) = with_a_key_that_prompts().await;
    alice.root_keys.prompt_on_screen(false);
    let next = json!(renamed(&alice));
    for (status, refused) in [
        read(&alice, DRAFT).await,
        read(&alice, "/api/orgs/acme/draft").await,
        call(&alice, DRAFT, &next).await,
    ] {
        assert_eq!(
            (status, &refused["code"]),
            (409, &json!("rootKeyAtTerminal"))
        );
    }
}

/// Any process on the machine can send a local request: none raises the prompt.
#[tokio::test]
async fn a_request_of_the_machine_itself_raises_no_prompt() {
    let (alice, phone, _) = with_a_key_that_prompts().await;
    let next = renamed(&alice);
    let input = DraftApproval {
        approval: approved_by(&alice, &next, &phone),
        draft: next,
    };
    let local = Asker {
        is_owners_sign_in: false,
        ..APP
    };
    let answer = draft_approvals::approve(&alice.node, &id("acme"), &input, local).await;
    assert_eq!(answer.err().unwrap().kind, ErrorKind::Forbidden);
    assert!(draft_prompts(&alice).is_empty());

    let (alone, _) = common::alice().await;
    alone.root_keys.ask_presence(true);
    alone.root_keys.prompt_on_screen(true);
    let status = get(&alone, DRAFT).send().await.unwrap().status();
    assert_eq!(status.as_u16(), 403);
    let request = post(&alone, DRAFT, &json!(newest(&alone).body)).header("x-agency-token", TOKEN);
    assert_eq!(request.send().await.unwrap().status().as_u16(), 403);
}

/// The draft is held apart from the changes that wait for the root key, so `agency root-sign` never lists or signs it.
#[tokio::test]
async fn a_draft_that_waits_is_no_held_change() {
    let (alice, phone, _) = with_a_key_that_prompts().await;
    let next = renamed(&alice);
    let _prompt = ask(&alice, &next, &approved_by(&alice, &next, &phone))
        .await
        .unwrap();
    assert!(pending_root::waiting(&alice.node).unwrap().is_empty());
}

/// A held change is still never signed on an approval where the root key asks for presence.
#[tokio::test]
async fn the_approvals_of_held_changes_stay_off_for_such_a_key() {
    let (alice, _, _) = with_a_key_that_prompts().await;
    let error = held_approvals::set(&alice.node, &id("acme"), true).unwrap_err();
    assert_eq!(error.kind, ErrorKind::Conflict);
}

/// A label the org gives the node names the machine.
#[tokio::test]
async fn the_machine_goes_by_the_label_the_org_gives_its_node() {
    let (alice, _, _) = with_a_key_that_prompts().await;
    alice.root_keys.ask_presence(false);
    let mut body = serde_json::to_value(draft(&alice, |_| {})).unwrap();
    body["nodes"] = json!([{ "origin": alice.url(), "label": "Studio" }]);
    let named: OrgDefinition = serde_json::from_value(body).unwrap();
    orgs::amend(&alice.node, &id("acme"), |body| {
        *body = named;
        Ok(())
    })
    .unwrap();
    alice.root_keys.ask_presence(true);
    let base = draft_approvals::base(&alice.node, &id("acme"), APP).unwrap();
    assert_eq!(base.presence.unwrap().machine, "Studio");
}

/// The custody the prompt sorts by comes from the draft: what a browser could approve stands after the rest.
#[tokio::test]
async fn the_prompt_says_first_what_needs_the_hardware() {
    let (alice, phone, _) = with_a_key_that_prompts().await;
    let next = draft(&alice, |body| {
        body["units"][0]["weeklyBudgetUsd"] = json!(600);
        body["units"][0]["label"] = json!("Products");
    });
    let terms = terms_of(&alice, &next);
    assert_eq!(terms.custody, Custody::Hardware);
    assert!(terms.words[0].contains(".label"));
    assert!(terms.words[1].contains("Budget"));
    let prompt = ask(&alice, &next, &approved_by(&alice, &next, &phone))
        .await
        .unwrap();
    let asked = answered_after(&alice, prompt, || {}).await;
    assert_eq!(asked.state, DraftAskedState::Signed);
    let said = draft_prompts(&alice).remove(0);
    assert!(said.starts_with("Sign 2 changes for acme"), "{said}");
    let (label, budget) = (said.find(".label").unwrap(), said.find("Budget").unwrap());
    assert!(budget < label, "{said}");
}

#[tokio::test]
async fn the_prompt_names_the_unit_and_holder_of_a_delegation() {
    let (alice, phone, _, _) = listed().await;
    common::put_org_in_units(
        &alice,
        json!([
            { "id": "product", "label": "Product", "head": "alice" },
            { "id": "app", "label": "App", "parent": "product", "team": { "node": alice.url() } },
        ]),
        json!([{ "id": "scout", "label": "Scout", "unit": "app" }]),
        &[("alice", "product")],
        "product",
    );
    agency_core::unit_delegations::set_sequencer_key(&alice.node, &id("acme")).unwrap();
    let delegation = AgentDelegation::new(
        id("app"),
        id("scout"),
        common::agent_unit::agent_key().public(),
    )
    .with_reach(vec![], vec![id("scout")], vec![]);
    let next = draft(&alice, |body| {
        body["root"]["agentDelegations"] = json!([delegation]);
    });
    alice.root_keys.ask_presence(true);
    alice.root_keys.prompt_on_screen(true);
    let (status, terms) = call(&alice, DRAFT, &json!(next)).await;
    assert_eq!(status, 200, "{terms}");
    assert!(terms["words"][0]
        .as_str()
        .unwrap()
        .contains("root.agentDelegations"));
    let approval = approved_by(&alice, &next, &phone);
    assert_eq!(post_approval(&alice, &next, &approval).await.0, 202);
    assert_eq!(
        outcome(&alice, &approval.body.once).await["state"],
        "signed"
    );
    assert!(draft_prompts(&alice)[0]
        .ends_with("add agent delegation: unit app, holder scout; terms in the app"));
}

async fn prompt_delegations(held: usize) -> (Running, AccountKey, Vec<AgentDelegation>) {
    let (alice, phone, _, _) = listed().await;
    let mut units = vec![json!({ "id": "product", "label": "Product", "head": "alice" })];
    let mut agents = vec![];
    let mut grants = vec![];
    for (index, unit) in ["app", "web", "docs", "ops"].into_iter().enumerate() {
        let holder = format!("{unit}-lead");
        let mut place = json!({ "id": unit, "label": unit, "parent": "product" });
        if unit == "app" {
            place["team"] = json!({ "node": alice.url() });
        }
        units.push(place);
        agents.push(json!({ "id": holder, "label": holder, "unit": unit }));
        let key = AccountKey::from_seed([0x70 + index as u8; 32]);
        grants.push(
            AgentDelegation::new(id(unit), id(&holder), key.public()).with_reach(
                vec![],
                vec![id(&holder)],
                vec![],
            ),
        );
    }
    common::put_org_in_units(
        &alice,
        json!(units),
        json!(agents),
        &[("alice", "product")],
        "product",
    );
    agency_core::unit_delegations::set_sequencer_key(&alice.node, &id("acme")).unwrap();
    for one in grants.iter().take(held) {
        agency_core::unit_delegations::set_agent_delegation(&alice.node, &id("acme"), one.clone())
            .unwrap();
    }
    alice.root_keys.ask_presence(true);
    alice.root_keys.prompt_on_screen(true);
    (alice, phone, grants)
}

#[tokio::test]
async fn a_prompt_says_the_new_delegation_first_and_counts_the_canonical_changes() {
    let (alice, phone, grants) = prompt_delegations(3).await;
    let next = draft(&alice, |body| {
        body["root"]["agentDelegations"] = json!([grants[3]])
    });
    assert_eq!(terms_of(&alice, &next).words.len(), 1);
    let approval = approved_by(&alice, &next, &phone);
    assert_eq!(post_approval(&alice, &next, &approval).await.0, 202);
    assert_eq!(
        outcome(&alice, &approval.body.once).await["state"],
        "signed"
    );
    let prompt = &draft_prompts(&alice)[0];
    assert!(prompt.starts_with("Sign 1 change for acme"));
    let add = prompt
        .find("add agent delegation: unit ops, holder ops-lead")
        .unwrap();
    let remove = prompt.find("remove agent delegation").unwrap();
    assert!(add < remove);
    assert!(prompt.ends_with("and 1 more, which the app shows"));
}

#[tokio::test]
async fn a_prompt_names_a_new_key_for_the_same_delegation() {
    let (alice, phone, mut grants) = prompt_delegations(1).await;
    grants[0].public_key = AccountKey::from_seed([0x75; 32]).public();
    let next = draft(&alice, |body| {
        body["root"]["agentDelegations"] = json!([grants[0]])
    });
    let approval = approved_by(&alice, &next, &phone);
    assert_eq!(post_approval(&alice, &next, &approval).await.0, 202);
    assert_eq!(
        outcome(&alice, &approval.body.once).await["state"],
        "signed"
    );
    assert!(draft_prompts(&alice)[0]
        .ends_with("new key for agent delegation: unit app, holder app-lead; terms in the app"));
}

#[tokio::test]
async fn a_draft_outcome_is_available_for_fifteen_minutes() {
    let (alice, phone, _) = with_a_key_that_prompts().await;
    let next = renamed(&alice);
    let approval = approved_by(&alice, &next, &phone);
    assert_eq!(post_approval(&alice, &next, &approval).await.0, 202);
    assert_eq!(
        outcome(&alice, &approval.body.once).await["state"],
        "signed"
    );
    alice
        .clock
        .advance(Duration::minutes(15) - Duration::seconds(1));
    let asked = || draft_presence::asked(&alice.node, &id("acme"), &approval.body.once);
    assert_eq!(asked().unwrap().state, DraftAskedState::Signed);
    alice.clock.advance(Duration::seconds(1));
    assert_eq!(asked().unwrap_err().kind, ErrorKind::NotFound);
}
