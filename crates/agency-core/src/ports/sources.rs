//! Where numbers come from outside the node: a team's delivery (its repositories) and the funding sources' usage.
use crate::config::{DeliverySite, FundingConfig};
use crate::delivery::DeliveryFacts;
use crate::error::Result;
use agency_proto::client::UsageWindow;
use agency_proto::clock::OffsetDateTime;
use agency_proto::Timestamp;
use async_trait::async_trait;

/// Why a team's delivery facts could not be read. The text is plain, and holds no secret and no address:
/// it goes to clients.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeliveryError(pub String);

/// Reads the facts a team's delivery numbers are worked out from (GitHub, through the machine's `gh`).
#[async_trait]
pub trait DeliverySource: Send + Sync {
    /// The pull requests of the repositories `site` names, on the host it names, merged since `since`,
    /// and the runs of CI on their default branches from about then on, enough to tell what state each
    /// branch was in at `since`.
    async fn facts(
        &self,
        site: &DeliverySite,
        since: OffsetDateTime,
    ) -> Result<DeliveryFacts, DeliveryError>;

    /// What GitHub says of the one repository of `site` (and its host), with the issues closed since `since`
    /// and the label that marks a request of the owner.
    async fn repo_facts(
        &self,
        site: &DeliverySite,
        since: OffsetDateTime,
        request_label: &str,
    ) -> Result<RepoFacts, DeliveryError> {
        let _ = (site, since, request_label);
        Err(DeliveryError(NOT_READ_HERE.into()))
    }

    /// `repo_facts`, waiting at most `wait` for a read that has to be made, as `facts_within` does.
    async fn repo_facts_within(
        &self,
        site: &DeliverySite,
        since: OffsetDateTime,
        request_label: &str,
        wait: std::time::Duration,
    ) -> Result<RepoFacts, DeliveryError> {
        let _ = wait;
        self.repo_facts(site, since, request_label).await
    }

    /// The open issues of the repositories of `site` (and its host), and those of them opened before
    /// `opened_before`.
    async fn open_issues(
        &self,
        site: &DeliverySite,
        opened_before: OffsetDateTime,
    ) -> Result<OpenIssues, DeliveryError> {
        let _ = (site, opened_before);
        Err(DeliveryError(NOT_READ_HERE.into()))
    }

    /// `open_issues`, waiting at most `wait` for a read that has to be made, as `facts_within` does.
    async fn open_issues_within(
        &self,
        site: &DeliverySite,
        opened_before: OffsetDateTime,
        wait: std::time::Duration,
    ) -> Result<OpenIssues, DeliveryError> {
        let _ = wait;
        self.open_issues(site, opened_before).await
    }

    /// How far the default branch of the one repository of `site` is ahead of `tag`.
    async fn behind(&self, site: &DeliverySite, tag: &str) -> Result<Behind, DeliveryError> {
        let _ = (site, tag);
        Err(DeliveryError(NOT_READ_HERE.into()))
    }

    /// `behind`, waiting at most `wait` for a read that has to be made, as `facts_within` does.
    async fn behind_within(
        &self,
        site: &DeliverySite,
        tag: &str,
        wait: std::time::Duration,
    ) -> Result<Behind, DeliveryError> {
        let _ = wait;
        self.behind(site, tag).await
    }

    /// When GitHub published each of the latest releases of Agency itself, by release (`MAJOR.MINOR.PATCH`), waiting
    /// at most `wait` for a read that has to be made.
    async fn releases_published_within(
        &self,
        wait: std::time::Duration,
    ) -> Result<std::collections::BTreeMap<String, OffsetDateTime>, DeliveryError> {
        let _ = wait;
        Err(DeliveryError(NOT_READ_HERE.into()))
    }

    /// `facts`, waiting at most `wait` for a read that has to be made: a source that keeps what it read answers
    /// from that, as old as it is (`DeliveryFacts::read_at`), and goes on reading in the background; when nothing
    /// is kept it fails with [`STILL_BEING_READ`] after `wait`, and the read goes on for the next question. A
    /// source that keeps nothing waits for the read, as `facts` does.
    async fn facts_within(
        &self,
        site: &DeliverySite,
        since: OffsetDateTime,
        wait: std::time::Duration,
    ) -> Result<DeliveryFacts, DeliveryError> {
        let _ = wait;
        self.facts(site, since).await
    }
}

/// An issue that carries the label of requests from the owner and is still open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenRequest {
    pub number: u64,
    pub opened_at: OffsetDateTime,
}

/// A release that was published.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReleaseCut {
    pub tag: String,
    pub published_at: OffsetDateTime,
}

/// What GitHub says of one repository besides its pull requests, for a review of progress.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RepoFacts {
    /// How many issues (never pull requests) were closed since the period began.
    pub issues_closed: u32,
    /// How many of those carry the label that marks a request of the owner.
    pub requests_closed: u32,
    /// Every request of the owner that is open now.
    pub open_requests: Vec<OpenRequest>,
    /// The releases published since the period began.
    pub releases: Vec<ReleaseCut>,
}

/// The open issues (never pull requests) of a team's repositories, at the time they were read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OpenIssues {
    pub open: u32,
    /// Of those, the ones opened before the time the question named.
    pub older: u32,
}

/// How far the default branch of a repository is ahead of a tag.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Behind {
    pub commits: u32,
    /// Of those commits, the ones whose message begins with `feat`; not known when GitHub did not list them all.
    pub feat_commits: Option<u32>,
}

/// Why a source cannot read what a review of progress asks of it: it reads no GitHub (a test node).
pub const NOT_READ_HERE: &str = "this node does not read GitHub for progress";

/// Why a read of GitHub that is still under way failed: nothing is wrong, the numbers are not there yet.
pub const STILL_BEING_READ: &str =
    "the numbers are still being read from GitHub; ask again in a moment";

/// One reading of a source's 7-day window, as the node's collector took it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageReading {
    /// When the reading was taken.
    pub at: Timestamp,
    /// Percent of the 7-day window used.
    pub seven_day: u32,
    /// When that window ends.
    pub resets_at: Timestamp,
}

/// Reads how much of a funding source has been used.
pub trait FundingSource: Send + Sync {
    /// The windows that could be read and when; nothing when the usage is unknown.
    fn usage(&self, source: &FundingConfig) -> (Vec<UsageWindow>, Option<Timestamp>);

    /// The readings the node kept of the source's 7-day window, oldest first; none for a source whose usage
    /// another tool keeps.
    fn readings(&self, _source: &FundingConfig) -> Vec<UsageReading> {
        vec![]
    }

    /// What the node keeps of the account the source is signed in to (`agency_proto::funding::subscription_hash`), when
    /// its collector read it; never the account itself. Nothing for a source whose usage another tool keeps.
    fn subscription(&self, _source: &FundingConfig) -> Option<String> {
        None
    }
}
