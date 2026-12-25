//! A unit's targets (agency#1509): `agency target-set` and `target-clear` on the root's node, and the owner's app asking
//! for the same change (docs/protocol.md, "A target, from the owner's client"), held for `agency root-sign` when the root
//! key asks for presence, signed at once when it does not, checked again at signing, and worded so that no label someone
//! wrote can read as another change in the prompt. A unit or a KPI that a target names is not removed.
//! Alice's node is behind Access, with carol as a guest.
mod common;

use agency_core::pending_root::{self, MOST_HELD_AIMS_PER_ORG};
use agency_core::ports::OrgStore;
use agency_core::targets::{self, TargetChange};
use agency_core::{kpis, units, ErrorKind};
use agency_proto::outcome::{GoodWhen, Kpi, KpiKind, KpiUnit};
use agency_proto::refusal::RefusalCode;
use agency_proto::root_change::RootAnswer;
use agency_proto::target::{Target, TargetValue};
use agency_proto::timestamp::Date;
use common::access::{access_token, PUBLIC_HOST};
use common::guests::{with_guest, CAROL};
use common::{id, put_org_in_units, Running, TOKEN};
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

/// Alice's org in units: `top`, and `app` ("App"), her team, below it; the KPIs `activation` ("Activation") and
/// `retention` ("Retention"); carol a guest.
async fn alice_in_units() -> Running {
    let (alice, _) = with_guest().await;
    put_org_in_units(
        &alice,
        json!([
            { "id": "top", "label": "Acme", "head": "alice" },
            { "id": "app", "label": "App", "parent": "top", "team": { "node": alice.url() } },
        ]),
        json!([]),
        &[("alice", "top")],
        "top",
    );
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

/// The targets of `unit` as (kpi, value, by).
fn targets_of(alice: &Running, unit: &str) -> Vec<(String, String, String)> {
    let body = body(alice);
    let shown = |one: &Target| {
        let (kpi, value, by) = (one.kpi.to_string(), one.value.as_str(), one.by.as_str());
        (kpi, value.to_owned(), by.to_owned())
    };
    body.targets_of(&id(unit)).iter().map(shown).collect()
}

fn target(kpi: &str, value: &str, by: &str) -> Target {
    Target::new(
        id(kpi),
        TargetValue::parse(value).unwrap(),
        Date::parse(by).unwrap(),
    )
}

fn set(unit: &str, kpi: &str, value: &str, by: &str) -> TargetChange {
    TargetChange::Set {
        unit: id(unit),
        target: target(kpi, value, by),
    }
}

fn clear(unit: &str, kpi: &str) -> TargetChange {
    TargetChange::Clear {
        unit: id(unit),
        kpi: id(kpi),
    }
}

fn request(alice: &Running, change: TargetChange) -> agency_core::Result<RootAnswer> {
    targets::request(&alice.node, &id("acme"), change)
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

fn row(kpi: &str, value: &str, by: &str) -> (String, String, String) {
    (kpi.to_owned(), value.to_owned(), by.to_owned())
}

// The commands.

#[tokio::test]
async fn the_commands_set_change_and_take_out_a_target_one_version_each() {
    let alice = alice_in_units().await;
    let org = id("acme");
    let before = body(&alice).version;
    targets::set(
        &alice.node,
        &org,
        &id("app"),
        target("activation", "40", "2027-01-31"),
    )
    .unwrap();
    assert_eq!(
        targets_of(&alice, "app"),
        [row("activation", "40", "2027-01-31")]
    );

    targets::set(
        &alice.node,
        &org,
        &id("app"),
        target("activation", "41.5", "2027-03-31"),
    )
    .unwrap();
    assert_eq!(
        targets_of(&alice, "app"),
        [row("activation", "41.5", "2027-03-31")],
        "a new value replaces the target for that KPI, never a second one"
    );
    let again = targets::set(
        &alice.node,
        &org,
        &id("app"),
        target("activation", "41.5", "2027-03-31"),
    );
    let again = again.unwrap_err();
    assert_eq!(again.kind, ErrorKind::Conflict, "the same target");
    assert_eq!(again.code, Some(RefusalCode::TargetExists));

    targets::set(
        &alice.node,
        &org,
        &id("top"),
        target("retention", "-3", "2026-12-31"),
    )
    .unwrap();
    targets::clear(&alice.node, &org, &id("app"), &id("activation")).unwrap();
    assert!(targets_of(&alice, "app").is_empty());
    assert_eq!(
        targets_of(&alice, "top"),
        [row("retention", "-3", "2026-12-31")]
    );
    assert_eq!(body(&alice).version, before + 4);

    let gone = targets::clear(&alice.node, &org, &id("app"), &id("activation")).unwrap_err();
    assert_eq!(gone.kind, ErrorKind::Conflict, "{}", gone.message);
    assert_eq!(gone.code, Some(RefusalCode::TargetMissing));
    let unlisted = targets::set(
        &alice.node,
        &org,
        &id("app"),
        target("nonesuch", "1", "2027-01-31"),
    );
    assert!(unlisted
        .unwrap_err()
        .message
        .contains("lists no KPI nonesuch"));
    let no_unit = targets::set(
        &alice.node,
        &org,
        &id("web"),
        target("activation", "1", "2027-01-31"),
    );
    assert_eq!(no_unit.unwrap_err().kind, ErrorKind::NotFound);
}

#[tokio::test]
async fn an_org_with_departments_and_teams_has_no_targets() {
    let (alice, _) = with_guest().await;
    kpis::add(&alice.node, &id("acme"), kpi("activation", "Activation")).unwrap();
    let refused = targets::set(
        &alice.node,
        &id("acme"),
        &id("app"),
        target("activation", "40", "2027-01-31"),
    )
    .unwrap_err();
    assert!(refused.message.contains("org-shape"), "{}", refused.message);
    let asked = request(&alice, set("app", "activation", "40", "2027-01-31")).unwrap_err();
    assert_eq!(asked.kind, ErrorKind::NotFound, "{}", asked.message);
}

#[tokio::test]
async fn a_unit_or_a_kpi_that_a_target_names_is_not_removed() {
    let alice = alice_in_units().await;
    let org = id("acme");
    units::add(
        &alice.node,
        &org,
        agency_proto::org_units::OrgUnit::new(id("web"), "Web").with_parent(Some(id("top"))),
    )
    .unwrap();
    targets::set(
        &alice.node,
        &org,
        &id("web"),
        target("activation", "40", "2027-01-31"),
    )
    .unwrap();

    let unit = units::remove(&alice.node, &org, &id("web")).unwrap_err();
    assert_eq!(unit.kind, ErrorKind::Conflict);
    assert!(
        unit.message.contains("target for activation"),
        "{}",
        unit.message
    );
    let kpi = kpis::remove(&alice.node, &org, &id("activation")).unwrap_err();
    assert_eq!(kpi.kind, ErrorKind::Conflict);
    assert_eq!(kpi.code, Some(RefusalCode::KpiStillTargeted));
    assert!(
        kpi.message.contains("target of unit web"),
        "{}",
        kpi.message
    );

    targets::clear(&alice.node, &org, &id("web"), &id("activation")).unwrap();
    kpis::remove(&alice.node, &org, &id("activation")).unwrap();
    units::remove(&alice.node, &org, &id("web")).unwrap();
}

#[tokio::test]
async fn a_reorganization_removes_no_unit_that_has_a_target() {
    let alice = alice_in_units().await;
    let org = id("acme");
    units::add(
        &alice.node,
        &org,
        agency_proto::org_units::OrgUnit::new(id("web"), "Web").with_parent(Some(id("top"))),
    )
    .unwrap();
    targets::set(
        &alice.node,
        &org,
        &id("web"),
        target("activation", "40", "2027-01-31"),
    )
    .unwrap();
    let removal: agency_core::reorganize::Reorganization =
        serde_json::from_value(json!({ "remove": { "units": ["web"] } })).unwrap();
    let refused = agency_core::reorganize::reorganize(&alice.node, &org, &removal).unwrap_err();
    assert!(
        refused.message.contains("target for activation"),
        "{}",
        refused.message
    );
}

// The owner's request.

#[tokio::test]
async fn with_a_root_key_that_asks_for_presence_a_target_is_held_named_and_signed_by_root_sign() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    let before = body(&alice).version;
    let handle = pending(request(&alice, set("app", "activation", "41.5", "2027-03-31")).unwrap());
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
        [
            r#"Sign 1 change for acme: set the target of unit "App" for "Activation" to 41.5 by 2027-03-31"#
        ]
    );
    assert_eq!(body(&alice).version, before + 1);
    assert_eq!(
        targets_of(&alice, "app"),
        [row("activation", "41.5", "2027-03-31")]
    );
}

#[tokio::test]
async fn a_target_is_changed_in_one_version_with_a_prompt_that_names_both() {
    let alice = alice_in_units().await;
    targets::set(
        &alice.node,
        &id("acme"),
        &id("app"),
        target("activation", "40", "2027-01-31"),
    )
    .unwrap();
    alice.root_keys.ask_presence(true);
    let before = body(&alice).version;
    pending(request(&alice, set("app", "activation", "41.5", "2027-03-31")).unwrap());
    sign_all(&alice).await;
    assert_eq!(
        alice.root_keys.prompts(),
        [
            r#"Sign 1 change for acme: change the target of unit "App" for "Activation" from 40 by 2027-01-31 to 41.5 by 2027-03-31"#
        ]
    );
    assert_eq!(body(&alice).version, before + 1, "one version");
    assert_eq!(
        targets_of(&alice, "app"),
        [row("activation", "41.5", "2027-03-31")]
    );
}

#[tokio::test]
async fn a_target_is_taken_out_with_a_prompt_that_names_it() {
    let alice = alice_in_units().await;
    targets::set(
        &alice.node,
        &id("acme"),
        &id("app"),
        target("activation", "40", "2027-01-31"),
    )
    .unwrap();
    alice.root_keys.ask_presence(true);
    pending(request(&alice, clear("app", "activation")).unwrap());
    sign_all(&alice).await;
    assert_eq!(
        alice.root_keys.prompts(),
        [r#"Sign 1 change for acme: take the target for "Activation" off unit "App""#]
    );
    assert!(targets_of(&alice, "app").is_empty());
}

#[tokio::test]
async fn a_root_key_that_asks_for_nothing_signs_the_version_at_once() {
    let alice = alice_in_units().await;
    let before = body(&alice).version;
    let RootAnswer::Signed(doc) =
        request(&alice, set("app", "activation", "40", "2027-01-31")).unwrap()
    else {
        panic!("wanted a signed version")
    };
    assert_eq!(doc.body.version, before + 1);
    assert_eq!(
        targets_of(&alice, "app"),
        [row("activation", "40", "2027-01-31")]
    );
    assert!(held_ids(&alice).is_empty());
}

#[tokio::test]
async fn the_same_request_again_while_one_waits_answers_the_same_handle() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    let first = pending(request(&alice, set("app", "activation", "40", "2027-01-31")).unwrap());
    let again = pending(request(&alice, set("app", "activation", "40", "2027-01-31")).unwrap());
    assert_eq!(first, again);
    let other = pending(request(&alice, set("app", "activation", "41", "2027-01-31")).unwrap());
    assert_ne!(first, other);
    assert_eq!(held_ids(&alice).len(), 2);
}

/// How many requests are made at once, from threads that start together: enough that, without the lock of the org's
/// versions, several read what waits before any of them writes.
const AT_ONCE: usize = 24;

/// Makes `changes` at once, each from a thread of its own, and gives each answer.
fn at_once(alice: &Running, changes: Vec<TargetChange>) -> Vec<agency_core::Result<RootAnswer>> {
    let start = std::sync::Barrier::new(changes.len());
    std::thread::scope(|scope| {
        let asked: Vec<_> = changes
            .into_iter()
            .map(|change| {
                let start = &start;
                scope.spawn(move || {
                    start.wait();
                    request(alice, change)
                })
            })
            .collect();
        asked.into_iter().map(|one| one.join().unwrap()).collect()
    })
}

/// The limit holds for requests that come at once: each counts what waits only once the one before has written
/// (TLC's counterexample to `LimitHolds` in spec/owner-changes: two requests read the same count and both hold).
#[tokio::test]
async fn requests_at_once_never_hold_more_than_the_limit() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    let changes = (0..AT_ONCE)
        .map(|n| set("app", "activation", &n.to_string(), "2027-01-31"))
        .collect();
    let answers = at_once(&alice, changes);
    let held = answers
        .iter()
        .filter(|one| matches!(one, Ok(RootAnswer::Pending(_))))
        .count();
    assert_eq!(held, MOST_HELD_AIMS_PER_ORG, "{answers:?}");
    for refused in answers.iter().filter_map(|one| one.as_ref().err()) {
        assert!(
            refused
                .message
                .contains("too many changes from the owner's app"),
            "{}",
            refused.message
        );
    }
    assert_eq!(held_ids(&alice).len(), MOST_HELD_AIMS_PER_ORG);
}

/// The same change asked for at once is held once, and every request answers its handle (TLC's counterexample to
/// `OneHandlePerChange`: two requests find nothing waiting and each holds the change).
#[tokio::test]
async fn the_same_request_at_once_holds_one_change_under_one_handle() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    let changes = (0..AT_ONCE)
        .map(|_| set("app", "activation", "40", "2027-01-31"))
        .collect();
    let handles: std::collections::BTreeSet<String> = at_once(&alice, changes)
        .into_iter()
        .map(|one| pending(one.unwrap()))
        .collect();
    assert_eq!(handles.len(), 1, "{handles:?}");
    assert_eq!(held_ids(&alice).len(), 1);
}

/// A request while a command holds the org's versions tries for the lock a short while and is refused, as the docs say
/// (503): it holds nothing on a count read beside the command.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_request_while_a_command_holds_the_versions_is_refused_after_a_short_try() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    let _command = agency_adapters::files::DataDir::new(alice.data_dir())
        .lock_versions(&id("acme"), true)
        .unwrap()
        .expect("the command takes it");
    let refused = request(&alice, set("app", "activation", "40", "2027-01-31")).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Unavailable);
    assert!(held_ids(&alice).is_empty(), "nothing held");
}

/// An org the node does not have is refused before its lock file is made: the owner's app cannot leave a file in
/// `orgs/` for any id it names.
#[tokio::test]
async fn a_request_for_an_org_the_node_does_not_have_makes_no_lock_file() {
    let alice = alice_in_units().await;
    let refused = targets::request(
        &alice.node,
        &id("nonesuch"),
        set("app", "activation", "40", "2027-01-31"),
    )
    .unwrap_err();
    assert_eq!(refused.kind, ErrorKind::NotFound);
    assert!(!alice.data_dir().join("orgs/nonesuch.lock").exists());
}

#[tokio::test]
async fn a_request_the_definition_cannot_take_is_refused_at_once_with_its_reason() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    targets::set(
        &alice.node,
        &id("acme"),
        &id("app"),
        target("activation", "40", "2027-01-31"),
    )
    .unwrap();
    let refused = |change| request(&alice, change).unwrap_err();
    let same = refused(set("app", "activation", "40", "2027-01-31"));
    assert_eq!(same.kind, ErrorKind::Conflict, "the target it has");
    assert_eq!(same.code, Some(RefusalCode::TargetExists));
    let none = refused(clear("app", "retention"));
    assert_eq!(none.kind, ErrorKind::Conflict, "no target to take out");
    assert_eq!(none.code, Some(RefusalCode::TargetMissing));
    assert!(
        none.message.contains("no target for retention"),
        "{}",
        none.message
    );
    let unlisted = refused(set("app", "nonesuch", "1", "2027-01-31"));
    assert_eq!(unlisted.kind, ErrorKind::Conflict);
    assert_eq!(unlisted.code, Some(RefusalCode::KpiUnlisted));
    let no_unit = refused(set("web", "activation", "1", "2027-01-31"));
    assert_eq!(no_unit.kind, ErrorKind::NotFound);
    assert!(held_ids(&alice).is_empty(), "nothing held");
}

#[tokio::test]
async fn a_node_that_does_not_hold_the_root_key_takes_no_target_change() {
    let (alice, _) = common::alice().await;
    let bob = common::joined_bob(&alice).await;
    let refused = targets::request(
        &bob.node,
        &id("acme"),
        set("app", "activation", "40", "2027-01-31"),
    )
    .unwrap_err();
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
    pending(request(&alice, set("app", "retention", "40", "2027-01-31")).unwrap());
    pending(request(&alice, set("app", "activation", "40", "2027-01-31")).unwrap());
    // The owner takes a KPI out on the terminal while the first waits: it is dropped, the second is signed.
    kpis::remove(&alice.node, &id("acme"), &id("retention")).unwrap();
    let run = sign_all(&alice).await;
    assert_eq!(run.signed.len(), 1);
    assert!(
        run.dropped[0].1.contains("lists no KPI retention"),
        "{}",
        run.dropped[0].1
    );
    assert_eq!(
        targets_of(&alice, "app"),
        [row("activation", "40", "2027-01-31")]
    );
}

/// A unit's label is text someone wrote: it stays inside its quotes in the presence prompt and cannot read as a change.
#[tokio::test]
async fn a_crafted_unit_label_stays_inside_its_quotes_in_the_prompt() {
    let alice = alice_in_units().await;
    let crafted = "App\" to 1 by 2027-01-01; take the target for \"Retention\u{202e}";
    let units = json!([
        { "id": "top", "label": "Acme", "head": "alice" },
        { "id": "app", "label": crafted, "parent": "top", "team": { "node": alice.url() } },
    ]);
    put_org_in_units(&alice, units, json!([]), &[("alice", "top")], "top");
    alice.root_keys.ask_presence(true);
    pending(request(&alice, set("app", "activation", "40", "2027-01-31")).unwrap());
    sign_all(&alice).await;
    assert_eq!(
        alice.root_keys.prompts(),
        [
            r#"Sign 1 change for acme: set the target of unit "App\" to 1 by 2027-01-01; take the target for \"Retention?" for "Activation" to 40 by 2027-01-31"#
        ]
    );
}

/// Target changes share the aims' limit of their own: a process on this machine that the node serves as its owner fills
/// those places and none that a join or a device change needs.
#[tokio::test]
async fn target_changes_share_the_limit_of_aim_changes() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    for n in 0..MOST_HELD_AIMS_PER_ORG {
        pending(
            request(
                &alice,
                set("app", "activation", &n.to_string(), "2027-01-31"),
            )
            .unwrap(),
        );
    }
    let refused = request(&alice, set("app", "activation", "99", "2027-01-31")).unwrap_err();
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

/// The org's limit: a target for a KPI a unit has none for is refused once the org has `MAX_TARGETS`, at the request; a new
/// value for a target that is there still goes through.
#[tokio::test]
async fn a_new_target_past_the_orgs_limit_is_refused_at_the_request() {
    use agency_proto::target::MAX_TARGETS;
    let alice = alice_in_units().await;
    let per_unit = 100;
    for n in 2..per_unit {
        kpis::add(
            &alice.node,
            &id("acme"),
            kpi(&format!("k{n}"), &format!("K{n}")),
        )
        .unwrap();
    }
    let kpi_ids: Vec<String> = body(&alice)
        .kpis
        .iter()
        .map(|one| one.id.to_string())
        .collect();
    assert_eq!(kpi_ids.len(), per_unit);
    let full = |unit: String| {
        let targets: Vec<Value> = kpi_ids
            .iter()
            .map(|kpi| json!({ "kpi": kpi, "value": "1", "by": "2027-01-31" }))
            .collect();
        json!({ "id": unit, "label": unit, "parent": "top", "targets": targets })
    };
    let mut units = vec![
        json!({ "id": "top", "label": "Acme", "head": "alice" }),
        json!({ "id": "app", "label": "App", "parent": "top", "team": { "node": alice.url() } }),
    ];
    units.extend((0..MAX_TARGETS / per_unit).map(|n| full(format!("u{n}"))));
    put_org_in_units(
        &alice,
        Value::Array(units),
        json!([]),
        &[("alice", "top")],
        "top",
    );

    let refused = request(&alice, set("app", "activation", "1", "2027-01-31")).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert_eq!(refused.code, Some(RefusalCode::TargetsFull));
    assert!(
        refused.message.contains("1000 targets"),
        "{}",
        refused.message
    );
    let changed = request(&alice, set("u0", "activation", "2", "2027-01-31"));
    assert!(matches!(changed, Ok(RootAnswer::Signed(_))), "{changed:?}");
}

/// Gives the org a team on `http://ext.example`, a node read lately whose `about` does not list `unitTargets`: it would
/// refuse a version that carries a target.
fn with_a_node_that_cannot_read_targets(alice: &Running) {
    use agency_core::peer_about::PeerAbout;
    use agency_proto::about::{About, Capability};
    let url = "http://ext.example";
    let mut about = About::of_release("0.2.0");
    about
        .capabilities
        .retain(|name| name != Capability::UnitTargets.name());
    let at = agency_proto::clock::format(alice.node.now());
    let entry = PeerAbout {
        about: Some(about),
        read_at: Some(at.clone()),
        tried_at: at,
        ..PeerAbout::default()
    };
    let abouts = std::collections::BTreeMap::from([(url.to_owned(), entry)]);
    let store = alice.node.store();
    store.save_peer_abouts(&id("acme"), &abouts).unwrap();
    let units = json!([
        { "id": "top", "label": "Acme", "head": "alice" },
        { "id": "app", "label": "App", "parent": "top", "team": { "node": alice.url() } },
        { "id": "ext", "label": "Ext", "parent": "top", "team": { "node": url } },
    ]);
    put_org_in_units(alice, units, json!([]), &[("alice", "top")], "top");
}

/// The request is refused at once, as `agency target-set` refuses it, and names the capability.
#[tokio::test]
async fn a_target_is_refused_while_a_node_of_the_org_cannot_read_targets() {
    let alice = alice_in_units().await;
    with_a_node_that_cannot_read_targets(&alice);
    alice.root_keys.ask_presence(true);
    let refused = request(&alice, set("app", "activation", "40", "2027-01-31")).unwrap_err();
    assert_eq!(refused.kind, ErrorKind::Conflict);
    assert!(
        refused.message.contains("unitTargets"),
        "{}",
        refused.message
    );
    assert!(held_ids(&alice).is_empty());
    let command = targets::set(
        &alice.node,
        &id("acme"),
        &id("app"),
        target("activation", "40", "2027-01-31"),
    );
    assert!(command.unwrap_err().message.contains("unitTargets"));
}

/// A node that the org gains while a change waits, and that does not list `unitTargets`, makes it fail at signing.
#[tokio::test]
async fn a_held_target_is_checked_for_the_nodes_of_the_org_again_when_it_is_signed() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    pending(request(&alice, set("app", "activation", "40", "2027-01-31")).unwrap());
    with_a_node_that_cannot_read_targets(&alice);
    let run = sign_all(&alice).await;
    assert!(run.signed.is_empty());
    assert!(
        run.dropped[0].1.contains("unitTargets"),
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

const SET: &str = "/api/orgs/acme/units/app/targets";
const CLEAR: &str = "/api/orgs/acme/units/app/targets/clear";

#[tokio::test]
async fn the_owner_asks_over_the_route_and_gets_the_handle_and_sees_the_change() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    let asked = json!({ "kpi": "activation", "value": "41.5", "by": "2027-03-31" });
    let (status, answer) = call(&alice, SET, OWNER, Some(asked)).await;
    assert_eq!(status, 202, "{answer}");
    let handle = answer["pending"].as_str().unwrap().to_owned();
    assert_eq!(held_ids(&alice), std::slice::from_ref(&handle));

    let (status, me) = call(&alice, "/api/me", OWNER, None).await;
    assert_eq!(status, 200, "{me}");
    let change = &me["rootChanges"][0];
    assert_eq!(change["id"], handle.as_str());
    assert_eq!(change["kind"], "setTarget");
    assert_eq!(change["member"], "alice");
    assert_eq!(
        (
            &change["unit"],
            &change["kpi"],
            &change["value"],
            &change["by"]
        ),
        (
            &json!("app"),
            &json!("activation"),
            &json!("41.5"),
            &json!("2027-03-31")
        )
    );
    assert!(
        change.get("team").is_none() && change.get("epic").is_none(),
        "{change}"
    );

    // The terminal signs while the request waits, so that there is a target to ask to take out.
    targets::set(
        &alice.node,
        &id("acme"),
        &id("app"),
        target("retention", "5", "2027-01-31"),
    )
    .unwrap();
    let (status, _) = call(&alice, CLEAR, OWNER, Some(json!({ "kpi": "retention" }))).await;
    assert_eq!(status, 202);
    let (_, me) = call(&alice, "/api/me", OWNER, None).await;
    let cleared = &me["rootChanges"][1];
    assert_eq!(cleared["kind"], "clearTarget");
    assert_eq!(
        (&cleared["unit"], &cleared["kpi"]),
        (&json!("app"), &json!("retention"))
    );
    assert!(
        cleared.get("value").is_none() && cleared.get("by").is_none(),
        "{cleared}"
    );
}

#[tokio::test]
async fn over_the_route_a_root_key_that_asks_for_nothing_answers_the_version() {
    let alice = alice_in_units().await;
    let before = body(&alice).version;
    let asked = json!({ "kpi": "activation", "value": "40", "by": "2027-01-31" });
    let (status, answer) = call(&alice, SET, OWNER, Some(asked)).await;
    assert_eq!(status, 200, "{answer}");
    assert_eq!(
        answer,
        json!({ "org": "acme", "unit": "app", "version": before + 1 })
    );
}

#[tokio::test]
async fn nobody_but_the_owner_changes_a_target_and_the_refusal_says_nothing_of_the_org() {
    let alice = alice_in_units().await;
    alice.root_keys.ask_presence(true);
    let asked = json!({ "kpi": "activation", "value": "40", "by": "2027-01-31" });
    for (path, body) in [
        (SET, asked.clone()),
        (CLEAR, json!({ "kpi": "activation" })),
    ] {
        let (status, answer) = call(&alice, path, CAROL, Some(body.clone())).await;
        assert_eq!(status, 403, "{path}: {answer}");
        assert!(!answer.to_string().contains("activation"), "{answer}");
        let (status, _) = call(&alice, path, "dave@example.com", Some(body)).await;
        assert_eq!(status, 403, "{path}: a stranger");
    }
    assert!(held_ids(&alice).is_empty());
}

#[tokio::test]
async fn the_route_refuses_what_the_request_refuses_with_the_status_the_protocol_names() {
    let alice = alice_in_units().await;
    let post = |path: &'static str, body: Value| call(&alice, path, OWNER, Some(body));
    let good = |field: &str, value: Value| {
        let mut body = json!({ "kpi": "activation", "value": "40", "by": "2027-01-31" });
        body[field] = value;
        body
    };
    assert_eq!(
        post(SET, good("other", json!(1))).await.0,
        400,
        "an unknown field"
    );
    assert_eq!(
        post(SET, good("value", json!(40))).await.0,
        400,
        "a JSON number"
    );
    assert_eq!(
        post(SET, good("value", json!("40.0"))).await.0,
        400,
        "a second form"
    );
    assert_eq!(
        post(SET, good("by", json!("2027-02-30"))).await.0,
        400,
        "no such date"
    );
    assert_eq!(post(SET, good("kpi", json!("Not An Id"))).await.0, 400);
    assert_eq!(
        post(CLEAR, good("other", json!(1))).await.0,
        400,
        "only kpi"
    );
    assert_eq!(post(SET, good("kpi", json!("nonesuch"))).await.0, 409);
    assert_eq!(
        post(CLEAR, json!({ "kpi": "activation" })).await.0,
        409,
        "no such target"
    );
    for path in [
        "/api/orgs/acme/units/web/targets",
        "/api/orgs/nonesuch/units/app/targets",
    ] {
        let (status, _) = call(&alice, path, OWNER, Some(good("kpi", json!("activation")))).await;
        assert_eq!(status, 404, "{path}");
    }
}
