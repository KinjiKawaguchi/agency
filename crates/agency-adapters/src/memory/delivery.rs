//! A delivery source (`DeliverySource`) that answers what a test sets.
use agency_core::config::DeliverySite;
use agency_core::delivery::DeliveryFacts;
use agency_core::ports::{Behind, DeliveryError, DeliverySource, OpenIssues, RepoFacts};
use agency_proto::clock::OffsetDateTime;
use async_trait::async_trait;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

/// What a `MemoryDelivery` answers, and what it was asked.
#[derive(Default, Debug)]
pub struct MemoryDeliveryState {
    /// The facts it answers; the reason it fails with; `None` fails as GitHub being unavailable.
    pub facts: Option<Result<DeliveryFacts, String>>,
    /// The site (the host and the repositories) and the start of the period of each read.
    pub asked: Vec<(DeliverySite, OffsetDateTime)>,
    /// How long a read takes (GitHub is slow): it answers after this.
    pub delay: std::time::Duration,
    /// How old it says the facts it answers are, when set.
    pub age: Option<std::time::Duration>,
    /// What it answers of a repository besides its pull requests, by the repository's name in lower case; a
    /// repository not here fails as GitHub being unavailable.
    pub repos: HashMap<String, Result<RepoFacts, String>>,
    /// When the releases of Agency were published, or the reason it fails with; `None` fails as GitHub being
    /// unavailable.
    pub published: Option<Result<BTreeMap<String, OffsetDateTime>, String>>,
    /// How often the releases were read.
    pub published_asked: usize,
    /// The open issues it answers, or the reason it fails with; `None` fails as GitHub being unavailable.
    pub issues: Option<Result<OpenIssues, String>>,
    /// The site and the time asked about of each read of the open issues.
    pub issues_asked: Vec<(DeliverySite, OffsetDateTime)>,
    /// How far the default branch is ahead of a tag, by the tag; a tag not here fails the same way.
    pub behind: HashMap<String, Result<Behind, String>>,
    /// The label of the owner's requests each repository read was asked with.
    pub labels_asked: Vec<String>,
    /// How long a read of a repository besides its pull requests, or of a distance from a tag, takes.
    pub repo_delay: std::time::Duration,
    /// The tag of each read of a distance from the default branch.
    pub behind_asked: Vec<String>,
}

/// A source of delivery facts that answers from memory.
#[derive(Clone, Default)]
pub struct MemoryDelivery(pub Arc<Mutex<MemoryDeliveryState>>);

#[async_trait]
impl DeliverySource for MemoryDelivery {
    async fn facts(
        &self,
        site: &DeliverySite,
        since: OffsetDateTime,
    ) -> Result<DeliveryFacts, DeliveryError> {
        let delay = {
            let mut state = self
                .0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.asked.push((site.clone(), since));
            state.delay
        };
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        let state = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match &state.facts {
            Some(Ok(facts)) => Ok(DeliveryFacts {
                age: state.age.or(facts.age),
                ..facts.clone()
            }),
            Some(Err(reason)) => Err(DeliveryError(reason.clone())),
            None => Err(DeliveryError("GitHub did not answer the request".into())),
        }
    }

    async fn repo_facts(
        &self,
        site: &DeliverySite,
        _since: OffsetDateTime,
        request_label: &str,
    ) -> Result<RepoFacts, DeliveryError> {
        let delay = {
            let mut state = self
                .0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.labels_asked.push(request_label.to_owned());
            state.repo_delay
        };
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        let state = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let repo = site.repos.first().map(|repo| repo.to_ascii_lowercase());
        match repo.and_then(|repo| state.repos.get(&repo)) {
            Some(Ok(facts)) => Ok(facts.clone()),
            Some(Err(reason)) => Err(DeliveryError(reason.clone())),
            None => Err(DeliveryError("GitHub did not answer the request".into())),
        }
    }

    async fn releases_published_within(
        &self,
        _wait: std::time::Duration,
    ) -> Result<BTreeMap<String, OffsetDateTime>, DeliveryError> {
        let mut state = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.published_asked += 1;
        match &state.published {
            Some(Ok(published)) => Ok(published.clone()),
            Some(Err(reason)) => Err(DeliveryError(reason.clone())),
            None => Err(DeliveryError("GitHub did not answer the request".into())),
        }
    }

    async fn open_issues(
        &self,
        site: &DeliverySite,
        opened_before: OffsetDateTime,
    ) -> Result<OpenIssues, DeliveryError> {
        let mut state = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        state.issues_asked.push((site.clone(), opened_before));
        match &state.issues {
            Some(Ok(issues)) => Ok(*issues),
            Some(Err(reason)) => Err(DeliveryError(reason.clone())),
            None => Err(DeliveryError("GitHub did not answer the request".into())),
        }
    }

    async fn behind(&self, _site: &DeliverySite, tag: &str) -> Result<Behind, DeliveryError> {
        let delay = {
            let mut state = self
                .0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.behind_asked.push(tag.to_owned());
            state.repo_delay
        };
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        let state = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match state.behind.get(tag) {
            Some(Ok(behind)) => Ok(*behind),
            Some(Err(reason)) => Err(DeliveryError(reason.clone())),
            None => Err(DeliveryError("GitHub did not answer the request".into())),
        }
    }
}
