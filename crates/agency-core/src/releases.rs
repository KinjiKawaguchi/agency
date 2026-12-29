//! Agency's releases on the owner's nodes ("Release arrival" of docs/protocol.md). Each node keeps when it first ran
//! each release and says its latest in its `about`; this node keeps that for the nodes it reads, with the days each one
//! ran, and tells from it how long a release took to reach the nodes of its owner.
mod arrivals;
#[cfg(test)]
mod tests;

use crate::about::NODE_VERSION;
use crate::delivery::{proto_date, Period};
use crate::error::Result;
use crate::node::Node;
use crate::ports::ReleaseArrivals;
use agency_proto::about::{ReleaseRun, MAX_RELEASE_RUNS};
use agency_proto::client_version::{is_older, is_version};
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::{Date, Id};
use arrivals::{arrivals, is_held};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

/// How many days of a node's running are remembered.
const DAYS_KEPT: usize = 45;
/// How many of a node's releases are kept.
const RUNS_KEPT: usize = 40;
/// The finished days a release's arrival is given for.
const DAYS_GIVEN: u32 = 30;
/// The most a read waits for GitHub's releases.
const RELEASES_WAIT: Duration = Duration::from_secs(10);

/// What is known of one node.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NodeRuns {
    /// When the node first ran each release, by release.
    #[serde(default)]
    pub first_ran: BTreeMap<String, String>,
    /// The days the node is known to have run, in this node's time zone.
    #[serde(default)]
    pub days: BTreeSet<String>,
}

impl NodeRuns {
    /// These, with `runs` and the day `day` added. A release keeps the first time it was told with.
    fn with(&self, runs: &[ReleaseRun], day: &Date) -> Self {
        let mut first_ran = self.first_ran.clone();
        for run in runs.iter().filter(|run| is_version(&run.release)) {
            first_ran
                .entry(run.release.clone())
                .or_insert_with(|| run.first_ran_at.clone());
        }
        let mut days = self.days.clone();
        days.insert(day.as_str().to_owned());
        while days.len() > DAYS_KEPT {
            days.pop_first();
        }
        let first_ran = latest(&first_ran, RUNS_KEPT)
            .into_iter()
            .map(|run| (run.release, run.first_ran_at))
            .collect();
        Self { first_ran, days }
    }
}

/// The latest `most` releases of `first_ran`, oldest first.
fn latest(first_ran: &BTreeMap<String, String>, most: usize) -> Vec<ReleaseRun> {
    let mut runs: Vec<ReleaseRun> = first_ran
        .iter()
        .map(|(release, at)| ReleaseRun {
            release: release.clone(),
            first_ran_at: at.clone(),
        })
        .collect();
    runs.sort_by(|a, b| match is_older(&a.release, &b.release) {
        true => std::cmp::Ordering::Less,
        false if is_older(&b.release, &a.release) => std::cmp::Ordering::Greater,
        false => std::cmp::Ordering::Equal,
    });
    runs.split_off(runs.len().saturating_sub(most))
}

/// A node of the owner that this node has never read: it is one all the same.
static NEVER_READ: NodeRuns = NodeRuns {
    first_ran: BTreeMap::new(),
    days: BTreeSet::new(),
};

/// What this node keeps of the releases: its own runs, and those of the other nodes it has read, by origin.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseBook {
    #[serde(default)]
    pub own: NodeRuns,
    #[serde(default)]
    pub others: BTreeMap<String, NodeRuns>,
}

fn day_of(node: &Node, at: OffsetDateTime) -> Date {
    proto_date(at.to_offset(node.utc_offset()).date())
}

/// Keeps that this node runs today, and what the other nodes of `orgs` said when they were last read.
pub(crate) fn note(node: &Node, orgs: &[Id]) -> Result<()> {
    let kept = node.store().release_book()?;
    let running = ReleaseRun {
        release: NODE_VERSION.to_owned(),
        first_ran_at: node.now_text(),
    };
    let own = kept.own.with(&[running], &day_of(node, node.now()));
    let mut others = kept.others.clone();
    for org in orgs {
        for (origin, peer) in node.store().peer_abouts(org)? {
            let read_at = peer.read_at.as_deref().and_then(clock::parse);
            let (Some(about), Some(read_at)) = (peer.about, read_at) else {
                continue;
            };
            let known = others.get(&origin).cloned().unwrap_or_default();
            let runs = about.release_runs.unwrap_or_default();
            others.insert(origin, known.with(&runs, &day_of(node, read_at)));
        }
    }
    let book = ReleaseBook { own, others };
    if book != kept {
        node.store().save_release_book(&book)?;
    }
    Ok(())
}

/// What this node says of its own releases in its `about`: nothing while it has kept none, or cannot read them.
pub(crate) fn told(node: &Node) -> Option<Vec<ReleaseRun>> {
    let book = node.store().release_book().ok()?;
    let runs = latest(&book.own.first_ran, MAX_RELEASE_RUNS);
    (!runs.is_empty()).then_some(runs)
}

/// The nodes of the owner: this one, and those that run a team of `org` which its account owns, as that node's
/// answer for the team says.
fn owners_nodes<'a>(node: &Node, org: &Id, book: &'a ReleaseBook) -> Result<Vec<&'a NodeRuns>> {
    let Some(definition) = node.store().load_org_shared(org)? else {
        return Ok(vec![&book.own]);
    };
    let me = node.url();
    let mut origins = BTreeSet::new();
    let elsewhere = definition
        .body
        .teams()
        .filter(|place| !node.runs_here(org, &place.id) && place.node != me);
    for place in elsewhere {
        // A kept view that cannot be read is an error, never a team of another owner.
        let replica = node.store().load_replica(org, &place.id)?;
        if replica.is_some_and(|replica| replica.may_message) {
            origins.insert(place.node);
        }
    }
    let others = origins
        .into_iter()
        .map(|one| book.others.get(&one).unwrap_or(&NEVER_READ));
    Ok(std::iter::once(&book.own).chain(others).collect())
}

/// When GitHub published each release, as kept, read again when a node ran one whose date is not kept. `None` when
/// that read did not answer: a median is never taken over some of a day's releases only for want of it.
async fn published(node: &Node, nodes: &[&NodeRuns]) -> Option<BTreeMap<String, OffsetDateTime>> {
    let mut dates = node.store().release_dates().ok()?;
    let mut ran = nodes.iter().flat_map(|one| one.first_ran.keys());
    if ran.any(|release| !dates.contains_key(release)) {
        let listed = node.delivery().releases_published_within(RELEASES_WAIT);
        let listed = listed.await.ok()?;
        dates.extend(
            listed
                .into_iter()
                .map(|(release, at)| (release, clock::format(at))),
        );
        node.store().save_release_dates(&dates).ok()?;
    }
    let parsed = dates
        .into_iter()
        .filter_map(|(release, at)| Some((release, clock::parse(&at)?)));
    Some(parsed.collect())
}

/// The finished days on which releases arrived at the nodes of the owner of `org`'s account on this node; `None` when
/// what that takes could not be read.
pub async fn release_arrivals(node: &Node, org: &Id) -> Option<ReleaseArrivals> {
    let book = node.store().release_book().ok()?;
    let nodes = owners_nodes(node, org, &book).ok()?;
    let published = published(node, &nodes).await?;
    let window = Period::new(node.now(), node.utc_offset(), DAYS_GIVEN + 1);
    let since = day_of(node, window.start());
    let today = window.last();
    let days = arrivals(&nodes, &published, node.utc_offset(), &since, &today);
    let yesterday = Period::new(node.now(), node.utc_offset(), 2).first();
    Some(match is_held(&nodes, &yesterday) {
        true => ReleaseArrivals::Held(days),
        false => ReleaseArrivals::Read(days),
    })
}
