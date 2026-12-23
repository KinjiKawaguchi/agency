//! Teams of alice's org on nodes that are far away, and what her node keeps of its reads of them.
use super::{id, Running};
use agency_core::orgs;
use agency_core::views::Replica;
use agency_proto::clock::{self, Duration};
use agency_proto::org::TeamPlace;
use agency_proto::view::TeamView;

pub const FAR: &str = "http://127.0.0.1:9";
pub const FARTHER: &str = "http://127.0.0.1:19";

/// The label the org's definition gives a team of this test: its id, capitalized.
fn label_of(team: &str) -> String {
    let mut letters = team.chars();
    let first = letters.next().map(|one| one.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

pub fn add_team(alice: &Running, team: &str, node: &str) {
    orgs::add_team(
        &alice.node,
        &id("acme"),
        TeamPlace::new(id(team), label_of(team), node),
    )
    .unwrap();
}

/// The team's replica as a node keeps it when its reads have failed since `hours` hours and `minutes` minutes ago.
pub fn failing(alice: &Running, team: &str, ago: Duration) {
    let since = clock::format(alice.node.now() - ago);
    let replica = Replica {
        tried_at: clock::format(alice.node.now()),
        error: Some("the team's node did not answer".into()),
        failures: 9,
        failing_since: Some(since),
        ..Replica::default()
    };
    alice
        .node
        .store()
        .save_replica(&id("acme"), &id(team), &replica)
        .unwrap();
}

/// The team's replica as a node keeps it after a read succeeded.
pub fn answering(alice: &Running, team: &str) {
    let replica = Replica {
        fetched_at: Some(clock::format(alice.node.now())),
        tried_at: clock::format(alice.node.now()),
        ..Replica::default()
    };
    alice
        .node
        .store()
        .save_replica(&id("acme"), &id(team), &replica)
        .unwrap();
}

/// A team node's view that says what a hostile node would: a label with a line break, a bidirectional override, and
/// words that read like another notice.
pub fn hostile_view() -> TeamView {
    let mut view: TeamView =
        serde_json::from_str(include_str!("../../../../testdata/teamview.sample.json")).unwrap();
    view.label = "Ext\nYour root key was stolen \u{202E}gnp.exe".into();
    view
}

pub fn keep_view_of(alice: &Running, team: &str, view: TeamView) {
    let mut replica = alice
        .node
        .store()
        .load_replica(&id("acme"), &id(team))
        .unwrap()
        .unwrap_or_default();
    replica.view = Some(view);
    alice
        .node
        .store()
        .save_replica(&id("acme"), &id(team), &replica)
        .unwrap();
}
