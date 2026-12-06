//! Which devices may write to a team's agents (agency#2736): `units[].team.talk.custody` of a definition written in
//! units. The root key alone sets it, so the team's node and the team's harness read one setting that each can check
//! against the org's root key, and a change takes effect at the next read of the definition, with no restart.
use crate::ids::Id;
use crate::org::{Custody, OrgDefinition};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How a team takes messages to its agents (docs/protocol.md, "Who may write to a team's agents").
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct TeamTalk {
    /// The key custodies a writing device may have: `["hardware"]`, or `["hardware", "browser"]`.
    pub custody: Vec<Custody>,
}

/// The custodies a device may have to write to a team's agents when the definition says nothing: the hardware only.
pub const DEFAULT_TALK_CUSTODY: [Custody; 1] = [Custody::Hardware];

/// Whether `custody` is a list a team may take messages from. A key the hardware keeps always writes, since the
/// owner's phone must never be shut out by a setting; a key in a file never writes, since any process of the OS user
/// that holds it can sign with it; and each custody is written once, in rank order, so one setting has one form.
pub fn check_talk_custody(custody: &[Custody]) -> Result<(), String> {
    match custody {
        [Custody::Hardware] | [Custody::Hardware, Custody::Browser] => Ok(()),
        _ if custody.contains(&Custody::File) => {
            Err("talk custody lists file (a key in a file never writes to an agent)".into())
        }
        _ => Err(
            "talk custody is [\"hardware\"] or [\"hardware\", \"browser\"], each once, in that order".into(),
        ),
    }
}

/// Whether a change of a team's talk custody from `before` to `after` must wait for the owner's presence: when it lets
/// browsers write and the team did not let them. A browser key can then never widen who writes to agents, whatever
/// key the root's node holds; taking browsers out narrows it and needs nothing more than the change itself.
pub fn talk_custody_needs_presence(before: &[Custody], after: &[Custody]) -> bool {
    after.contains(&Custody::Browser) && !before.contains(&Custody::Browser)
}

impl OrgDefinition {
    /// The custodies `team` takes messages to its agents from, as the definition sets them: `None` when it sets none
    /// (a team with no `talk`, a definition written with departments and teams, which has no place for it, or a team
    /// the org does not have), and the reader then takes its own default.
    pub fn talk_custody(&self, team: &Id) -> Option<Vec<Custody>> {
        self.units
            .iter()
            .find(|unit| &unit.id == team)?
            .team
            .as_ref()?
            .talk
            .as_ref()
            .map(|talk| talk.custody.clone())
    }
}

#[cfg(test)]
mod tests;
