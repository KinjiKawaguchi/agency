//! Authorization and display agree on the same local evidence. The read cannot change the outcome.
#[path = "org_permissions/change.rs"]
mod change;
mod common;
#[path = "org_permissions/org.rs"]
mod org;

use agency_adapters::files::DataDir;
use agency_core::conversations::accept_message;
use agency_core::unseen::Asker;
use agency_core::{agent_keys, unit_delegations, ErrorKind};
use agency_proto::agent_unit_keys::AgentDelegation;
use agency_proto::org_permissions::{
    OrgPermissions, PermissionAction as Action, PermissionLevel as Level, PermissionScope,
};
use agency_proto::{AccountKey, Custody};
use common::agent_keys::{call, grant_in, key};
use common::guests::{self, with_guest, CAROL};
use common::talk::{self, agent, with_people, Memory};
use common::{alice, body, get, id, joined_bob, Running};
use proptest::prelude::*;
use reqwest::Method;
use serde_json::json;

const BASE: &str = "/api/orgs/acme/permissions";

async fn read(node: &Running, suffix: &str) -> OrgPermissions {
    let response = get(node, &format!("{BASE}/{suffix}")).send().await.unwrap();
    assert_eq!(response.status(), 200);
    assert_eq!(response.headers()["cache-control"], "no-store");
    response.json().await.unwrap()
}

fn levels(answer: &OrgPermissions, action: Action, custody: Option<Custody>) -> Vec<Level> {
    answer
        .groups
        .iter()
        .flat_map(|g| &g.lines)
        .filter(|line| {
            line.action == action
                && matches!(
                    line.scope, PermissionScope::Team { custody: value, .. } if value == custody
                )
        })
        .map(|line| line.level)
        .collect()
}

#[tokio::test]
async fn only_the_signed_in_owner_reads_the_person_on_a_node_with_sign_in() {
    let (root, _) = with_guest().await;
    let owner = root
        .node
        .config()
        .access
        .as_ref()
        .unwrap()
        .owner_email
        .clone();
    for subject in ["person/carol", "person/missing", "agent/carol"] {
        let path = format!("{BASE}/{subject}");
        let local = get(&root, &path).send().await.unwrap();
        assert_eq!(local.status(), 403);
        let (status, _) = guests::call(&root, Method::GET, &path, CAROL, None).await;
        assert_eq!(status, 403);
        let (status, value) = guests::call(&root, Method::GET, &path, &owner, None).await;
        if subject == "person/carol" {
            assert_eq!(status, 200);
            let answer: OrgPermissions = serde_json::from_value(value).unwrap();
            assert_eq!(levels(&answer, Action::ReadRequests, None), [Level::Can]);
            assert_eq!(levels(&answer, Action::AnswerRequest, None), [Level::Can]);
            assert!(levels(&answer, Action::ReadUsage, None).is_empty());
        } else {
            assert_eq!(status, 404);
        }
    }
}

#[tokio::test]
async fn a_missing_person_wrong_kind_and_other_node_disclose_no_subject() {
    let (root, _) = alice().await;
    let member = joined_bob(&root).await;
    let mut refusals = vec![];
    for (node, suffix) in [
        (&root, "person/missing"),
        (&root, "agent/alice"),
        (&root, "seat/alice"),
        (&member, "person/bob"),
    ] {
        let response = get(node, &format!("{BASE}/{suffix}")).send().await.unwrap();
        let (status, refused) = body(response).await;
        assert_eq!(status, 404);
        refusals.push(refused);
    }
    assert!(refusals.windows(2).all(|p| p[0] == p[1]));
}

#[tokio::test]
async fn the_page_names_no_requests_and_an_unavailable_team_gives_no_answers_for_its_work() {
    let (root, memory) = alice().await;
    let path = format!("{BASE}/person/alice");
    let (_, value) = body(get(&root, &path).send().await.unwrap()).await;
    let org = root.node.store().load_org(&id("acme")).unwrap().unwrap();
    assert_eq!(value["version"], org.body.version);
    assert_eq!(value["org"], "acme");
    assert_eq!(value["kind"], "person");
    assert_eq!(value["id"], "alice");
    assert_eq!(value["groups"].as_array().unwrap().len(), 4);
    for (i, group) in ["see", "work", "change", "org"].iter().enumerate() {
        assert_eq!(value["groups"][i]["id"], *group);
    }
    assert_eq!(
        value["groups"][2]["lines"],
        json!([
            {"action":"inviteMember","scope":{"org":"acme"},"rule":"rootNode","level":"can"}
        ])
    );
    assert_eq!(value["groups"][3]["lines"].as_array().unwrap().len(), 4);
    for hidden in [
        "r-1",
        "Make a key?",
        "publicKey",
        "device",
        r#""address""#,
        "signature",
    ] {
        assert!(!value.to_string().contains(hidden));
    }
    let page: OrgPermissions = serde_json::from_value(value).unwrap();
    assert_eq!(levels(&page, Action::AnswerRequest, None), [Level::Can]);
    memory.lock().unwrap().views_fail = true;
    let page = read(&root, "person/alice").await;
    assert!(page.groups[1].lines.is_empty());
}

async fn check_message(custody: Custody, owner: bool) {
    let (root, memory, device) = talk::ready_with(custody).await;
    if !owner {
        let _other = joined_bob(&root).await;
        root.node
            .update_config(|config| config.teams[0].owner = id("bob"))
            .unwrap();
    }
    let page = read(&root, "person/alice").await;
    assert!(memory.lock().unwrap().messages.is_empty());
    let signed = talk::written(&root, &device, "app", "Test");
    let result = accept_message(
        &root.node,
        &id("acme"),
        &id("app"),
        signed,
        Asker::Federation,
    )
    .await;
    if let Err(error) = &result {
        assert_eq!(error.kind, ErrorKind::Forbidden);
    }
    let allowed = result.is_ok();
    assert_eq!(
        levels(&page, Action::MessageAgent, Some(custody)),
        [if allowed { Level::Can } else { Level::Cannot }]
    );
    assert_eq!(memory.lock().unwrap().messages.len(), usize::from(allowed));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]
    #[test]
    fn each_custody_and_team_owner_agree_with_the_signed_message_handler(
        custody in prop_oneof![Just(Custody::Hardware), Just(Custody::Browser), Just(Custody::File)],
        owner in any::<bool>()
    ) {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap()
            .block_on(check_message(custody, owner));
    }
}

async fn agent_team() -> (Running, Memory) {
    let (root, memory) = alice().await;
    talk::in_units(&root, None);
    with_people(&root, "app", &[("lead", "app-lead")]);
    offers(&root, &memory);
    (root, memory)
}

fn offers(root: &Running, memory: &Memory) {
    let mut state = memory.lock().unwrap();
    state.people = vec![agent("lead")];
    let tickets = json!({
        "org":"acme","team":"app","generatedAt":root.node.now_text(),"epics":[],
        "withoutEpic":[{"ref":"app#1","title":"Task","status":"next","moveWith":"app#1",
        "statusWith":"app#1","assignWith":"app#1","pullRequests":[]}]
    });
    state.tickets = Some(Ok(serde_json::from_value(tickets).unwrap()));
    state.node_writes.description = Some(Ok(agency_proto::runtime::Describe {
        runtimes: vec!["agency-runtime/1".into()],
        ops: vec!["view".into(), "ask".into()],
        label: "Test harness".into(),
        version: None,
        features: vec![],
    }));
}

const TOOLS: &str = "/fed/v1/teams/acme/app/agents/lead";

#[tokio::test]
async fn the_agent_needs_a_live_unambiguous_match_and_the_read_never_files_a_request() {
    let (root, memory) = agent_team().await;
    let path = "agent/app-lead";
    assert!(read(&root, path).await.groups[1].lines.is_empty());
    grant_in(&root, "app", 5, "lead");
    let page = read(&root, path).await;
    assert_eq!(levels(&page, Action::SendRequest, None), [Level::Can]);
    assert_eq!(levels(&page, Action::MessageOtherAgent, None), [Level::Can]);
    assert_eq!(levels(&page, Action::AnswerRequest, None), [Level::Cannot]);
    assert!(memory.lock().unwrap().asked.is_empty());
    memory
        .lock()
        .unwrap()
        .node_writes
        .description
        .as_mut()
        .unwrap()
        .as_mut()
        .unwrap()
        .ops = vec!["view".into()];
    let without_ask = read(&root, path).await;
    assert!(levels(&without_ask, Action::SendRequest, None).is_empty());
    assert_eq!(
        levels(&without_ask, Action::MessageOtherAgent, None),
        [Level::Can]
    );
    offers(&root, &memory);
    let question = json!({"kind":"question","title":"Test?","context":"A test."});
    let ask = format!("{TOOLS}/ask");
    assert_eq!(call(&root, 5, "POST", &ask, &question).await.0, 200);
    with_people(&root, "app", &[("lead", "app-lead"), ("other", "app-lead")]);
    assert!(read(&root, path).await.groups[1].lines.is_empty());
    with_people(&root, "app", &[("lead", "app-lead")]);
    memory.lock().unwrap().team_turn_fails = true;
    assert!(read(&root, path).await.groups[1].lines.is_empty());
    memory.lock().unwrap().team_turn_fails = false;
    assert_eq!(
        levels(&read(&root, path).await, Action::SendRequest, None),
        [Level::Can]
    );
    agent_keys::revoke_grant(
        &DataDir::new(root.data_dir()),
        &key(5).public().fingerprint(),
        root.node.now(),
    )
    .unwrap();
    assert!(read(&root, path).await.groups[1].lines.is_empty());
    assert_eq!(call(&root, 5, "POST", &ask, &question).await.0, 404);
}

#[tokio::test]
async fn only_a_delegated_agent_moves_an_offered_ticket() {
    let (root, memory) = agent_team().await;
    grant_in(&root, "app", 6, "lead");
    let target = format!("{TOOLS}/move-ticket");
    let moved = json!({"ticket":"app#1","status":"inProgress"});
    let before = read(&root, "agent/app-lead").await;
    assert_eq!(levels(&before, Action::MoveTicket, None), [Level::Cannot]);
    assert_eq!(call(&root, 6, "POST", &target, &moved).await.0, 403);
    unit_delegations::set_sequencer_key(&root.node, &id("acme")).unwrap();
    let delegated =
        AgentDelegation::new(id("app"), id("app-lead"), AccountKey::generate().public())
            .with_whole_subtree(vec![]);
    unit_delegations::set_agent_delegation(&root.node, &id("acme"), delegated).unwrap();
    let after = read(&root, "agent/app-lead").await;
    assert_eq!(levels(&after, Action::MoveTicket, None), [Level::Can]);
    assert_eq!(levels(&after, Action::Assign, None), [Level::Cannot]);
    assert!(memory.lock().unwrap().moved.is_empty());
    assert_eq!(call(&root, 6, "POST", &target, &moved).await.0, 200);
    assert_eq!(memory.lock().unwrap().moved.len(), 1);
}

#[tokio::test]
async fn a_relay_answers_by_the_seat_even_when_another_device_cannot_send_text() {
    let (root, memory, device) = talk::ready_with(Custody::Browser).await;
    let seat = agency_proto::seat::Seat::new(id("desk"), "Desk").with_relays(vec![id("alice")]);
    agency_core::seats::add_seat(&root.node, &id("acme"), seat).unwrap();
    with_people(&root, "app", &[("desk", "desk"), ("billing", "desk")]);
    memory
        .lock()
        .unwrap()
        .to
        .insert("r-1".into(), "billing".into());
    let read = read(&root, "person/alice").await;
    assert_eq!(levels(&read, Action::AnswerFor, None), [Level::Can]);
    assert_eq!(
        levels(&read, Action::AnswerFor, Some(Custody::Browser)),
        [Level::Cannot]
    );
    let mut text = common::answer("a");
    text.text = " ".into();
    let refused = common::sign_answer(&root, &device, "r-1", text);
    let accepted = common::signed_answer(&root, &device, "r-1", "a");
    for (signed, can) in [(refused, false), (accepted, true)] {
        let result =
            agency_core::decisions::accept_envelope(&root.node, &id("acme"), &id("app"), signed)
                .await;
        if can {
            result.unwrap();
        } else {
            assert_eq!(result.unwrap_err().kind, ErrorKind::Forbidden);
        }
    }
    assert_eq!(memory.lock().unwrap().applied.len(), 1);
}

#[tokio::test]
async fn a_task_change_rechecks_ownership_even_after_a_favourable_read() {
    use agency_proto::ticket_change::Seen;
    use agency_proto::view::WorkStatus;
    use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};
    let (root, memory) = agent_team().await;
    let key = common::device(&root).await;
    let before = read(&root, "person/alice").await;
    assert_eq!(levels(&before, Action::SetStatus, None), [Level::Can]);
    assert_eq!(levels(&before, Action::Assign, None), [Level::Can]);
    assert!(levels(&before, Action::Prioritize, None).is_empty());
    let _member = joined_bob(&root).await;
    root.node
        .update_config(|cfg| cfg.teams[0].owner = id("bob"))
        .unwrap();
    let after = read(&root, "person/alice").await;
    assert_eq!(levels(&after, Action::SetStatus, None), [Level::Cannot]);
    let decision = Envelope {
        id: EnvelopeId::from_bytes([9; 16]),
        kind: EnvelopeKind::SetStatus,
        org: id("acme"),
        team: id("app"),
        target: "app#1".into(),
        payload: Payload {
            text: String::new(),
            choice: Some("done".into()),
            seen: Some(Seen {
                status: WorkStatus::Next,
                assignee: None,
            }),
        },
        account: root.node.account(),
        at: root.node.now_text(),
    };
    let signed = Signed::sign(Kind::Envelope, decision, key.public().device_id(), &key).unwrap();
    let refused =
        agency_core::decisions::accept_envelope(&root.node, &id("acme"), &id("app"), signed).await;
    assert_eq!(refused.unwrap_err().kind, ErrorKind::Forbidden);
    assert!(memory.lock().unwrap().changed.is_empty());
}

#[tokio::test]
async fn team_details_tickets_and_usage_match_signed_reads_for_both_roles() {
    use agency_core::{invites, read_auth::sign_read, tickets, usage, views};
    use agency_proto::Role;
    let (root, memory) = alice().await;
    offers(&root, &memory);
    memory.lock().unwrap().usage = Some(serde_json::from_value(json!({
        "org":"acme", "team":"app", "days":14, "generatedAt":root.node.now_text(), "byDay":[], "byPerson":[]
    })).unwrap());
    let (org, team) = (id("acme"), id("app"));
    for (name, role) in [("reader", Role::Member), ("answerer", Role::Answerer)] {
        let peer = common::node(name, common::memory_runtime().0).await;
        let link = invites::invite(&root.node, &org, None, role).unwrap();
        invites::join(&peer.node, &link, |_| true).await.unwrap();
        let page = read(&root, &format!("person/{name}")).await;
        let auth = |path| sign_read(peer.node.key(), &id(name), "GET", path, peer.node.now());
        let path = "/fed/v1/teams/acme/app/view";
        let details = views::hosted_view(&root.node, &org, &team, &auth(path), path)
            .await
            .unwrap();
        let request = auth("/fed/v1/teams/acme/app/tickets");
        let board = tickets::hosted_tickets(&root.node, &org, &team, &request).await;
        let costs = usage::hosted_usage(
            &root.node,
            &org,
            &team,
            14,
            &auth("/fed/v1/teams/acme/app/usage?days=14"),
        )
        .await;
        let outcomes = [
            (Action::ReadTeam, !details.view.people.is_empty()),
            (Action::ReadTickets, board.is_ok()),
            (Action::ReadUsage, costs.is_ok()),
        ];
        for (action, pass) in outcomes {
            assert_eq!(pass, role == Role::Member);
            let expected = if pass { Level::Can } else { Level::Cannot };
            assert_eq!(levels(&page, action, None), [expected]);
        }
        if role == Role::Answerer {
            for suffix in ["person/answerer", "person/unknown"] {
                let req = get(&peer, &format!("{BASE}/{suffix}"));
                assert_eq!(req.send().await.unwrap().status(), 403);
            }
        }
    }
}

#[tokio::test]
async fn a_missing_agent_is_unknown_even_when_the_grants_cannot_be_read() {
    let (root, _) = agent_team().await;
    std::fs::write(root.data_dir().join("agent-keys.json"), "not json").unwrap();
    for (subject, status) in [
        ("agent/missing", 404),
        ("agent/alice", 404),
        ("agent/app-lead", 503),
        ("person/alice", 200),
    ] {
        let reply = get(&root, &format!("{BASE}/{subject}"))
            .send()
            .await
            .unwrap();
        assert_eq!(reply.status(), status);
    }
}
