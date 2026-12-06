//! Who may write to a team's agents, from the owner's app (docs/protocol.md, "Who may write, from the owner's client"):
//! the team's `units[].team.talk` in the org's definition, which the root key alone sets, asked of the root's node. It
//! holds the change for the owner's `agency root-sign` when its root key asks for presence, and also, whatever the key
//! asks, when the change lets browsers write (`talk_custody_needs_presence`): a browser, where a person may be signed
//! in, never widens who writes to agents. Taking browsers out is signed at once when the key asks no presence.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::owner_changes::{self, quoted, OwnerChange};
use agency_proto::root_change::RootAnswer;
use agency_proto::team_talk::{
    check_talk_custody, talk_custody_needs_presence, DEFAULT_TALK_CUSTODY,
};
use agency_proto::{Custody, Id, OrgDefinition};

/// What the owner asks for: `team` takes messages to its agents from devices of these custodies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TalkCustodyChange {
    pub team: Id,
    pub custody: Vec<Custody>,
}

/// The custodies `team` takes messages from in `body`: the definition's, or the default when it sets none.
fn taken(body: &OrgDefinition, team: &Id) -> Vec<Custody> {
    body.talk_custody(team)
        .unwrap_or_else(|| DEFAULT_TALK_CUSTODY.to_vec())
}

/// Sets who may write to `team`'s agents in `body`. The list is always written, `["hardware"]` too: a team whose
/// definition says nothing takes its node's own setting, which may let browsers write, so only a written list makes the
/// org's word the one read. A list the definition has already is a state the change cannot take.
pub(crate) fn apply(body: &mut OrgDefinition, team: &Id, custody: &[Custody]) -> Result<()> {
    crate::units::require_units(body)?;
    check_talk_custody(custody).map_err(Error::bad_request)?;
    if body.talk_custody(team).as_deref() == Some(custody) {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!(
                "team {team} already takes messages from {}",
                words_of(custody)
            ),
        ));
    }
    let at = body
        .units_mut()
        .iter()
        .position(|unit| &unit.id == team && unit.team.is_some())
        .ok_or_else(|| Error::not_found(format!("no team {team}")))?;
    let unit = body.units_mut()[at].clone();
    body.units_mut()[at] = unit.with_talk_custody(Some(custody.to_vec()));
    Ok(())
}

/// Whether the change must wait for `agency root-sign` whatever the root key asks: it lets browsers write.
pub(crate) fn needs_presence(current: &OrgDefinition, team: &Id, custody: &[Custody]) -> bool {
    talk_custody_needs_presence(&taken(current, team), custody)
}

/// Checks the owner's request, then holds it for `agency root-sign` or, when the root key signs without asking and the
/// change lets no more devices write, signs the version at once. A team the definition does not name, in an org written
/// in units, is not found; an org written with departments and teams has no place for the setting (409).
pub fn request(node: &Node, org: &Id, change: TalkCustodyChange) -> Result<RootAnswer> {
    check_talk_custody(&change.custody).map_err(Error::bad_request)?;
    let team = change.team.clone();
    let custody = change.custody.clone();
    let checks = |current: &OrgDefinition| {
        let is_named = current.teams().any(|one| one.id == team);
        if !is_named {
            return Err(Error::not_found(format!("no team {team} in org {org}")));
        }
        let mut trial = current.clone();
        apply(&mut trial, &team, &custody)
    };
    let held = OwnerChange::SetTalkCustody {
        by: node.account(),
        team: change.team,
        custody: change.custody,
    };
    owner_changes::request(node, org, held, checks)
}

/// The words of the change, for the desk and the presence prompt. `current` gives the team's label when there is a
/// definition to read; a label is text someone wrote, so it is quoted.
pub(crate) fn words(team: &Id, custody: &[Custody], current: Option<&OrgDefinition>) -> String {
    let named = current.and_then(|body| body.team(team));
    let label = quoted(&named.map_or_else(|| team.to_string(), |one| one.label));
    if custody.contains(&Custody::Browser) {
        format!("let browsers write to the agents of team {label}")
    } else {
        format!("let only the hardware write to the agents of team {label}")
    }
}

/// A list of custodies as a person reads it in a refusal: `hardware and browser`.
fn words_of(custody: &[Custody]) -> String {
    let names: Vec<&str> = custody
        .iter()
        .map(|one| match one {
            Custody::Hardware => "hardware",
            Custody::Browser => "browser",
            Custody::File => "file",
        })
        .collect();
    names.join(" and ")
}

#[cfg(test)]
mod tests;
