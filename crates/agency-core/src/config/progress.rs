//! What a review of the org's progress reads from GitHub besides the teams' pull requests: which repositories, the
//! label of the owner's requests, and where the node's releases are cut. GitHub is read with the machine's own `gh`
//! login, read-only; the configuration holds no token.
use super::delivery::is_host_name;
use super::NodeConfig;
use crate::config::DeliverySite;
use agency_proto::evaluation::{is_repository, MAX_REPOSITORIES};
use serde::{Deserialize, Serialize};

/// The label of the owner's requests unless the setting names another.
pub const DEFAULT_REQUEST_LABEL: &str = "owner-request";

/// The longest the label may be, in characters.
const MOST_LABEL: usize = 80;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProgressConfig {
    /// The repositories (`owner/name`) whose issues, requests and releases are counted. Without them, the
    /// repositories of the teams this node hosts (`teams[].delivery.repos`), each once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    repos: Vec<String>,
    /// The GitHub host of `repos` and `releaseRepo`, for a GitHub Enterprise Server; github.com without it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    host: Option<String>,
    /// The label of the issues the owner asked for. Default `owner-request`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    owner_request_label: Option<String>,
    /// The repository whose releases the nodes run (tags `v<release>`), to tell how far each node is behind its
    /// default branch. Without it, the one repository of the review when there is exactly one, and none otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    release_repo: Option<String>,
}

impl ProgressConfig {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_repos(self, repos: Vec<String>) -> Self {
        Self { repos, ..self }
    }

    pub fn with_host(self, host: impl Into<String>) -> Self {
        Self {
            host: Some(host.into()),
            ..self
        }
    }

    pub fn with_owner_request_label(self, label: impl Into<String>) -> Self {
        Self {
            owner_request_label: Some(label.into()),
            ..self
        }
    }

    pub fn with_release_repo(self, repo: impl Into<String>) -> Self {
        Self {
            release_repo: Some(repo.into()),
            ..self
        }
    }

    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The label of the owner's requests.
    pub fn request_label(&self) -> &str {
        self.owner_request_label
            .as_deref()
            .unwrap_or(DEFAULT_REQUEST_LABEL)
    }

    /// Why these settings cannot be used, in words that name the setting.
    pub fn check(&self) -> Result<(), String> {
        let at = "progress";
        if self.repos.len() > MAX_REPOSITORIES {
            return Err(format!(
                "{at}.repos has more than {MAX_REPOSITORIES} entries"
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for (index, repo) in self.repos.iter().enumerate() {
            if !is_repository(repo) {
                return Err(format!("{at}.repos[{index}] is not written owner/name"));
            }
            if !seen.insert(repo.to_ascii_lowercase()) {
                return Err(format!(
                    "{at}.repos[{index}] names a repository twice (names ignore case)"
                ));
            }
        }
        if self
            .release_repo
            .as_deref()
            .is_some_and(|repo| !is_repository(repo))
        {
            return Err(format!("{at}.releaseRepo is not written owner/name"));
        }
        if self.host.as_deref().is_some_and(|host| !is_host_name(host)) {
            return Err(format!(
                "{at}.host is not a host name (letters, digits, hyphens and dots; no scheme, port or path)"
            ));
        }
        if let Some(label) = &self.owner_request_label {
            // A comma would name several labels to GitHub, which takes `labels=a,b` to mean both; a quote or a backslash
            // would end the quotes the label is searched in (`label:"..."`).
            let is_bad = label.trim().is_empty()
                || label.chars().count() > MOST_LABEL
                || label
                    .chars()
                    .any(|c| c.is_control() || matches!(c, ',' | '"' | '\\'));
            if is_bad {
                return Err(format!(
                    "{at}.ownerRequestLabel is empty, longer than {MOST_LABEL} characters, or holds a comma, a quote, a backslash or a control character"
                ));
            }
        }
        Ok(())
    }

    fn site(&self, repo: &str) -> DeliverySite {
        let site = DeliverySite::new(vec![repo.to_owned()]);
        match &self.host {
            Some(host) => site.with_host(host),
            None => site,
        }
    }

    /// The repositories to read, each as a site of its own: the ones named, or else those of the hosted teams'
    /// delivery settings, each once (names ignore case) on the host its team names.
    pub fn sites(&self, config: &NodeConfig) -> Vec<DeliverySite> {
        if !self.repos.is_empty() {
            return self.repos.iter().map(|repo| self.site(repo)).collect();
        }
        let mut seen = std::collections::BTreeSet::new();
        let mut sites = vec![];
        for team in &config.teams {
            let Some(delivery) = &team.delivery else {
                continue;
            };
            for repo in &delivery.repos {
                let mut site = DeliverySite::new(vec![repo.clone()]);
                if let Some(host) = &delivery.host {
                    site = site.with_host(host);
                }
                if seen.insert((site.host.clone(), repo.to_ascii_lowercase())) {
                    sites.push(site);
                }
            }
        }
        sites
    }

    /// Where the releases are, or none: the setting, or else the one repository when there is only one.
    pub fn release_site(&self, config: &NodeConfig) -> Option<DeliverySite> {
        if let Some(repo) = &self.release_repo {
            return Some(self.site(repo));
        }
        let mut sites = self.sites(config);
        (sites.len() == 1).then(|| sites.remove(0))
    }
}

#[cfg(test)]
mod tests;
