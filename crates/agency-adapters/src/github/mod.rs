//! GitHub as the source of a team's delivery facts, read through the machine's `gh` (read-only).
mod cache;
mod gh;
mod memo;
mod pulls;
mod read_at;
mod repo;
mod runs;

use agency_core::config::{is_host_name, DeliverySite};
use agency_core::delivery::DeliveryFacts;
use agency_core::ports::{Behind, DeliveryError, DeliverySource, OpenIssues, RepoFacts};
use agency_proto::clock::OffsetDateTime;
use agency_proto::evaluation::split_repository;
use async_trait::async_trait;
use std::collections::BTreeMap;
use std::sync::Arc;

pub use cache::CachedDelivery;
pub use gh::{Gh, GhCli, GhError};

pub struct GithubDelivery {
    gh: Arc<dyn Gh>,
}

impl GithubDelivery {
    pub fn new(gh: Arc<dyn Gh>) -> Self {
        Self { gh }
    }
}

impl Default for GithubDelivery {
    fn default() -> Self {
        Self::new(Arc::new(GhCli::default()))
    }
}

/// A repository to read: `owner/name` on a host that `gh` is told, unless it is github.com.
pub(super) struct Repo<'a> {
    host: Option<&'a str>,
    owner: &'a str,
    name: &'a str,
}

impl Repo<'_> {
    fn full_name(&self) -> String {
        format!("{}/{}", self.owner, self.name)
    }

    /// The arguments of a `gh api` call for this repository: the host it is told, nothing for github.com
    /// so that its call is the same as ever, then `rest`, which starts with the endpoint.
    fn api(&self, rest: Vec<String>) -> Vec<String> {
        let host = self
            .host
            .map(|host| ["--hostname".to_owned(), host.to_owned()])
            .into_iter()
            .flatten();
        ["api".to_owned()]
            .into_iter()
            .chain(host)
            .chain(rest)
            .collect()
    }
}

#[async_trait]
impl DeliverySource for GithubDelivery {
    async fn facts(
        &self,
        site: &DeliverySite,
        since: OffsetDateTime,
    ) -> Result<DeliveryFacts, DeliveryError> {
        let host = site.host.as_deref();
        if host.is_some_and(|host| !is_host_name(host)) {
            return Err(DeliveryError(
                "the GitHub host the team names is not a host name".into(),
            ));
        }
        let mut facts = DeliveryFacts::default();
        for repo in &site.repos {
            let (owner, name) = split_repository(repo).ok_or_else(|| {
                DeliveryError("a repository of the team is not written owner/name".into())
            })?;
            let repo = Repo { host, owner, name };
            let fail = |error: GhError| {
                DeliveryError(
                    match host {
                        Some(_) => error.own_host_reason(),
                        None => error.reason(),
                    }
                    .into(),
                )
            };
            facts.pull_requests.extend(
                pulls::merged_since(self.gh.as_ref(), &repo, since)
                    .await
                    .map_err(fail)?,
            );
            facts.runs.extend(
                runs::main_runs(self.gh.as_ref(), &repo, since)
                    .await
                    .map_err(fail)?,
            );
        }
        Ok(facts)
    }

    async fn repo_facts(
        &self,
        site: &DeliverySite,
        since: OffsetDateTime,
        request_label: &str,
    ) -> Result<RepoFacts, DeliveryError> {
        let (host, owner, name) = single_repo(site)?;
        let repo = Repo { host, owner, name };
        repo::repo_facts(self.gh.as_ref(), &repo, since, request_label)
            .await
            .map_err(|error| fail(host, error))
    }

    async fn releases_published_within(
        &self,
        _wait: std::time::Duration,
    ) -> Result<BTreeMap<String, OffsetDateTime>, DeliveryError> {
        repo::releases_published(self.gh.as_ref())
            .await
            .map_err(|error| fail(None, error))
    }

    async fn open_issues(
        &self,
        site: &DeliverySite,
        opened_before: OffsetDateTime,
    ) -> Result<OpenIssues, DeliveryError> {
        let each: Vec<DeliverySite> = site
            .repos
            .iter()
            .map(|one| {
                let each = DeliverySite::new(vec![one.clone()]);
                match &site.host {
                    Some(host) => each.with_host(host),
                    None => each,
                }
            })
            .collect();
        let repos = each
            .iter()
            .map(|one| single_repo(one).map(|(host, owner, name)| Repo { host, owner, name }))
            .collect::<Result<Vec<_>, _>>()?;
        repo::open_issues(self.gh.as_ref(), &repos, opened_before)
            .await
            .map_err(|error| fail(site.host.as_deref(), error))
    }

    async fn behind(&self, site: &DeliverySite, tag: &str) -> Result<Behind, DeliveryError> {
        let (host, owner, name) = single_repo(site)?;
        let repo = Repo { host, owner, name };
        repo::behind(self.gh.as_ref(), &repo, tag)
            .await
            .map_err(|error| fail(host, error))
    }
}

/// The host, owner and name of the one repository `site` names, which must be written so and on a host name.
fn single_repo(site: &DeliverySite) -> Result<(Option<&str>, &str, &str), DeliveryError> {
    let host = site.host.as_deref();
    if host.is_some_and(|host| !is_host_name(host)) {
        return Err(DeliveryError(
            "the GitHub host the team names is not a host name".into(),
        ));
    }
    let [one] = site.repos.as_slice() else {
        return Err(DeliveryError("one repository is read at a time".into()));
    };
    let (owner, name) = split_repository(one)
        .ok_or_else(|| DeliveryError("a repository is not written owner/name".into()))?;
    Ok((host, owner, name))
}

fn fail(host: Option<&str>, error: GhError) -> DeliveryError {
    DeliveryError(
        match host {
            Some(_) => error.own_host_reason(),
            None => error.reason(),
        }
        .into(),
    )
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod repo_tests;
