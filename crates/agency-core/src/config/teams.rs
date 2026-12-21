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
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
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
    /// The custodies a device may have to write to this team's agents. With the org's definition at hand, the
    /// definition alone decides (agency#2824): the team's `talk` (`units[].team.talk`, the root's alone), or the default
    /// (`DEFAULT_TALK_CUSTODY`, the hardware only) when it sets none, as a definition written with departments and teams
    /// always does; never this node's own `talk`, so that no file of a machine widens who writes to an agent. Without
    /// the definition at hand (`None`, and then the node serves no team), this node's own setting, or the default. A
    /// setting of the node's that is wrong turns messages off for this team only, and never stops the node, which serves
    /// everything else.
    pub fn talk_custody(
        &self,
        definition: Option<&agency_proto::OrgDefinition>,
    ) -> Result<Vec<agency_proto::Custody>, String> {
        if let Some(definition) = definition {
            return Ok(definition
                .talk_custody(&self.team)
                .unwrap_or_else(|| DEFAULT_TALK_CUSTODY.to_vec()));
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

    /// This node's own `talk` when the custodies the org's definition gives the team (its `talk`, or the default) differ
    /// from it: it is not read, and `agency status` says so, so that the owner takes it out.
    pub fn talk_overridden(
        &self,
        definition: Option<&agency_proto::OrgDefinition>,
    ) -> Option<String> {
        let set = definition?
            .talk_custody(&self.team)
            .unwrap_or_else(|| DEFAULT_TALK_CUSTODY.to_vec());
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

    /// The same team, whose delivery numbers come from where `entry` (this node's own entry for it) says: the part of
    /// an entry that is the machine's, beside its runtime.
    pub fn with_delivery_of(self, entry: &HostedTeam) -> Self {
        Self {
            delivery: entry.delivery.clone(),
            ..self
        }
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

    /// The command for one team: each path component of its arguments and of its environment's values that is exactly
    /// `{org}` or `{team}` (a whole text, or a part between `/`) becomes the team's id, so that one command in
    /// `config.json` (`runtime`) runs each team with a state of its own, as `/srv/teams/{org}/{team}`. An id is one
    /// path component by its shape (lowercase letters, digits and `-`), so a team's place never leaves the directory
    /// the command names; a `{team}` inside a component (`{team}.json`) is left as written, and so are the program
    /// and the names of the variables.
    pub fn for_team(&self, org: &Id, team: &Id) -> Self {
        let fill = |text: &String| fill_components(text, org, team);
        let mut command = self.command.iter();
        let program = command.next().cloned();
        Self {
            command: program.into_iter().chain(command.map(fill)).collect(),
            env: self
                .env
                .iter()
                .map(|(name, value)| (name.clone(), fill(value)))
                .collect(),
        }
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

/// `text` with each `/`-separated component that is exactly `{org}` or `{team}` replaced by the id.
fn fill_components(text: &str, org: &Id, team: &Id) -> String {
    let parts: Vec<&str> = text
        .split('/')
        .map(|part| match part {
            "{org}" => org.as_str(),
            "{team}" => team.as_str(),
            other => other,
        })
        .collect();
    parts.join("/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::org::{Root, TeamPlace};
    use agency_proto::{AccountKey, Custody, OrgDefinition};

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

    #[test]
    fn a_team_reads_its_delivery_where_this_nodes_entry_for_it_says() {
        let runtime = RuntimeCommand::of(vec!["true".into()]);
        let entry = HostedTeam::new(id("acme"), id("app"), id("bob"), runtime.clone())
            .with_delivery_on("github.example.com", vec!["acme/app".into()]);
        let team =
            HostedTeam::new(id("acme"), id("app"), id("alice"), runtime).with_delivery_of(&entry);
        let source = DeliverySite::new(vec!["acme/app".into()]).with_host("github.example.com");
        assert_eq!(team.delivery_source(), Some(source));
    }

    fn team_saying(custody: Option<Vec<Custody>>) -> HostedTeam {
        let runtime = RuntimeCommand::of(vec!["true".into()]);
        let team = HostedTeam::new(id("acme"), id("app"), id("alice"), runtime);
        custody.map_or(team.clone(), |custody| team.with_talk_custody(custody))
    }

    /// acme in units, its team `app` with `custody` as its `talk` (`None`: no `talk`).
    fn definition_saying(custody: Option<Vec<Custody>>) -> OrgDefinition {
        let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
        let flat = OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            root,
            "2026-11-24T12:00:00Z".into(),
        )
        .with_teams(vec![TeamPlace::new(
            id("app"),
            "App",
            "https://one.example.com",
        )]);
        let mut org = agency_proto::org_units::lift(&flat).unwrap();
        let at = org.units().position(|unit| unit.id == id("app")).unwrap();
        org.units_mut()[at] = org.units_mut()[at].clone().with_talk_custody(custody);
        org
    }

    #[test]
    fn custodies_are_written_as_config_and_the_definition_write_them() {
        assert_eq!(custody_words(&[]), "[]");
        assert_eq!(custody_words(&[Custody::Hardware]), r#"["hardware"]"#);
        assert_eq!(
            custody_words(&[Custody::Hardware, Custody::Browser]),
            r#"["hardware", "browser"]"#
        );
        assert_eq!(custody_words(&[Custody::File]), r#"["file"]"#);
    }

    #[test]
    fn a_node_setting_the_definition_overrides_is_named_with_the_definitions_words() {
        let team = team_saying(Some(vec![Custody::Hardware, Custody::Browser]));
        let definition = definition_saying(Some(vec![Custody::Hardware]));
        assert_eq!(
            team.talk_overridden(Some(&definition)),
            Some(
                r#"teams acme/app talk.custody in config.json is not read: the org's definition says ["hardware"]"#
                    .to_owned()
            )
        );
    }

    #[test]
    fn a_node_setting_is_not_named_when_it_agrees_or_there_is_nothing_to_override() {
        let browsers = vec![Custody::Hardware, Custody::Browser];
        let agreeing = definition_saying(Some(browsers.clone()));
        assert_eq!(
            team_saying(Some(browsers.clone())).talk_overridden(Some(&agreeing)),
            None,
            "the same list"
        );
        assert_eq!(
            team_saying(Some(vec![Custody::Hardware]))
                .talk_overridden(Some(&definition_saying(None))),
            None,
            "the definition sets nothing and the node says the default"
        );
        assert_eq!(
            team_saying(Some(browsers)).talk_overridden(None),
            None,
            "no definition at hand"
        );
        assert_eq!(
            team_saying(None).talk_overridden(Some(&agreeing)),
            None,
            "the node says nothing"
        );
    }

    #[test]
    fn a_wrong_setting_is_a_problem_and_a_right_one_or_none_is_not() {
        let wrong = team_saying(Some(vec![Custody::Hardware, Custody::File]));
        let problem = wrong.talk_problem(None).unwrap();
        assert!(problem.contains("teams acme/app talk"), "{problem}");
        assert!(problem.contains("custody lists file"), "{problem}");
        assert_eq!(team_saying(None).talk_problem(None), None);
        assert_eq!(
            wrong.talk_problem(Some(&definition_saying(Some(vec![Custody::Hardware])))),
            None,
            "the definition's setting is read instead"
        );
    }
}
