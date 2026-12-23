//! When each release had reached the nodes that ran on the day it was published, from what is known of them.
use super::NodeRuns;
use crate::delivery::proto_date;
use crate::ports::ArrivalDay;
use agency_proto::about::MAX_RELEASE_RUNS;
use agency_proto::client_version::is_older;
use agency_proto::clock::{self, OffsetDateTime, UtcOffset};
use agency_proto::evaluation::median;
use agency_proto::Date;
use std::collections::BTreeMap;

impl NodeRuns {
    /// When the node first ran `release` or a later one; `None` when it has not, or when that cannot be told: it says
    /// nothing of its releases, or says as many as it says at most and all of them later than `release`.
    fn first_ran_since(&self, release: &str) -> Option<OffsetDateTime> {
        let is_cut = self.first_ran.len() >= MAX_RELEASE_RUNS
            && self.first_ran.keys().all(|one| is_older(release, one));
        if is_cut {
            return None;
        }
        self.first_ran
            .iter()
            .filter(|(one, _)| !is_older(one, release))
            .filter_map(|(_, at)| clock::parse(at))
            .min()
    }
}

/// When `release` had arrived: when the last of the `nodes` that ran on the day it was published first ran it. `None`
/// while one of them has not, or cannot be told, and when none is known to have run that day.
fn arrived(nodes: &[&NodeRuns], release: &str, published_on: &Date) -> Option<OffsetDateTime> {
    let mut latest = None;
    for node in nodes {
        if node.days.contains(published_on.as_str()) {
            latest = latest.max(Some(node.first_ran_since(release)?));
        }
    }
    latest
}

/// The days from `since` up to the day before `today` on which releases of `published` arrived, oldest first.
pub(super) fn arrivals(
    nodes: &[&NodeRuns],
    published: &BTreeMap<String, OffsetDateTime>,
    offset: UtcOffset,
    since: &Date,
    today: &Date,
) -> Vec<ArrivalDay> {
    let day_of = |at: OffsetDateTime| proto_date(at.to_offset(offset).date());
    let mut days: BTreeMap<String, (Date, Vec<u64>)> = BTreeMap::new();
    for (release, published_at) in published {
        let Some(at) = arrived(nodes, release, &day_of(*published_at)) else {
            continue;
        };
        let date = day_of(at);
        if date.as_str() < since.as_str() || date.as_str() >= today.as_str() {
            continue;
        }
        let took = u64::try_from((at - *published_at).whole_seconds()).unwrap_or(0);
        let day = days.entry(date.as_str().to_owned());
        day.or_insert_with(|| (date, vec![])).1.push(took);
    }
    days.into_values()
        .filter_map(|(date, took)| {
            Some(ArrivalDay {
                date,
                seconds: median(&took)?,
                releases: took.len(),
            })
        })
        .collect()
}
