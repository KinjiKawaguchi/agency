//! The owner's app states, moves or takes out a project's aim (docs/protocol.md, "An aim, from the owner's client"):
//! asked of the root's node, held for `agency root-sign` when the root key asks for presence, signed at once when it does
//! not, checked again at signing, and worded so that no text someone wrote can read as another change in the prompt.
//! Alice's node is behind Access, with carol as a guest.
mod common;

use agency_core::aims::{self, AimChange};
use agency_core::departments::plan_team;
use agency_core::kpis;
use agency_core::orgs;
use agency_core::peer_about::PeerAbout;
use agency_core::pending_root::{self, MOST_HELD_AIMS_PER_ORG};
use agency_core::ErrorKind;
use agency_proto::about::{About, Capability};
use agency_proto::clock;
use agency_proto::org::{Allocation, TeamPlace, TeamPlan};
use agency_proto::outcome::{Aim, GoodWhen, Kpi, KpiKind, KpiUnit};
use agency_proto::refusal::RefusalCode;
use agency_proto::root_change::RootAnswer;
use common::access::{access_token, PUBLIC_HOST};
use common::guests::{with_guest, CAROL};
use common::{id, Running, TOKEN};
use reqwest::Method;
use serde_json::{json, Value};

const OWNER: &str = "alice@example.com";

fn kpi(name: &str, label: &str) -> Kpi {
    Kpi {
        id: id(name),
        label: label.into(),
        kind: KpiKind::Product,
        unit: KpiUnit::Percent,
        good_when: GoodWhen::Higher,
        shown_to_teams: false,
    }
}

/// Alice's node with a plan for team `app`, the KPIs `activation` ("Activation") and `retention` ("Retention"), and carol a guest.
async fn alice_with_a_plan() -> Running {
    let (alice, _) = with_guest().await;
    let allocation = Allocation {
        new_feature: 40,
        improvement: 20,
        maintenance: 20,
        debt: 15,
        incident: 5,
    };
    plan_team(
        &alice.node,
        &id("acme"),
        &id("app"),
        Some(TeamPlan::new(allocation, 500)),
    )
    .unwrap();
    for (name, label) in [("activation", "Activation"), ("retention", "Retention")] {
        kpis::add(&alice.node, &id("acme"), kpi(name, label)).unwrap();
    }
    alice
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

fn aims_of(alice: &Running) -> Vec<(String, String)> {
    let team = body(alice).team(&id("app")).unwrap().clone();
    let aims = team.plan.map(|plan| plan.aims).unwrap_or_default();
    aims.into_iter()
        .map(|aim: Aim| (aim.epic, aim.kpi.to_string()))
        .collect()
}

fn set(epic: &str, kpi: &str) -> AimChange {
    AimChange::Set {
        team: id("app"),
        epic: epic.into(),
        kpi: id(kpi),
        replaces: None,
    }
}

fn clear(epic: &str, kpi: &str) -> AimChange {
    AimChange::Clear {
        team: id("app"),
        epic: epic.into(),
        kpi: id(kpi),
    }
}

fn pending(answer: RootAnswer) -> String {
    match answer {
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

#[tokio::test]
async fn with_a_root_key_that_asks_for_presence_an_aim_is_held_named_and_signed_by_root_sign() {
    let alice = alice_with_a_plan().await;
    alice.root_keys.ask_presence(true);
    let before = body(&alice).version;

    let handle =
        pending(aims::request(&alice.node, &id("acme"), set("app#10", "activation")).unwrap());
    assert_eq!(
        body(&alice).version,
        before,
        "nothing is signed by the request"
    );
    assert!(aims_of(&alice).is_empty());
    assert_eq!(held_ids(&alice), [handle]);
    assert!(
        alice.root_keys.prompts().is_empty(),
        "no prompt for a request"
    );

    let run = sign_all(&alice).await;
    assert_eq!(run.signed.len(), 1, "{:?}", run.dropped);
    assert_eq!(
        alice.root_keys.prompts(),
        [r#"Sign 1 change for acme: aim project "app#10" of team app at "Activation""#]
    );
    assert_eq!(body(&alice).version, before + 1);
    assert_eq!(
        aims_of(&alice),
        [("app#10".to_owned(), "activation".to_owned())]
    );
}

#[tokio::test]
async fn a_root_key_that_asks_for_nothing_signs_the_version_at_once() {
    let alice = alice_with_a_plan().await;
    let before = body(&alice).version;
    let answer = aims::request(&alice.node, &id("acme"), set("app#10", "activation")).unwrap();
    let RootAnswer::Signed(doc) = answer else {
        panic!("wanted a signed version")
    };
    assert_eq!(doc.body.version, before + 1);
    assert_eq!(
        aims_of(&alice),
        [("app#10".to_owned(), "activation".to_owned())]
    );
    assert!(held_ids(&alice).is_empty());

    let RootAnswer::Signed(cleared) =
        aims::request(&alice.node, &id("acme"), clear("app#10", "activation")).unwrap()
    else {
        panic!("wanted a signed version")
    };
    assert_eq!(cleared.body.version, before + 2);
    assert!(aims_of(&alice).is_empty());
}

#[tokio::test]
async fn an_aim_is_moved_to_another_kpi_in_one_version_and_one_prompt() {
    let alice = alice_with_a_plan().await;
    kpis::aim(
        &alice.node,
        &id("acme"),
        &id("app"),
        "app#10".into(),
        &id("activation"),
    )
    .unwrap();
    alice.root_keys.ask_presence(true);
    let before = body(&alice).version;
    let moved = AimChange::Set {
        team: id("app"),
        epic: "app#10".into(),
        kpi: id("retention"),
        replaces: Some(id("activation")),
    };
    pending(aims::request(&alice.node, &id("acme"), moved).unwrap());
    sign_all(&alice).await;
    assert_eq!(
        alice.root_keys.prompts(),
        [
            r#"Sign 1 change for acme: change the aim of project "app#10" of team app from "Activation" to "Retention""#
        ]
    );
    assert_eq!(body(&alice).version, before + 1, "one version");
    assert_eq!(
        aims_of(&alice),
        [("app#10".to_owned(), "retention".to_owned())]
    );
}

#[tokio::test]
async fn an_aim_is_taken_out_with_a_prompt_that_names_it() {
    let alice = alice_with_a_plan().await;
    kpis::aim(
        &alice.node,
        &id("acme"),
        &id("app"),
        "app#10".into(),
        &id("activation"),
    )
    .unwrap();
    alice.root_keys.ask_presence(true);
    pending(aims::request(&alice.node, &id("acme"), clear("app#10", "activation")).unwrap());
    sign_all(&alice).await;
    assert_eq!(
        alice.root_keys.prompts(),
        [r#"Sign 1 change for acme: take the aim "Activation" off project "app#10" of team app"#]
    );
    assert!(aims_of(&alice).is_empty());
}

#[tokio::test]
async fn the_same_request_again_while_one_waits_answers_the_same_handle() {
    let alice = alice_with_a_plan().await;
    alice.root_keys.ask_presence(true);
    let first =
        pending(aims::request(&alice.node, &id("acme"), set("app#10", "activation")).unwrap());
    let again =
        pending(aims::request(&alice.node, &id("acme"), set("app#10", "activation")).unwrap());
    assert_eq!(first, again);
    let other =
        pending(aims::request(&alice.node, &id("acme"), set("app#10", "retention")).unwrap());
    assert_ne!(first, other);
    assert_eq!(held_ids(&alice).len(), 2);
}

#[tokio::test]
async fn a_request_the_plan_cannot_take_is_refused_at_once_with_its_reason() {
    let alice = alice_with_a_plan().await;
    let org = id("acme");
    let refused = |change: AimChange| aims::request(&alice.node, &org, change).unwrap_err();

    assert_eq!(
        refused(set("app#10", "nonesuch")).kind,
        ErrorKind::Conflict,
        "a KPI the org lists not"
    );
    let unknown_team = AimChange::Set {
        team: id("nonesuch"),
        epic: "app#10".into(),
        kpi: id("activation"),
        replaces: None,
    };
    assert_eq!(refused(unknown_team).kind, ErrorKind::NotFound);
    let clears_in_unknown_team = AimChange::Clear {
        team: id("nonesuch"),
        epic: "app#10".into(),
        kpi: id("activation"),
    };
    assert_eq!(
        refused(clears_in_unknown_team).kind,
        ErrorKind::NotFound,
        "a team that is not there is not an aim that is not there"
    );
    assert_eq!(
        refused(clear("app#10", "activation")).kind,
        ErrorKind::Conflict,
        "an aim that is not there"
    );
    let moves_nothing = AimChange::Set {
        team: id("app"),
        epic: "app#10".into(),
        kpi: id("retention"),
        replaces: Some(id("activation")),
    };
    let no_aim = refused(moves_nothing);
    assert_eq!(no_aim.kind, ErrorKind::Conflict, "no aim to replace");
    assert_eq!(no_aim.code, Some(RefusalCode::AimMissing));
    let unlisted = AimChange::Set {
        team: id("app"),
        epic: "app#10".into(),
        kpi: id("retention"),
        replaces: Some(id("nonesuch")),
    };
    let unlisted = refused(unlisted);
    assert_eq!(
        unlisted.kind,
        ErrorKind::Conflict,
        "a KPI to replace the org lists not"
    );
    assert_eq!(unlisted.code, Some(RefusalCode::KpiUnlisted));

    kpis::aim(
        &alice.node,
        &org,
        &id("app"),
        "app#10".into(),
        &id("activation"),
    )
    .unwrap();
    assert_eq!(
        refused(set("app#10", "activation")).kind,
        ErrorKind::Conflict,
        "a repeat"
    );

    for bad in ["", "has space", "quote\"d", "line\nbreak", &"a".repeat(121)] {
        assert_eq!(
            refused(set(bad, "retention")).kind,
            ErrorKind::BadRequest,
            "{bad:?}"
        );
    }
    for bad in ["", &"a".repeat(201)] {
        assert_eq!(
            refused(clear(bad, "activation")).kind,
            ErrorKind::BadRequest,
            "{bad:?}"
        );
    }
    assert!(held_ids(&alice).is_empty());
}

#[tokio::test]
async fn a_team_with_no_plan_cannot_have_aims() {
    let alice = alice_with_a_plan().await;
    plan_team(&alice.node, &id("acme"), &id("app"), None).unwrap();
    let refused = aims::request(&alice.node, &id("acme"), set("app#10", "activation")).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert_eq!(refused.code, Some(RefusalCode::PlanMissing));
    assert!(
        refused.message.contains("has no plan"),
        "{}",
        refused.message
    );
}

#[tokio::test]
async fn a_team_over_fifty_aims_is_refused() {
    let alice = alice_with_a_plan().await;
    for n in 0..50 {
        kpis::aim(
            &alice.node,
            &id("acme"),
            &id("app"),
            format!("app#{n}"),
            &id("activation"),
        )
        .unwrap();
    }
    let refused = aims::request(&alice.node, &id("acme"), set("app#99", "activation")).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert!(refused.message.contains("50 aims"), "{}", refused.message);
}

#[tokio::test]
async fn a_node_that_does_not_hold_the_root_key_takes_no_aim_change() {
    let (alice, _) = common::alice().await;
    let bob = common::joined_bob(&alice).await;
    let refused = aims::request(&bob.node, &id("acme"), set("app#10", "activation")).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert!(
        refused.message.contains("does not hold the root key"),
        "{}",
        refused.message
    );
}

#[tokio::test]
async fn a_held_change_is_checked_again_when_it_is_signed() {
    let alice = alice_with_a_plan().await;
    alice.root_keys.ask_presence(true);
    pending(aims::request(&alice.node, &id("acme"), set("app#10", "activation")).unwrap());
    // The plan is cleared while the change waits.
    plan_team(&alice.node, &id("acme"), &id("app"), None).unwrap();
    let before = body(&alice).version;
    let run = sign_all(&alice).await;
    assert!(run.signed.is_empty());
    assert_eq!(run.dropped.len(), 1);
    assert!(
        run.dropped[0].1.contains("has no plan"),
        "{}",
        run.dropped[0].1
    );
    assert_eq!(body(&alice).version, before, "nothing was signed");
    assert!(
        held_ids(&alice).is_empty(),
        "a change that cannot be signed is dropped"
    );
}

#[tokio::test]
async fn an_aim_that_someone_else_made_a_repeat_while_it_waited_is_dropped() {
    let alice = alice_with_a_plan().await;
    alice.root_keys.ask_presence(true);
    pending(aims::request(&alice.node, &id("acme"), set("app#10", "activation")).unwrap());
    kpis::aim(
        &alice.node,
        &id("acme"),
        &id("app"),
        "app#10".into(),
        &id("activation"),
    )
    .unwrap();
    let run = sign_all(&alice).await;
    assert!(run.signed.is_empty());
    assert!(
        run.dropped[0].1.contains("already aims"),
        "{}",
        run.dropped[0].1
    );
}

/// RED-116: a project's name that the commands let through is free text, and it must not be able to end the quote in the
/// presence prompt and read as another change.
#[tokio::test]
async fn a_crafted_project_name_stays_inside_its_quotes_in_the_prompt() {
    let alice = alice_with_a_plan().await;
    let crafted = "x\" of team app at \"Activation\"; take the aim \"Retention\" off project \"y\\";
    kpis::aim(
        &alice.node,
        &id("acme"),
        &id("app"),
        crafted.into(),
        &id("activation"),
    )
    .unwrap();
    alice.root_keys.ask_presence(true);
    pending(aims::request(&alice.node, &id("acme"), clear(crafted, "activation")).unwrap());

    let waiting = pending_root::waiting(&alice.node).unwrap();
    let current = body(&alice);
    let words = waiting[0].named(&current);
    let expected_epic =
        r#""x\" of team app at \"Activation\"; take the aim \"Retention\" off project \"y\\""#;
    assert_eq!(
        words,
        format!(r#"take the aim "Activation" off project {expected_epic} of team app"#)
    );
    sign_all(&alice).await;
    assert_eq!(
        alice.root_keys.prompts(),
        [format!(
            r#"Sign 1 change for acme: take the aim "Activation" off project {expected_epic} of team app"#
        )]
    );
    assert!(aims_of(&alice).is_empty());
}

#[tokio::test]
async fn a_kpi_label_that_someone_wrote_is_quoted_and_escaped_too() {
    let alice = alice_with_a_plan().await;
    kpis::change(
        &alice.node,
        &id("acme"),
        &id("activation"),
        kpis::Change {
            label: Some("A\" off project \"b".into()),
            ..kpis::Change::default()
        },
    )
    .unwrap();
    alice.root_keys.ask_presence(true);
    pending(aims::request(&alice.node, &id("acme"), set("app#10", "activation")).unwrap());
    sign_all(&alice).await;
    assert_eq!(
        alice.root_keys.prompts(),
        [r#"Sign 1 change for acme: aim project "app#10" of team app at "A\" off project \"b""#]
    );
}

/// RED-117: aim changes have a limit of their own, so that a process on this machine that the node serves as its
/// owner cannot fill the places that a join or a device change needs.
#[tokio::test]
async fn aim_changes_have_a_limit_of_their_own_and_leave_the_other_held_changes_their_five() {
    let alice = alice_with_a_plan().await;
    alice.root_keys.ask_presence(true);
    // A change of another kind is held first: it takes nothing from the places for aims.
    let first = agency_proto::AccountKey::from_seed([0x3f; 32]);
    agency_core::devices::add_device_kept(&alice.node, "Phone first", &first.public(), None, None)
        .await
        .unwrap();
    assert_eq!(held_ids(&alice).len(), 1);
    for n in 0..MOST_HELD_AIMS_PER_ORG {
        pending(
            aims::request(
                &alice.node,
                &id("acme"),
                set(&format!("app#{n}"), "activation"),
            )
            .unwrap(),
        );
    }
    let refused = aims::request(&alice.node, &id("acme"), set("app#99", "activation")).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert!(
        refused
            .message
            .contains("too many changes from the owner's app"),
        "{}",
        refused.message
    );
    assert_eq!(held_ids(&alice).len(), MOST_HELD_AIMS_PER_ORG + 1);

    // The same request again still answers its handle: it holds nothing more.
    let first =
        pending(aims::request(&alice.node, &id("acme"), set("app#0", "activation")).unwrap());
    assert!(held_ids(&alice).contains(&first));

    // The places of the account for the other changes are all free: five device changes in all are held beside the aims.
    for n in 0..4u8 {
        let key = agency_proto::AccountKey::from_seed([0x40 + n; 32]);
        agency_core::devices::add_device_kept(
            &alice.node,
            &format!("Phone {n}"),
            &key.public(),
            None,
            None,
        )
        .await
        .unwrap();
        assert_eq!(
            held_ids(&alice).len(),
            MOST_HELD_AIMS_PER_ORG + usize::from(n) + 2,
            "device change {n}"
        );
    }
}

/// A node of the org that was read lately and does not list `orgAims` would refuse the version that carries the first aim,
/// so the request is refused at once, as `agency plan-aim` refuses it, and names the capability.
#[tokio::test]
async fn an_aim_is_refused_while_a_node_of_the_org_cannot_read_aims() {
    let alice = alice_with_a_plan().await;
    let url = "http://ext.example";
    let mut about = About::of_release("0.2.0");
    about
        .capabilities
        .retain(|name| name != Capability::OrgAims.name());
    let at = clock::format(alice.node.now());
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
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("ext"), "ext", url.to_owned()),
    )
    .unwrap();
    alice.root_keys.ask_presence(true);

    let refused = aims::request(&alice.node, &id("acme"), set("app#10", "activation")).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert!(refused.message.contains("orgAims"), "{}", refused.message);
    assert!(held_ids(&alice).is_empty());
}

/// A node that the org gains while a change waits, and that does not list `orgAims`, makes the held change fail at signing.
#[tokio::test]
async fn a_held_change_is_checked_for_the_nodes_of_the_org_again_when_it_is_signed() {
    let alice = alice_with_a_plan().await;
    alice.root_keys.ask_presence(true);
    pending(aims::request(&alice.node, &id("acme"), set("app#10", "activation")).unwrap());
    let url = "http://ext.example";
    let mut about = About::of_release("0.2.0");
    about
        .capabilities
        .retain(|name| name != Capability::OrgAims.name());
    let at = clock::format(alice.node.now());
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
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("ext"), "ext", url.to_owned()),
    )
    .unwrap();

    let run = sign_all(&alice).await;
    assert!(run.signed.is_empty());
    assert!(run.dropped[0].1.contains("orgAims"), "{}", run.dropped[0].1);
}

// The routes.

async fn call(
    running: &Running,
    method: Method,
    path: &str,
    email: &str,
    body: Option<Value>,
) -> (u16, Value) {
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

const SET: &str = "/api/orgs/acme/teams/app/aims";
const CLEAR: &str = "/api/orgs/acme/teams/app/aims/clear";

#[tokio::test]
async fn the_owner_asks_over_the_route_and_gets_the_handle_and_sees_the_change() {
    let alice = alice_with_a_plan().await;
    alice.root_keys.ask_presence(true);
    let (status, answer) = call(
        &alice,
        Method::POST,
        SET,
        OWNER,
        Some(json!({ "epic": "app#10", "kpi": "activation" })),
    )
    .await;
    assert_eq!(status, 202, "{answer}");
    let handle = answer["pending"].as_str().unwrap().to_owned();
    assert!(answer["message"]
        .as_str()
        .unwrap()
        .contains("agency root-sign"));
    assert_eq!(held_ids(&alice), std::slice::from_ref(&handle));

    let (status, me) = call(&alice, Method::GET, "/api/me", OWNER, None).await;
    assert_eq!(status, 200, "{me}");
    let changes = me["rootChanges"].as_array().unwrap();
    assert_eq!(changes.len(), 1, "{me}");
    let change = &changes[0];
    assert_eq!(change["id"], handle.as_str());
    assert_eq!(change["kind"], "setAim");
    assert_eq!(
        (
            change["team"].as_str(),
            change["epic"].as_str(),
            change["kpi"].as_str()
        ),
        (Some("app"), Some("app#10"), Some("activation"))
    );
    assert_eq!(change["member"], "alice");
    assert!(change.get("replaces").is_none(), "{change}");
    assert_eq!(
        change["what"],
        r#"aim project "app#10" of team app at "activation""#
    );
}

#[tokio::test]
async fn over_the_route_a_root_key_that_asks_for_nothing_answers_the_version() {
    let alice = alice_with_a_plan().await;
    let before = body(&alice).version;
    let (status, answer) = call(
        &alice,
        Method::POST,
        SET,
        OWNER,
        Some(json!({ "epic": "app#10", "kpi": "activation" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        answer,
        json!({ "org": "acme", "team": "app", "version": before + 1 })
    );
    let (status, answer) = call(
        &alice,
        Method::POST,
        CLEAR,
        OWNER,
        Some(json!({ "epic": "app#10", "kpi": "activation" })),
    )
    .await;
    assert_eq!(status, 200, "{answer}");
    assert!(aims_of(&alice).is_empty());
}

#[tokio::test]
async fn nobody_but_the_owner_changes_an_aim_and_the_refusal_says_nothing_of_the_org() {
    let alice = alice_with_a_plan().await;
    alice.root_keys.ask_presence(true);
    let aim = json!({ "epic": "app#10", "kpi": "activation" });
    for path in [SET, CLEAR] {
        let (status, answer) = call(&alice, Method::POST, path, CAROL, Some(aim.clone())).await;
        assert_eq!(status, 403, "{path}: {answer}");
        let words = answer.to_string();
        assert!(
            !words.contains("activation") && !words.contains("app#10"),
            "{words}"
        );
        let (status, _) = call(
            &alice,
            Method::POST,
            path,
            "dave@example.com",
            Some(aim.clone()),
        )
        .await;
        assert_eq!(status, 403, "{path}: a stranger");
    }
    assert!(held_ids(&alice).is_empty());
}

#[tokio::test]
async fn the_route_refuses_what_the_request_refuses_with_the_status_the_protocol_names() {
    let alice = alice_with_a_plan().await;
    let post =
        |path: &'static str, body: Value| call(&alice, Method::POST, path, OWNER, Some(body));
    assert_eq!(
        post(
            SET,
            json!({ "epic": "app#10", "kpi": "activation", "other": 1 })
        )
        .await
        .0,
        400,
        "an unknown field"
    );
    assert_eq!(
        post(SET, json!({ "epic": "has space", "kpi": "activation" }))
            .await
            .0,
        400
    );
    assert_eq!(
        post(SET, json!({ "epic": "app#10", "kpi": "Not An Id" }))
            .await
            .0,
        400
    );
    assert_eq!(
        post(
            CLEAR,
            json!({ "epic": "app#10", "kpi": "activation", "replaces": "retention" })
        )
        .await
        .0,
        400
    );
    assert_eq!(
        post(SET, json!({ "epic": "app#10", "kpi": "nonesuch" }))
            .await
            .0,
        409
    );
    assert_eq!(
        post(CLEAR, json!({ "epic": "app#10", "kpi": "activation" }))
            .await
            .0,
        409,
        "no such aim"
    );
    let (status, _) = call(
        &alice,
        Method::POST,
        "/api/orgs/acme/teams/nonesuch/aims",
        OWNER,
        Some(json!({ "epic": "app#10", "kpi": "activation" })),
    )
    .await;
    assert_eq!(status, 404);
    let (status, _) = call(
        &alice,
        Method::POST,
        "/api/orgs/nonesuch/teams/app/aims",
        OWNER,
        Some(json!({ "epic": "app#10", "kpi": "activation" })),
    )
    .await;
    assert_eq!(status, 404);
    plan_team(&alice.node, &id("acme"), &id("app"), None).unwrap();
    let (status, answer) = post(SET, json!({ "epic": "app#10", "kpi": "activation" })).await;
    assert_eq!(status, 409);
    assert_eq!(answer["code"], "planMissing", "{answer}");
    assert!(answer.to_string().contains("has no plan"), "{answer}");
}
