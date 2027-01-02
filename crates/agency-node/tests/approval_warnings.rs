//! The warning that a held change was signed on a device's approval (docs/protocol.md, "Push notifications", `approved`)
//! reaches each device of the owner, also when the version that the change's signing mark names cannot be read for a
//! while, when a push fails in between, and when the change's time passes. And what a push says of a change that the
//! owner's app asked for withholds what it withholds of an agent's.
mod common;

use agency_core::held_approvals;
use agency_core::notice::{Notice, NoticeKind};
use agency_core::pending_root::{self, PendingRootChange, SigningMark, UsedApproval};
use agency_core::push::notify_waiting;
use agency_proto::clock::Duration;
use common::{body, id, post, Running, TOKEN};
use serde_json::{json, Value};
use std::path::PathBuf;

const TOKEN_A: &str = "ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12cd34ef56ab12";
/// What a push says of `target()`.
const TARGET: &str = "change the targets of unit app";

/// alice's node with a phone of hers, past its first push pass.
async fn ready() -> Running {
    let (alice, _) = common::alice().await;
    let phone = json!({ "token": TOKEN_A, "environment": "sandbox", "label": "iPhone", "events": ["root"] });
    let request = post(&alice, "/api/push/tokens", &phone).header("x-agency-token", TOKEN);
    let (status, answer) = body(request.send().await.unwrap()).await;
    assert_eq!(status, 200, "{answer}");
    pass(&alice).await;
    alice
}

async fn pass(alice: &Running) {
    notify_waiting(&alice.node).await.unwrap();
}

fn target() -> Value {
    json!({ "kind": "setTarget", "by": "alice", "unit": "app",
        "target": { "kpi": "activation", "value": "41.5", "by": "2027-03-31" } })
}

/// `change`, held now under a handle of its own.
fn hold(alice: &Running, order: u64, change: Value) -> PendingRootChange {
    let held = PendingRootChange {
        id: format!("{order:043}"),
        org: id("acme"),
        received_at: alice.node.now_text(),
        order,
        change: serde_json::from_value(change).unwrap(),
        signed_version: None,
        signing: None,
        approvals: vec![],
    };
    alice.node.store().put_pending_root(&held).unwrap();
    held
}

/// A target that was signed as the org's newest version on the phone's approval, by a node that stopped before it noted so
/// beside the mark, and the file of that version.
fn signed_on_an_approval(alice: &Running) -> PathBuf {
    sign(alice, hold(alice, 1, target()), 0)
}

/// Signs `held` as the org's newest version, with an approval of the phone that was spent on the version `ago` before it.
fn sign(alice: &Running, held: PendingRootChange, ago: u64) -> PathBuf {
    let newest = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let version = newest.body.version;
    let signed = PendingRootChange {
        signing: Some(SigningMark {
            version,
            digest: newest.digest(),
        }),
        approvals: vec![UsedApproval {
            once: "once".to_owned(),
            device: id("phone"),
            version: version - ago,
        }],
        ..held
    };
    alice.node.store().put_pending_root(&signed).unwrap();
    let kept = format!("orgs/acme.history/{version:06}.json");
    alice.data_dir().join(kept)
}

/// The warnings that were taken: whether each knew that the change was signed, and what it said it changed.
fn warned(alice: &Running) -> Vec<(bool, Option<String>)> {
    let sent = alice.notifier.0.lock().unwrap().sent.clone();
    sent.into_iter()
        .filter_map(|(_, notice)| match notice.kind {
            NoticeKind::RootApproved { is_known, what, .. } => Some((is_known, what)),
            _ => None,
        })
        .collect()
}

fn whole() -> (bool, Option<String>) {
    (true, Some(TARGET.to_owned()))
}

fn refuse(alice: &Running, is_refusing: bool) {
    alice.notifier.0.lock().unwrap().failing = is_refusing;
}

fn kept(alice: &Running) -> usize {
    alice.node.store().pending_roots().unwrap().len()
}

#[tokio::test]
async fn a_change_that_may_be_signed_is_warned_of_once_and_the_whole_warning_takes_its_place() {
    let alice = ready().await;
    let path = signed_on_an_approval(&alice);
    let written = std::fs::read(&path).unwrap();
    let broken = b"{".to_vec();
    let bare = (false, None);
    for (file, told) in [
        (&broken, vec![bare.clone()]),
        (&broken, vec![bare.clone()]),
        (&written, vec![bare.clone(), whole()]),
        (&broken, vec![bare.clone(), whole()]),
        (&written, vec![bare.clone(), whole()]),
    ] {
        std::fs::write(&path, file).unwrap();
        pass(&alice).await;
        assert_eq!(warned(&alice), told);
    }
    let sent: Vec<(String, Notice)> = alice.notifier.0.lock().unwrap().sent.clone();
    let ids: Vec<String> = sent
        .iter()
        .filter(|(_, one)| matches!(one.kind, NoticeKind::RootApproved { .. }))
        .map(|(_, one)| one.collapse_id())
        .collect();
    assert_eq!(ids[0], ids[1], "the whole one takes the place of the other");
}

/// Past its time the change is in no list, which goes on without an error, and is dropped once it is known to be signed and
/// its warning was told.
#[tokio::test]
async fn a_change_that_may_be_signed_is_not_dropped_for_its_age() {
    let alice = ready().await;
    let node = &alice.node;
    let path = signed_on_an_approval(&alice);
    let written = std::fs::read(&path).unwrap();
    std::fs::write(&path, "{").unwrap();
    pass(&alice).await;
    alice.clock.advance(Duration::days(8));
    assert!(pending_root::waiting(node).unwrap().is_empty());
    assert!(held_approvals::used(node).unwrap().is_empty());
    assert_eq!(kept(&alice), 1);
    std::fs::write(&path, written).unwrap();
    assert!(pending_root::waiting(node).unwrap().is_empty());
    assert_eq!(kept(&alice), 1, "its warning is still to be told");
    pass(&alice).await;
    assert_eq!(warned(&alice), [(false, None), whole()]);
    assert!(pending_root::waiting(node).unwrap().is_empty());
    assert_eq!(kept(&alice), 0);
}

/// The node may be down, or its list of held changes be read, before the first pass after the signing.
#[tokio::test]
async fn a_change_approved_in_the_last_second_of_its_time_is_warned_of() {
    for is_listed_first in [false, true] {
        let alice = ready().await;
        let held = hold(&alice, 1, target());
        alice
            .clock
            .advance(Duration::days(7) - Duration::seconds(1));
        sign(&alice, held, 0);
        alice.clock.advance(Duration::days(2));
        if is_listed_first {
            assert!(pending_root::waiting(&alice.node).unwrap().is_empty());
        }
        pass(&alice).await;
        assert_eq!(warned(&alice), [whole()], "listed: {is_listed_first}");
        pass(&alice).await;
        assert_eq!(warned(&alice), [whole()], "once");
        assert_eq!(kept(&alice), 0);
    }
}

/// An approval spent on a version that was never published signed nothing: there is no warning to keep the change for.
#[tokio::test]
async fn a_change_signed_later_than_its_approval_is_dropped_at_its_time_without_a_warning() {
    let alice = ready().await;
    let held = hold(&alice, 1, target());
    sign(&alice, held, 1);
    pass(&alice).await;
    alice.clock.advance(Duration::days(8));
    pass(&alice).await;
    assert!(warned(&alice).is_empty(), "{:?}", warned(&alice));
    assert_eq!(kept(&alice), 0);
}

#[tokio::test]
async fn a_warning_that_a_device_did_not_take_outlives_the_time_of_its_change() {
    let alice = ready().await;
    signed_on_an_approval(&alice);
    alice.clock.advance(Duration::hours(7 * 24 - 1));
    refuse(&alice, true);
    pass(&alice).await;
    refuse(&alice, false);
    alice.clock.advance(Duration::hours(2));
    assert!(pending_root::waiting(&alice.node).unwrap().is_empty());
    pass(&alice).await;
    assert_eq!(warned(&alice), [whole()]);
    pending_root::waiting(&alice.node).unwrap();
    assert_eq!(kept(&alice), 0);
}

/// A device that did not take the warning gets it again once the version can be read, however long that takes.
#[tokio::test]
async fn a_warning_to_try_again_waits_while_the_version_cannot_be_read() {
    let alice = ready().await;
    let path = signed_on_an_approval(&alice);
    refuse(&alice, true);
    pass(&alice).await;
    refuse(&alice, false);
    let written = std::fs::read(&path).unwrap();
    std::fs::write(&path, "{").unwrap();
    for _ in 0..3 {
        alice.clock.advance(Duration::hours(20));
        pass(&alice).await;
    }
    assert!(warned(&alice).is_empty(), "{:?}", warned(&alice));
    std::fs::write(&path, written).unwrap();
    pass(&alice).await;
    pass(&alice).await;
    assert_eq!(warned(&alice), [whole()]);
}

/// A push lights up a locked screen: the number of a target, the name of a KPI and what a project aims at stay out of it,
/// whoever asked for the change.
#[tokio::test]
async fn a_push_withholds_of_a_change_the_owners_app_asked_for_what_it_withholds_of_an_agents() {
    let kpi = json!({ "id": "signups", "label": "Sign-ups", "kind": "business", "unit": "count",
        "goodWhen": "higher" });
    let aim = |kind: &str| json!({ "kind": kind, "by": "alice", "team": "app", "epic": "app#10", "kpi": "activation" });
    let alice = ready().await;
    for (order, (change, told)) in (1..).zip([
        (target(), TARGET),
        (
            json!({ "kind": "clearTarget", "by": "alice", "unit": "app", "kpi": "activation" }),
            TARGET,
        ),
        (aim("setAim"), "change the plan of team app"),
        (aim("clearAim"), "change the plan of team app"),
        (
            json!({ "kind": "addKpi", "by": "alice", "kpi": kpi }),
            "add KPI signups",
        ),
        (
            json!({ "kind": "setUnitBudget", "by": "alice", "unit": "app", "weeklyBudgetUsd": 500 }),
            "set the weekly budget of unit \"app\" to 500 USD",
        ),
    ]) {
        hold(&alice, order, change);
        pass(&alice).await;
        let (_, last) = alice.notifier.0.lock().unwrap().sent.last().cloned().unwrap();
        let NoticeKind::RootChange { what, .. } = last.kind else {
            panic!("no notice of a held change: {last:?}");
        };
        assert_eq!(what.as_deref(), Some(told));
    }
}
