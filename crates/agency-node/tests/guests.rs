//! A guest: a member this node hosts, signed in through Access with the email its record names. It reaches
//! only the routes of its own table, scoped to its member, and never writes as the owner.
mod common;

use agency_core::guests::{self, Guest};
use agency_core::orgs;
use agency_proto::org::TeamPlace;
use agency_proto::page::LibraryUrl;
use agency_proto::view::Request;
use agency_proto::{AccountKey, Timestamp};
use common::access::{access_token, PUBLIC_HOST};
use common::guests::{call, with_guest, with_guest_and_runtime, CAROL};
use common::handoff::{confirm, loopback, VERIFIER};
use common::id;
use reqwest::Method;
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[tokio::test]
async fn a_guest_is_not_given_the_repository_of_the_team_the_owner_is() {
    let (alice, _) = with_guest().await;
    alice
        .node
        .update_config(|config| {
            config.teams[0] = config.teams[0]
                .clone()
                .with_delivery(vec!["acme/app".into()]);
        })
        .unwrap();
    let (_, owner) = call(&alice, Method::GET, "/api/me", "alice@example.com", None).await;
    assert_eq!(owner["orgs"][0]["teams"][0]["repository"], "acme/app");

    let (status, guest) = call(&alice, Method::GET, "/api/me", CAROL, None).await;
    assert_eq!(status, 200, "{guest}");
    assert_eq!(guest["orgs"][0]["teams"][0]["id"], "app");
    assert!(
        guest["orgs"][0]["teams"][0].get("repository").is_none(),
        "a repository's name is the owner's to give out: {guest}"
    );
}

#[tokio::test]
async fn a_guest_reads_its_own_member_org_and_requests_and_nothing_of_the_owners() {
    let (alice, _) = with_guest().await;
    let (status, me) = call(&alice, Method::GET, "/api/me", CAROL, None).await;
    assert_eq!(status, 200, "{me}");
    assert_eq!(me["account"]["id"], "carol");
    assert_eq!(me["guest"], json!({ "member": "carol", "org": "acme" }));
    assert_eq!(me["funding"], json!([]));
    assert!(
        me.get("homeNodes").is_none() && me.get("rootChanges").is_none(),
        "{me}"
    );
    assert_eq!(me["orgs"][0]["teams"][0]["id"], "app");

    // A request the node filed for a broken rule in the team is the owner's: a guest's snapshot lists none.
    let filed = json!({
        "requests": [{
            "rule": { "org": "acme", "unit": "app", "plugin": "deps", "rule": "critical" },
            "id": "r-9",
            "filedAt": "2026-11-24T11:59:00Z"
        }]
    });
    std::fs::write(
        alice.data_dir().join("rule-breakings.json"),
        filed.to_string(),
    )
    .unwrap();
    let (status, team) = call(
        &alice,
        Method::GET,
        "/api/orgs/acme/teams/app/view",
        CAROL,
        None,
    )
    .await;
    assert_eq!(status, 200, "{team}");
    let ids: Vec<&str> = team["view"]["requests"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| one["id"].as_str().unwrap())
        .collect();
    assert_eq!(ids, ["r-2"], "only the request addressed to carol");
    assert_eq!(team.get("ruleRequests"), None, "{team}");
    assert_eq!(
        team["view"]["people"],
        json!([]),
        "nothing of the team's people"
    );

    let (status, devices) = call(&alice, Method::GET, "/api/devices", CAROL, None).await;
    assert_eq!(status, 200, "{devices}");
    assert_eq!(devices["orgs"][0]["devices"].as_array().unwrap().len(), 1);
    assert!(
        devices.get("node").is_none() && devices["requests"] == json!([]),
        "{devices}"
    );
}

/// A path of the route table with its parameters filled in for alice's org.
fn filled(pattern: &str) -> String {
    pattern
        .replace("{org}", "acme")
        .replace("{team}", "app")
        .replace("{token}", &"ab12".repeat(16))
        .replace("{id}", "x")
}

#[tokio::test]
async fn every_route_outside_the_guest_table_refuses_a_guest_and_answers_the_owner() {
    let (alice, _) = with_guest().await;
    let guest_routes = agency_adapters::client_api::guest_routes();
    let owners: Vec<(&str, &str)> = agency_adapters::client_api::routes_behind_the_guard()
        .into_iter()
        .filter(|route| !guest_routes.contains(route))
        .collect();
    assert!(owners.len() >= 12, "{owners:?}");
    for (method, pattern) in owners {
        let method = Method::from_bytes(method.as_bytes()).unwrap();
        let path = filled(pattern);
        let body = (method != Method::GET).then(|| json!({}));
        let (status, answer) = call(&alice, method.clone(), &path, CAROL, body.clone()).await;
        assert_eq!(
            status,
            common::claims::refused_status(method.as_str(), pattern),
            "a guest: {method} {path}: {answer}"
        );
        let (mut status, mut answer): (u16, Value) =
            call(&alice, method.clone(), &path, "alice@example.com", body).await;
        // A route of the node's own machine only (`/metrics`) is reached by a local read instead.
        if status == 403 && method == Method::GET {
            let (local, read) =
                common::body(common::get(&alice, &path).send().await.unwrap()).await;
            (status, answer) = (local.as_u16(), read);
        }
        // A route that is not there answers "no such route" (or 405 for a method it lacks); a real one may
        // answer 404 for a reason of its own (no Web Push set up), but never that.
        let is_missing = status == 405 || (status == 404 && answer["error"] == "no such route");
        // The desktop app's sign-in confirmation takes only its page's form, never the write token and JSON that
        // `call` sends: its own refusal says the route is there.
        let is_page_only = status == 403
            && answer["error"]
                == "the desktop app's sign-in is confirmed only on the node's own page";
        assert!(
            (status != 403 || is_page_only) && !is_missing,
            "the owner reaches {method} {path}, so the route is real: {status} {answer}"
        );
    }
    let elsewhere: [(Method, &str); 4] = [
        (Method::GET, "/api/orgs/other/teams/app/view"),
        (Method::POST, "/api/orgs/other/teams/app/envelopes"),
        (Method::GET, "/api/me/"),
        (Method::HEAD, "/api/orgs/acme"),
    ];
    for (method, path) in elsewhere {
        let body = (method == Method::POST).then(|| json!({}));
        let (status, answer) = call(&alice, method.clone(), path, CAROL, body).await;
        assert_eq!(status, 403, "a guest: {method} {path}: {answer}");
    }
}

#[tokio::test]
async fn a_guest_changes_no_device_of_another_org_or_member() {
    use agency_proto::device::{DeviceChange, DeviceOp};
    use agency_proto::{Kind, Signed};
    let (alice, laptop) = with_guest().await;
    for (org, account) in [("other", "carol"), ("acme", "alice")] {
        let change = DeviceChange {
            org: id(org),
            account: id(account),
            op: DeviceOp::Remove {
                device: laptop.public().device_id(),
            },
            at: Timestamp::parse(&alice.node.now_text()).unwrap(),
        };
        let signed =
            Signed::sign(Kind::Device, change, laptop.public().device_id(), &laptop).unwrap();
        let (status, answer) = call(
            &alice,
            Method::POST,
            "/api/devices/changes",
            CAROL,
            Some(json!(signed)),
        )
        .await;
        assert_eq!(status, 403, "{org}/{account}: {answer}");
    }
}

#[tokio::test]
async fn a_guest_loads_the_web_client_but_not_the_app_sign_in() {
    let (alice, _) = with_guest().await;
    let page = reqwest::Client::new()
        .get(format!("{}/desk", alice.url()))
        .header("host", PUBLIC_HOST)
        .header("cf-ray", "1")
        .header("cf-access-jwt-assertion", access_token(CAROL, |_| {}))
        .send()
        .await
        .unwrap();
    assert_ne!(
        page.status().as_u16(),
        403,
        "the page lets the guest shell run"
    );
}

#[tokio::test]
async fn the_owners_email_wins_and_a_record_whose_member_is_not_hosted_admits_no_one() {
    let (alice, _) = with_guest().await;
    guests::keep(
        &alice.node,
        &Guest::new("alice@example.com", id("acme"), id("carol")),
    )
    .unwrap();
    let (_, me) = call(&alice, Method::GET, "/api/me", "alice@example.com", None).await;
    assert!(
        me.get("guest").is_none(),
        "the owner is never a guest: {me}"
    );

    guests::keep(
        &alice.node,
        &Guest::new("dan@example.com", id("acme"), id("alice")),
    )
    .unwrap();
    let (_, me) = call(&alice, Method::GET, "/api/me", "dan@example.com", None).await;
    assert!(me.get("guest").is_none(), "alice is not hosted: {me}");
}

#[tokio::test]
async fn a_guest_decides_only_as_its_member_and_never_as_the_owner() {
    use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};
    let (alice, laptop) = with_guest().await;
    let envelope = |account: &str, target: &str| Envelope {
        id: EnvelopeId::from_bytes([0x82; 16]),
        org: id("acme"),
        team: id("app"),
        kind: EnvelopeKind::Answer,
        target: target.into(),
        payload: Payload {
            text: String::new(),
            choice: Some("ok".into()),
            seen: None,
        },
        account: id(account),
        at: alice.node.now_text(),
    };
    let signed = |body: Envelope| json!({ "envelope": Signed::sign(Kind::Envelope, body, laptop.public().device_id(), &laptop).unwrap() });
    let as_owner = signed(envelope("alice", "r-1"));
    let (status, answer) = call(
        &alice,
        Method::POST,
        "/api/orgs/acme/teams/app/envelopes",
        CAROL,
        Some(as_owner),
    )
    .await;
    assert_eq!(status, 403, "a guest never decides as the owner: {answer}");

    let as_carol = signed(envelope("carol", "r-2"));
    let (status, answer) = call(
        &alice,
        Method::POST,
        "/api/orgs/acme/teams/app/envelopes",
        CAROL,
        Some(as_carol),
    )
    .await;
    assert_eq!(
        (status, &answer["outcome"]),
        (202, &json!("queued")),
        "{answer}"
    );
    agency_core::outbox::deliver_due(&alice.node).await.unwrap();
    let (_, log) = call(&alice, Method::GET, "/api/decisions", CAROL, None).await;
    assert_eq!(log["entries"].as_array().unwrap().len(), 1, "{log}");
    assert_eq!(log["entries"][0]["state"]["kind"], "applied", "{log}");
    let (_, owners) = call(
        &alice,
        Method::GET,
        "/api/decisions",
        "alice@example.com",
        None,
    )
    .await;
    assert_eq!(
        owners["entries"],
        json!([]),
        "the owner's log is not the guest's: {owners}"
    );
}

#[tokio::test]
async fn me_has_no_guest_key_at_all_for_the_owner_a_local_request_or_another_sign_in() {
    let (alice, _) = with_guest().await;
    let (status, me) = call(&alice, Method::GET, "/api/me", "alice@example.com", None).await;
    assert_eq!(status, 200, "{me}");
    assert!(me.as_object().unwrap().get("guest").is_none(), "{me}");
    let (status, other) = call(&alice, Method::GET, "/api/me", "erin@example.com", None).await;
    assert_eq!(status, 403, "another sign-in reads no me at all: {other}");
    let (_, local) = common::body(common::get(&alice, "/api/me").send().await.unwrap()).await;
    assert!(local.as_object().unwrap().get("guest").is_none(), "{local}");
}

#[tokio::test]
async fn a_guest_decides_in_no_team_on_another_node_so_nothing_is_logged_for_a_seat_it_does_not_answer(
) {
    use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};
    let (alice, laptop) = with_guest().await;
    // bob's node is read already and speaks everything this release does.
    let read_at = agency_proto::clock::format(alice.node.now());
    let entry = agency_core::peer_about::PeerAbout {
        about: Some(agency_proto::about::About::of_release("0.3.0")),
        read_at: Some(read_at.clone()),
        tried_at: read_at,
        ..agency_core::peer_about::PeerAbout::default()
    };
    alice
        .node
        .store()
        .save_peer_abouts(
            &id("acme"),
            &BTreeMap::from([("https://bob.example".to_owned(), entry)]),
        )
        .unwrap();
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id("web"), "Web", "https://bob.example"),
    )
    .unwrap();
    let envelope = Envelope {
        id: EnvelopeId::from_bytes([0x83; 16]),
        org: id("acme"),
        team: id("web"),
        kind: EnvelopeKind::Answer,
        target: "r-9".into(),
        payload: Payload {
            text: String::new(),
            choice: Some("ok".into()),
            seen: None,
        },
        account: id("carol"),
        at: alice.node.now_text(),
    };
    let body = json!({ "envelope": Signed::sign(Kind::Envelope, envelope, laptop.public().device_id(), &laptop).unwrap() });
    let (status, answer) = call(
        &alice,
        Method::POST,
        "/api/orgs/acme/teams/web/envelopes",
        CAROL,
        Some(body),
    )
    .await;
    assert_eq!(status, 404, "{answer}");
    let (_, log) = call(&alice, Method::GET, "/api/decisions", CAROL, None).await;
    assert_eq!(log["entries"], json!([]), "{log}");
}

#[tokio::test]
async fn a_record_on_a_node_that_is_not_the_roots_admits_no_one() {
    let (alice, _) = with_guest().await;
    let (_, me) = call(&alice, Method::GET, "/api/me", CAROL, None).await;
    assert!(
        me.get("guest").is_some(),
        "carol is a guest while alice is root: {me}"
    );
    // The org as a node that is not its root holds it: bob's root, kept as read.
    let mut doc = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    doc.body.root.account = id("bob");
    doc.body.root.public_key = AccountKey::from_seed([0x84; 32]).public();
    alice.replace_kept_version(&doc);
    let (_, me) = call(&alice, Method::GET, "/api/me", CAROL, None).await;
    assert!(
        me.get("guest").is_none(),
        "only the root's node hosts members: {me}"
    );
}

#[tokio::test]
async fn an_envelope_of_another_account_under_a_kept_id_is_a_conflict_even_after_its_parcel_is_gone(
) {
    use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};
    let (alice, laptop) = with_guest().await;
    let owners_device = common::device(&alice).await;
    let envelope = |account: &str| Envelope {
        id: EnvelopeId::from_bytes([0x83; 16]),
        org: id("acme"),
        team: id("app"),
        kind: EnvelopeKind::Answer,
        target: "r-2".into(),
        payload: Payload {
            text: String::new(),
            choice: Some("ok".into()),
            seen: None,
        },
        account: id(account),
        at: alice.node.now_text(),
    };
    let send = |who: &'static str, account: &str, key: &AccountKey| {
        let body = json!({ "envelope": Signed::sign(Kind::Envelope, envelope(account), key.public().device_id(), key).unwrap() });
        call(
            &alice,
            Method::POST,
            "/api/orgs/acme/teams/app/envelopes",
            who,
            Some(body),
        )
    };
    let (status, answer) = send(CAROL, "carol", &laptop).await;
    assert_eq!(status, 202, "{answer}");
    agency_core::outbox::deliver_due(&alice.node).await.unwrap();

    let (status, answer) = send(CAROL, "carol", &laptop).await;
    assert_eq!(
        status, 200,
        "the same envelope again is the kept one: {answer}"
    );
    let (status, answer) = send("alice@example.com", "alice", &owners_device).await;
    assert_eq!(
        status, 409,
        "the same id for the owner is another decision: {answer}"
    );
}

/// The reads an unknown sign-in must not make: each one answered only to the owner or a guest.
const OWNERS_READS: [&str; 5] = [
    "/api/orgs/acme/teams/app/view",
    "/api/orgs/acme",
    "/api/me",
    "/api/session",
    "/api/decisions",
];

#[tokio::test]
async fn a_guest_whose_member_left_the_org_is_refused_everywhere_and_never_read_as_the_owner() {
    let (alice, _) = with_guest().await;
    orgs::amend(&alice.node, &id("acme"), |body| {
        body.people.retain(|person| person.id != id("carol"));
        Ok(())
    })
    .unwrap();
    for path in OWNERS_READS {
        let (status, answer) = call(&alice, Method::GET, path, CAROL, None).await;
        assert_eq!(status, 403, "{path}: {answer}");
    }
    let (status, _) = call(&alice, Method::GET, "/api/me", "alice@example.com", None).await;
    assert_eq!(status, 200, "the owner still reads");
}

#[tokio::test]
async fn a_sign_in_without_an_email_or_with_another_one_is_refused_everywhere() {
    let (alice, _) = with_guest().await;
    let tokens = [
        access_token("", |claims| {
            claims.as_object_mut().unwrap().remove("email");
            claims["common_name"] = json!("a-service-token");
        }),
        access_token("dan@example.com", |_| {}),
    ];
    for token in tokens {
        for path in OWNERS_READS.iter().chain(&["/desk"]) {
            let response = reqwest::Client::new()
                .get(format!("{}{path}", alice.url()))
                .header("host", PUBLIC_HOST)
                .header("cf-ray", "1")
                .header("cf-access-jwt-assertion", &token)
                .send()
                .await
                .unwrap();
            assert_eq!(response.status().as_u16(), 403, "{path}");
        }
    }
}

/// Turns the desktop app's loopback sign-in on for `running`, as its owner would.
async fn with_loopback_sign_in(running: &mut common::Running) {
    running
        .node
        .update_config(|config| {
            if let Some(access) = config.access.as_mut() {
                access.allow_loopback_sign_in = true;
            }
        })
        .unwrap();
    running.restart().await;
}

#[tokio::test]
async fn a_guest_cannot_confirm_the_desktop_apps_sign_in_even_from_its_page() {
    let (mut alice, _) = with_guest().await;
    with_loopback_sign_in(&mut alice).await;
    let body = loopback(VERIFIER, "49152");
    let refused = confirm(&alice, &body, CAROL).send().await.unwrap();
    assert_eq!(refused.status(), 403, "a guest, from the node's own page");
    assert!(refused.headers().get("location").is_none());
    let owner = confirm(&alice, &body, "alice@example.com")
        .send()
        .await
        .unwrap();
    assert_eq!(
        owner.status(),
        303,
        "the same post as the owner's is taken: the refusal is the guest's"
    );
}

#[tokio::test]
async fn a_guest_and_the_owner_reach_the_libraries_of_pages_and_an_address_off_the_list_fetches_nothing(
) {
    let (alice, _) = with_guest().await;
    for who in [CAROL, "alice@example.com"] {
        let off = "/api/page-libs?url=https%3A%2F%2Fesm.sh%2Freact%4018.3.1%2Fx.js";
        let (status, answer) = call(&alice, Method::GET, off, who, None).await;
        assert_eq!(status, 400, "{who}: {answer}");
        assert!(
            answer["error"]
                .as_str()
                .unwrap()
                .starts_with("the library is not on the list: "),
            "{who}: {answer}"
        );
        let (status, answer) = call(&alice, Method::GET, "/api/page-libs", who, None).await;
        assert_eq!(status, 400, "{who}: {answer}");
        assert_eq!(answer["error"], "url is missing");
    }
    assert!(
        !alice.data_dir().join("page-libs").exists(),
        "nothing was fetched or kept"
    );
}

#[tokio::test]
async fn a_guest_has_a_library_fetched_only_when_a_page_of_its_own_view_names_it() {
    let (alice, _) = with_guest().await;
    let listed = "/api/page-libs?url=https%3A%2F%2Fcdn.jsdelivr.net%2Fnpm%2Freact%4018.3.1%2Fumd%2Freact.production.min.js";
    let (status, answer) = call(&alice, Method::GET, listed, CAROL, None).await;
    assert_eq!(status, 404, "{answer}");
    assert_eq!(answer["error"], "no page you are given names the library");
    assert!(
        !alice.data_dir().join("page-libs").exists(),
        "nothing was fetched or kept for a library no page of the guest's view names"
    );
}

const REACT: &str = "https://cdn.jsdelivr.net/npm/react@18.3.1/umd/react.production.min.js";

/// A request for carol (`finance`) whose page loads `library`, waiting for her answer.
fn request_with_a_page(alice: &common::Running, library: &str) -> Request {
    serde_json::from_value(json!({
        "id": "a-1", "kind": "question", "title": "Read the chart?", "context": "", "from": "lead", "to": "finance",
        "createdAt": alice.node.now_text(), "blocks": [], "options": [],
        "explanation": {
            "summary": "Read the chart?",
            "background": { "about": "A chart of the spread.", "whyNow": "The review is on 11/26.", "ifNobodyDecides": "Nothing." },
            "parts": [],
            "page": { "html": format!("<script src=\"{library}\"></script>"), "fallback": "A chart." }
        },
        "answerWith": { "kind": "answer", "target": "a-1" }
    }))
    .unwrap()
}

#[tokio::test]
async fn a_library_is_named_for_a_guest_once_a_page_of_its_own_view_names_it() {
    let (alice, _, memory) = with_guest_and_runtime().await;
    let carol = Guest::new(CAROL, id("acme"), id("carol"));
    let react = LibraryUrl::parse(REACT).unwrap();
    let names = || agency_core::guest_reads::names_library(&alice.node, &carol, &react);
    assert!(!names().await, "no page names it yet");
    memory
        .lock()
        .unwrap()
        .asked
        .push(request_with_a_page(&alice, REACT));
    assert!(names().await, "a page of a request carol answers names it");
}
