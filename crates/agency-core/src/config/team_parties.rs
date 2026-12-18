//! A hosted team's owner and participants as the node reads them (docs/protocol.md, "A team's owner and
//! participants"): from the org's definition when it names the team's owner (`units[].team.owner` and
//! `participants`, the root's alone), and from this node's own `teams[].owner` and `teams[].people` only while it
//! does not. Editing `config.json` then changes nothing of a team the definition describes.
use super::HostedTeam;
use agency_proto::org::OrgDefinition;
use std::collections::BTreeMap;

impl HostedTeam {
    /// The same team, with the owner and the participants the org's definition names for it, in place of this node's
    /// own. A team the definition does not describe (it names no owner for it, is written with departments and teams,
    /// or is not at hand: `None`) keeps this node's own.
    pub fn as_defined(self, definition: Option<&OrgDefinition>) -> Self {
        let Some(parties) = definition.and_then(|body| body.team_parties(&self.team)) else {
            return self;
        };
        let people = parties
            .participants
            .iter()
            .map(|(name, id)| (name.to_string(), id.clone()))
            .collect();
        Self {
            owner: parties.owner.clone(),
            people,
            ..self
        }
    }

    /// Whether the org's definition describes this team, so that its owner and participants are read from it alone.
    pub fn is_described(&self, definition: Option<&OrgDefinition>) -> bool {
        definition.is_some_and(|body| body.team_parties(&self.team).is_some())
    }

    /// What `agency status` says of where the team's owner and participants are read from: this node's own while the
    /// definition does not describe the team, or, when it does, this node's own entries that differ from it and are
    /// not read. `None` when the definition describes the team and this node's entries say the same.
    pub fn parties_line(&self, definition: Option<&OrgDefinition>) -> Option<String> {
        let at = format!("teams {}/{}", self.org, self.team);
        let Some(parties) = definition.and_then(|body| body.team_parties(&self.team)) else {
            return Some(format!(
                "Its owner and participants are read from {at} in config.json: the org's definition does not name them yet"
            ));
        };
        let defined = self.clone().as_defined(definition);
        let is_same = defined.owner == self.owner && defined.people == self.people;
        (!is_same).then(|| {
            format!(
                "{at} owner and people in config.json are not read: the org's definition names the owner {} and the participants {}",
                parties.owner,
                participant_words(&defined.people)
            )
        })
    }
}

/// Participants as `name=id`, in the order of their names, or `none`.
fn participant_words(people: &BTreeMap<String, agency_proto::Id>) -> String {
    if people.is_empty() {
        return "none".to_owned();
    }
    let named: Vec<String> = people
        .iter()
        .map(|(name, id)| format!("{name}={id}"))
        .collect();
    named.join(", ")
}

#[cfg(test)]
mod tests;
