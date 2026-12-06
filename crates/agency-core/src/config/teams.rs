//! The teams a node hosts: who owns each, what runs it, and where its delivery numbers come from.
use super::{DeliveryConfig, DeliverySite};
use agency_proto::Id;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Account {
    pub id: Id,
    pub label: String,
}

/// A team this node hosts, and the command that runs its agency-runtime/1 runtime. Made with
/// `HostedTeam::new`, so a new setting gets its default in one place and not in every place that builds one
/// (other crates cannot build it by hand; a test keeps this crate from doing it either).
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[non_exhaustive]
pub struct HostedTeam {
    pub org: Id,
    pub team: Id,
    /// The org person who owns the team. Requests without an addressee go to them.
    pub owner: Id,
    /// Runtime names of other addressees, mapped to org person ids.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub people: BTreeMap<String, Id>,
    pub runtime: RuntimeCommand,
    /// Where the team's delivery numbers come from. Without it, the team has none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub delivery: Option<DeliveryConfig>,
    /// Messages from the team's owner to its agents. Without it, only a device whose key the hardware keeps writes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub talk: Option<TalkSettings>,
}

/// How a team's node takes messages to its agents (docs/protocol.md, "Messages to agents").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TalkSettings {
    /// The key custodies a writing device may have. `["hardware"]` while agents run as the node's OS user, since a
    /// browser on that machine keeps its keys in a profile the same OS user can read; an owner may add `"browser"`.
    pub custody: Vec<agency_proto::Custody>,
}

impl TalkSettings {
    /// A team's `talk` as the node reads it: at least one custody, and never `file`, since a key in a file is one any
    /// process of the node's OS user can read and sign with (`at` names the setting in the refusal).
    pub fn check(&self, at: &str) -> Result<(), String> {
        if self.custody.is_empty() {
            return Err(format!(
                "{at}.custody is empty (list hardware, and browser if it may write too)"
            ));
        }
        if self.custody.contains(&agency_proto::Custody::File) {
            return Err(format!(
                "{at}.custody lists file (a key in a file never writes to an agent)"
            ));
        }
        Ok(())
    }
}

use agency_proto::team_talk::DEFAULT_TALK_CUSTODY;

/// A list of custodies as `config.json` and the definition write it: `["hardware", "browser"]`.
pub fn custody_words(custody: &[agency_proto::Custody]) -> String {
    let names: Vec<String> = custody
        .iter()
        .map(|one| {
            let name = match one {
                agency_proto::Custody::Hardware => "hardware",
                agency_proto::Custody::Browser => "browser",
                agency_proto::Custody::File => "file",
            };
            format!("\"{name}\"")
        })
        .collect();
    format!("[{}]", names.join(", "))
}

impl HostedTeam {
    /// The custodies a device may have to write to this team's agents. The org's definition says it when it sets the
    /// team's `talk` (`units[].team.talk`, the root's alone); this node's own `talk` is read only while it does not, and
    /// gives the default (`DEFAULT_TALK_CUSTODY`, the hardware only) when it says nothing too. Without the definition at
    /// hand (`None`), the node's own setting. Otherwise, why the node's setting takes none: a setting that is wrong
    /// turns messages off for this team only, and never stops the node, which serves everything else.
    pub fn talk_custody(
        &self,
        definition: Option<&agency_proto::OrgDefinition>,
    ) -> Result<Vec<agency_proto::Custody>, String> {
        if let Some(set) = definition.and_then(|definition| definition.talk_custody(&self.team)) {
            return Ok(set);
        }
        match &self.talk {
            None => Ok(DEFAULT_TALK_CUSTODY.to_vec()),
            Some(talk) => talk
                .check(&format!("teams {}/{} talk", self.org, self.team))
                .map(|()| talk.custody.clone()),
        }
    }

    /// Why messages to this team's agents are off, when the setting read is wrong: for the log and `agency status`.
    pub fn talk_problem(&self, definition: Option<&agency_proto::OrgDefinition>) -> Option<String> {
        self.talk_custody(definition).err()
    }

    /// This node's own `talk` when the org's definition sets the team's and the two differ: it is not read, and
    /// `agency status` says so, so that the owner takes it out.
    pub fn talk_overridden(
        &self,
        definition: Option<&agency_proto::OrgDefinition>,
    ) -> Option<String> {
        let set = definition?.talk_custody(&self.team)?;
        let own = self.talk.as_ref()?;
        (own.custody != set).then(|| {
            format!(
                "teams {}/{} talk.custody in config.json is not read: the org's definition says {}",
                self.org,
                self.team,
                custody_words(&set)
            )
        })
    }

    /// The same team, taking messages from devices of these custodies.
    pub fn with_talk_custody(self, custody: Vec<agency_proto::Custody>) -> Self {
        Self {
            talk: Some(TalkSettings { custody }),
            ..self
        }
    }

    /// A team of `org` owned by `owner`, run by `runtime`, with no other addressees.
    pub fn new(org: Id, team: Id, owner: Id, runtime: RuntimeCommand) -> Self {
        Self {
            org,
            team,
            owner,
            people: BTreeMap::new(),
            runtime,
            delivery: None,
            talk: None,
        }
    }

    /// The same team with these addressees: runtime names mapped to org person ids.
    pub fn with_people(self, people: BTreeMap<String, Id>) -> Self {
        Self { people, ..self }
    }

    /// The same team, whose delivery numbers are worked out from these GitHub repositories (`owner/name`)
    /// on github.com.
    pub fn with_delivery(self, repos: Vec<String>) -> Self {
        Self {
            delivery: Some(DeliveryConfig {
                repos,
                host: None,
                team_field: None,
                team_value: None,
            }),
            ..self
        }
    }

    /// The same team, counting only the pull requests whose issue has `value` in the board's `field`
    /// (a team that shares its repositories with others). It changes nothing for a team without delivery.
    pub fn with_team_value(self, field: impl Into<String>, value: impl Into<String>) -> Self {
        let delivery = self.delivery.map(|delivery| DeliveryConfig {
            team_field: Some(field.into()),
            team_value: Some(value.into()),
            ..delivery
        });
        Self { delivery, ..self }
    }

    /// The same team, whose delivery numbers are worked out from these repositories (`owner/name`) on
    /// the GitHub host `host` (a host name, for a GitHub Enterprise Server).
    pub fn with_delivery_on(self, host: impl Into<String>, repos: Vec<String>) -> Self {
        Self {
            delivery: Some(DeliveryConfig {
                repos,
                host: Some(host.into()),
                team_field: None,
                team_value: None,
            }),
            ..self
        }
    }

    /// What a read of the team's delivery numbers depends on, when the configuration names at least one
    /// repository: no repository, no source.
    pub fn delivery_source(&self) -> Option<DeliverySite> {
        let delivery = self.delivery.as_ref()?;
        if delivery.repos.is_empty() {
            return None;
        }
        let site = DeliverySite::new(delivery.repos.clone());
        Some(match &delivery.host {
            Some(host) => site.with_host(host),
            None => site,
        })
    }

    /// The same team run by another command.
    pub fn with_runtime(self, runtime: RuntimeCommand) -> Self {
        Self { runtime, ..self }
    }

    /// The org person a request is addressed to: `to` from the `people` map, otherwise the owner.
    pub fn addressee(&self, to: Option<&str>) -> &Id {
        to.and_then(|name| self.people.get(name))
            .unwrap_or(&self.owner)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RuntimeCommand {
    /// The program and its arguments.
    pub command: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub env: BTreeMap<String, String>,
}

impl RuntimeCommand {
    /// A command with no environment.
    pub fn of(command: Vec<String>) -> Self {
        Self {
            command,
            env: BTreeMap::new(),
        }
    }

    /// The same command with this environment.
    pub fn with_env(self, env: BTreeMap<String, String>) -> Self {
        Self { env, ..self }
    }

    /// The scrum harness's runtime for the team whose state lives in `state_dir`.
    pub fn scrum(scrum: &std::path::Path, state_dir: &std::path::Path) -> Self {
        let env = BTreeMap::from([(
            "SCRUM_STATE_DIR".to_owned(),
            state_dir.display().to_string(),
        )]);
        Self {
            command: vec![scrum.display().to_string(), "runtime".to_owned()],
            env,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    #[test]
    fn requests_go_to_mapped_people_and_otherwise_to_the_owner() {
        let runtime = RuntimeCommand::of(vec!["true".into()]);
        let team = HostedTeam::new(id("acme"), id("app"), id("alice"), runtime)
            .with_people(BTreeMap::from([("reviewer".to_owned(), id("bob"))]));
        assert_eq!(team.addressee(None), &id("alice"));
        assert_eq!(team.addressee(Some("reviewer")), &id("bob"));
        assert_eq!(team.addressee(Some("someone-else")), &id("alice"));
    }
}
