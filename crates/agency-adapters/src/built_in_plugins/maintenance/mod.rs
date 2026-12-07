//! The plugin built into the node that reads the maintenance state of GitHub repositories ("The plugins built into the
//! node" in docs/protocol.md): for each repository the owner lists, its open Dependabot alerts by severity and its open
//! dependency-update pull requests (Dependabot's and Renovate's) with the age of the oldest.
//!
//! The token is the value of the one key of the entry. It is given to the API of GitHub at one origin and to nothing
//! else (`Https`): it is in no request but the header of a call to that origin, and in no log line, error or answer.
//! The repositories are the entry's settings, which no request can change.
mod answer;
mod github;
#[cfg(test)]
mod paging_tests;
mod repository;
mod spec;
#[cfg(test)]
mod tests;

use crate::built_in_http::{Https, Origin};
use agency_core::ports::{BuiltInKey, BuiltInPlugin, PluginFailure};
use agency_proto::plugin::{Description, ReadRequest, SettingValue};
use agency_proto::{clock, Id};
use answer::{Alerts, RepositoryRead, Updates};
use async_trait::async_trait;
use futures_util::StreamExt;
use github::{GitHub, NotRead};
use repository::{repositories, Repository};
use serde_json::Value;
use std::collections::BTreeMap;
use std::time::Duration;
use time::OffsetDateTime;

const ID: &str = "agency-maintenance";
/// The one host the plugin of the release reads: the origin of its token.
const GITHUB_HOST: &str = "api.github.com";
/// How many repositories are read at once.
const AT_ONCE: usize = 5;
/// One call of the API may take this long; a whole read ends at the 20 seconds the node gives a built-in.
const CALL_SECONDS: u64 = 15;
/// The accounts that open dependency-update pull requests.
const UPDATE_AUTHORS: [&str; 2] = ["dependabot[bot]", "renovate[bot]"];

pub struct Maintenance {
    github: Option<GitHub>,
}

impl Maintenance {
    /// The plugin reading the API of GitHub.
    pub fn of_github() -> Self {
        let origin = Origin::https(GITHUB_HOST).expect("the host of GitHub is a host");
        Self::reading(origin)
    }

    /// The plugin reading the API at `origin`.
    pub fn reading(origin: Origin) -> Self {
        let https = Https::new(origin, Duration::from_secs(CALL_SECONDS));
        Self {
            github: https.map(GitHub::new),
        }
    }
}

#[async_trait]
impl BuiltInPlugin for Maintenance {
    fn id(&self) -> Id {
        Id::parse(ID).expect("a built-in id is an id")
    }

    fn label(&self) -> &str {
        "Maintenance state"
    }

    fn reads(&self) -> &str {
        "Open Dependabot alerts and open dependency-update pull requests of GitHub repositories, read with a token"
    }

    fn key_count(&self) -> usize {
        1
    }

    fn describe(&self) -> Description {
        spec::description()
    }

    fn check_settings(&self, settings: &BTreeMap<String, SettingValue>) -> Result<(), String> {
        repositories(settings).map(|_| ())
    }

    async fn read(
        &self,
        request: &ReadRequest,
        keys: &[BuiltInKey],
    ) -> Result<Vec<u8>, PluginFailure> {
        let key = keys.first().ok_or(PluginFailure::KeyMissing)?;
        let github = self.github.as_ref().ok_or(PluginFailure::Failed)?;
        let repositories = repositories(&request.settings).map_err(|_| PluginFailure::Failed)?;
        let now = clock::parse(request.now.as_str()).ok_or(PluginFailure::Failed)?;
        let reads: Vec<RepositoryRead> = futures_util::stream::iter(repositories)
            .map(|repository| read_repository(github, key, repository))
            .buffered(AT_ONCE)
            .collect()
            .await;
        serde_json::to_vec(&answer::answer(&reads, now)).map_err(|_| PluginFailure::Failed)
    }
}

async fn read_repository(
    github: &GitHub,
    key: &BuiltInKey,
    repository: Repository,
) -> RepositoryRead {
    let (alerts, pulls) = tokio::join!(
        github.open_alerts(key, &repository),
        github.open_pulls(key, &repository)
    );
    RepositoryRead {
        alerts: alerts.and_then(|list| count_alerts(&list)).ok(),
        updates: pulls.and_then(|list| count_updates(&list)).ok(),
        repository,
    }
}

/// The alerts by severity. An alert whose severity is not one of the four is not counted as any: the list is then not
/// read, rather than read short.
fn count_alerts(alerts: &[Value]) -> Result<Alerts, NotRead> {
    let mut counts = Alerts::default();
    for alert in alerts {
        let severity = alert
            .pointer("/security_advisory/severity")
            .and_then(Value::as_str);
        let slot = match severity {
            Some("critical") => &mut counts.critical,
            Some("high") => &mut counts.high,
            Some("medium") => &mut counts.medium,
            Some("low") => &mut counts.low,
            _ => return Err(NotRead),
        };
        *slot += 1;
    }
    Ok(counts)
}

/// The open pull requests that Dependabot or Renovate opened: how many, and the time of the oldest.
fn count_updates(pulls: &[Value]) -> Result<Updates, NotRead> {
    let mut open = 0;
    let mut oldest: Option<OffsetDateTime> = None;
    for pull in pulls {
        let author = pull.pointer("/user/login").and_then(Value::as_str);
        if !author.is_some_and(|login| UPDATE_AUTHORS.contains(&login)) {
            continue;
        }
        let opened = pull
            .get("created_at")
            .and_then(Value::as_str)
            .and_then(clock::parse)
            .ok_or(NotRead)?;
        open += 1;
        oldest = Some(oldest.map_or(opened, |one| one.min(opened)));
    }
    Ok(Updates { open, oldest })
}
