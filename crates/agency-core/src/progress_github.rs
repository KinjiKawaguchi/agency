//! The part of a review of progress that only GitHub knows (docs/protocol.md, "Progress"): the issues closed, the
//! owner's requests, the releases cut, the merged pull requests of each repository by type, and how far each node's
//! release is behind the default branch. Each repository is read on its own, so that one that cannot be read does not
//! blank the others, and what is not read is said, never counted as 0.
use crate::config::DeliverySite;
use crate::delivery::{classify, count, Kind, Period};
use crate::funding_overview::{label_of, shown_release};
use crate::node::Node;
use crate::peer_about::peers_of;
use crate::ports::{DeliverySource, RepoFacts};
use agency_proto::clock;
use agency_proto::evaluation::MergedCounts;
use agency_proto::progress::{
    GithubProgress, NodeRelease, OpenRequestProgress, ReleaseProgress, RepoUnavailable,
    RepositoryProgress,
};
use agency_proto::{Id, Timestamp};
use std::collections::BTreeMap;

/// The repository a site names, as written.
fn repo_of(site: &DeliverySite) -> String {
    site.repos.first().cloned().unwrap_or_default()
}

fn stamp(at: agency_proto::clock::OffsetDateTime) -> Option<Timestamp> {
    Timestamp::parse(&clock::format(at)).ok()
}

/// How long a read of GitHub is waited for when nothing is kept of it: the review answers at once from what is kept,
/// and what is still being read is named, so that it never blocks on GitHub (the read goes on for the next one).
pub const READ_WAIT: std::time::Duration = std::time::Duration::from_secs(8);

/// What one repository gave: its numbers, its open requests and its releases, to be added up.
struct Read {
    row: RepositoryProgress,
    oldest: Option<OpenRequestProgress>,
    releases: Vec<ReleaseProgress>,
}

fn read_of(
    repo: &str,
    period: &Period,
    merged: &[(String, String, agency_proto::clock::OffsetDateTime)],
    facts: &RepoFacts,
) -> Read {
    let mut counts = MergedCounts::default();
    let mut reverts = 0;
    for (title, body, merged_at) in merged {
        if !period.contains(*merged_at) {
            continue;
        }
        match classify(title, body) {
            Kind::Revert => reverts += 1,
            kind => count(&mut counts, kind),
        }
    }
    let oldest = facts
        .open_requests
        .iter()
        .min_by_key(|one| one.opened_at)
        .and_then(|one| {
            Some(OpenRequestProgress {
                repo: repo.to_owned(),
                number: one.number,
                opened_at: stamp(one.opened_at)?,
            })
        });
    let releases: Vec<_> = facts
        .releases
        .iter()
        .filter(|one| period.contains(one.published_at))
        .collect();
    Read {
        row: RepositoryProgress {
            repo: repo.to_owned(),
            merged: counts,
            reverts,
            issues_closed: facts.issues_closed,
            owner_requests_closed: facts.requests_closed,
            owner_requests_open: facts.open_requests.len() as u32,
            releases: releases.len() as u32,
        },
        oldest,
        releases: releases
            .into_iter()
            .filter_map(|one| {
                Some(ReleaseProgress {
                    repo: repo.to_owned(),
                    tag: one.tag.clone(),
                    published_at: stamp(one.published_at)?,
                })
            })
            .collect(),
    }
}

/// One repository: its facts and its merged pull requests, or why not.
async fn read_site(
    delivery: &dyn DeliverySource,
    site: &DeliverySite,
    period: &Period,
    label: &str,
) -> Result<Read, String> {
    let repo = repo_of(site);
    let (facts, pulls) = futures_util::future::join(
        delivery.repo_facts_within(site, period.start(), label, READ_WAIT),
        delivery.facts_within(site, period.start(), READ_WAIT),
    )
    .await;
    let facts = facts.map_err(|error| error.0)?;
    let pulls = pulls.map_err(|error| error.0)?;
    let merged: Vec<_> = pulls
        .pull_requests
        .iter()
        .map(|one| (one.title.clone(), one.body.clone(), one.merged_at))
        .collect();
    Ok(read_of(&repo, period, &merged, &facts))
}

/// The node's own release and the releases the other nodes of `org` said they run, as this node kept them.
fn releases_of_nodes(
    node: &Node,
    org: &Id,
) -> crate::error::Result<Vec<(String, String, Option<String>)>> {
    let config = node.config();
    let own = (
        node.url(),
        label_of(&config, &node.url()),
        Some(crate::about::NODE_VERSION.to_owned()),
    );
    let others = peers_of(node, org)?
        .into_iter()
        .filter(|(origin, _)| *origin != node.url())
        .map(|(origin, kept)| {
            let release = kept.about.map(|about| about.node);
            (origin.clone(), label_of(&config, &origin), release)
        });
    Ok(std::iter::once(own).chain(others).collect())
}

/// How far each node's release is behind the default branch of `site`, one comparison for each release.
async fn node_lags(
    node: &Node,
    org: &Id,
    delivery: &dyn DeliverySource,
    site: &DeliverySite,
) -> std::result::Result<Vec<NodeRelease>, String> {
    let nodes = releases_of_nodes(node, org).map_err(|error| error.message)?;
    // One comparison for each release, all together.
    let releases: std::collections::BTreeSet<String> = nodes
        .iter()
        .filter_map(|(_, _, release)| release.clone())
        .collect();
    let reads = releases.into_iter().map(|release| async move {
        let behind = delivery
            .behind_within(site, &format!("v{release}"), READ_WAIT)
            .await
            .map(|one| (one.commits, one.feat_commits))
            .map_err(|error| error.0);
        (release, behind)
    });
    let by_release: BTreeMap<String, Result<(u32, Option<u32>), String>> =
        futures_util::future::join_all(reads)
            .await
            .into_iter()
            .collect();
    Ok(nodes
        .into_iter()
        .map(|(origin, label, release)| {
            let mut lag = NodeRelease {
                origin,
                label,
                release: release.as_deref().map(shown_release),
                behind_commits: None,
                behind_feat_commits: None,
                reason: None,
            };
            match release.as_deref().map(|release| &by_release[release]) {
                None => lag.reason = Some("this node has not read what the node runs".into()),
                Some(Ok((commits, feat))) => {
                    lag.behind_commits = Some(*commits);
                    lag.behind_feat_commits = *feat;
                }
                Some(Err(reason)) => lag.reason = Some(reason.clone()),
            }
            lag
        })
        .collect())
}

/// How long what GitHub said is given again: reading is slow and spends the rate limit of the login that the
/// evaluation also needs, so a review asked for again within ten minutes reads nothing.
pub const KEPT_FOR: agency_proto::clock::Duration = agency_proto::clock::Duration::minutes(10);

/// An answer given lately, and what it was made for: the org, the period, and the node's configuration, which any
/// change of makes it stale.
#[derive(Clone, Debug)]
pub struct KeptGithub {
    at: agency_proto::clock::OffsetDateTime,
    made_for: String,
    progress: Option<GithubProgress>,
}

/// What GitHub says of the repositories the node's `progress` setting names (or its teams'), over `period`; none
/// when it names none. Given again for `KEPT_FOR` after it was read, for the same org and days and the same
/// configuration.
pub async fn github_progress(node: &Node, org: &Id, period: &Period) -> Option<GithubProgress> {
    let made_for = format!("{org}/{}/{:?}", period.first().as_str(), node.config());
    let now = node.now();
    if let Some(kept) = node.kept_progress_github() {
        if kept.made_for == made_for && now - kept.at < KEPT_FOR {
            return kept.progress;
        }
    }
    let progress = read_github(node, org, period).await;
    // An answer that names what is still being read is not given again for ten minutes: the next question asks the
    // source again, which has had the time to finish that read.
    if !progress.as_ref().is_some_and(is_still_being_read) {
        node.keep_progress_github(KeptGithub {
            at: now,
            made_for,
            progress: progress.clone(),
        });
    }
    progress
}

/// Whether the answer leaves out something because a read of GitHub is not finished.
fn is_still_being_read(progress: &GithubProgress) -> bool {
    progress
        .unavailable
        .iter()
        .map(|one| one.reason.as_str())
        .chain(
            progress
                .nodes
                .iter()
                .filter_map(|one| one.reason.as_deref()),
        )
        .any(|reason| reason == crate::ports::STILL_BEING_READ)
}

async fn read_github(node: &Node, org: &Id, period: &Period) -> Option<GithubProgress> {
    let config = node.config();
    let sites = config.progress.sites(&config);
    if sites.is_empty() {
        return None;
    }
    let label = config.progress.request_label().to_owned();
    let delivery = node.delivery();
    let reads = sites
        .iter()
        .map(|site| read_site(delivery, site, period, &label));
    let release_site = config.progress.release_site(&config);
    let lags = async {
        match &release_site {
            // What this node kept of the other nodes cannot be read: the comparison is not made, and says why.
            Some(site) => node_lags(node, org, delivery, site)
                .await
                .map_err(|reason| RepoUnavailable {
                    repo: repo_of(site),
                    reason,
                }),
            None => Ok(vec![]),
        }
    };
    let (answers, nodes) =
        futures_util::future::join(futures_util::future::join_all(reads), lags).await;
    let mut progress = GithubProgress {
        issues_closed: 0,
        owner_requests_closed: 0,
        owner_requests_open: 0,
        oldest_owner_request: None,
        releases: vec![],
        by_repository: vec![],
        nodes: vec![],
        unavailable: vec![],
    };
    let mut oldest: Option<OpenRequestProgress> = None;
    for (site, answer) in sites.iter().zip(answers) {
        match answer {
            Ok(read) => {
                progress.issues_closed += read.row.issues_closed;
                progress.owner_requests_closed += read.row.owner_requests_closed;
                progress.owner_requests_open += read.row.owner_requests_open;
                progress.releases.extend(read.releases);
                progress.by_repository.push(read.row);
                if let Some(one) = read.oldest {
                    if oldest
                        .as_ref()
                        .is_none_or(|kept| one.opened_at.as_str() < kept.opened_at.as_str())
                    {
                        oldest = Some(one);
                    }
                }
            }
            Err(reason) => progress.unavailable.push(RepoUnavailable {
                repo: repo_of(site),
                reason,
            }),
        }
    }
    progress
        .releases
        .sort_by(|a, b| a.published_at.as_str().cmp(b.published_at.as_str()));
    progress.oldest_owner_request = oldest;
    match nodes {
        Ok(nodes) => progress.nodes = nodes,
        Err(unavailable) => progress.unavailable.push(unavailable),
    }
    Some(progress)
}
