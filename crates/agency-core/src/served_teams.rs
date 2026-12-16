//! The teams a node serves, worked out from the org definitions it keeps and its own configuration (agency#4219).
//! The definition decides what a person decides: which teams run on this node (`units[].team.node`), their owner and
//! participants, and who may write to their agents. `config.json` gives only what is the machine's: the command that
//! runs a team (`runtime`, one for every team, or a team's own entry in `teams`) and where its delivery numbers come
//! from.
//!
//! `work_out` is a pure function of what is at hand, so the node works its teams out again at every read, and a new
//! version (pushed, pulled or signed here) is served from the moment it is kept, with no restart; a version that is
//! not kept (refused, held for the root's signature, being drafted) is never at hand. `from_store` gathers what is
//! at hand; `Applied` remembers the last answer, for the log to say which teams came and went.
//!
//! The rules, for each org:
//! - nothing is served without a kept definition that can be read, nor once it does not have this node's account;
//! - a team is served only while the definition places it on this node's origin (`home_node_origin` of the node's
//!   `url`, nothing looser), and a team a version of an agent's key added waits as `ADDED_BY_AN_AGENT` says; when
//!   the history back to a version no agent's key signed is not kept, only the teams `config.json` has an entry of its
//!   own for start, and the others wait for the history (`admitted`);
//! - a team the definition describes (it names its owner, `units[].team.owner`) is served with the definition's owner
//!   and participants, and the runtime of its own entry or else `runtime`; one it does not describe is served from the
//!   node's own entry, owner and participants included, as before the definition could name them;
//! - who may write to a team's agents is the definition's: its `talk`, or the default when it sets none, never the
//!   node's own (`HostedTeam::talk_custody`).
use crate::config::{HostedTeam, NodeConfig, RuntimeCommand};
use agency_proto::client::home_node_origin;
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::Id;
use std::collections::BTreeSet;
use std::sync::Mutex;

/// What the node keeps of one org's definition.
#[derive(Clone, Copy, Debug)]
pub enum Held<'a> {
    /// No definition of the org is kept here, or the one kept cannot be read: either way, whether the org has a team
    /// here is not known, and none of its teams is served.
    Absent,
    /// The kept current version, and the latest kept version that no agent's key signed (`decided_version`): `None`
    /// when the history that leads to one is not kept here.
    Read {
        current: &'a OrgDefinition,
        decided: Option<&'a OrgDefinition>,
    },
}

/// One org and what the node keeps of its definition.
#[derive(Clone, Copy, Debug)]
pub struct OrgAtHand<'a> {
    pub org: &'a Id,
    pub definition: Held<'a>,
}

/// What is this machine's own: its account, its entries for teams, the default runtime, and its origin
/// (`home_node_origin` of its `url`; `None` when the url is no origin, and then no team is placed here).
#[derive(Clone, Copy, Debug)]
pub struct Local<'a> {
    pub account: &'a Id,
    pub teams: &'a [HostedTeam],
    pub runtime: Option<&'a RuntimeCommand>,
    pub origin: Option<&'a str>,
}

impl<'a> Local<'a> {
    /// What `config` holds, with `origin` the one `home_node_origin` makes of its `url`.
    pub fn of(config: &'a NodeConfig, origin: Option<&'a str>) -> Self {
        Self {
            account: &config.account.id,
            teams: &config.teams,
            runtime: config.runtime.as_ref(),
            origin,
        }
    }

    fn entry(&self, org: &Id, team: &Id) -> Option<&'a HostedTeam> {
        self.teams
            .iter()
            .find(|one| &one.org == org && &one.team == team)
    }

    /// Whether `place` is this node: the same origin as `home_node_origin` writes one, and a place that is no origin
    /// is no node.
    pub fn is_here(&self, place: &str) -> bool {
        self.origin
            .is_some_and(|origin| home_node_origin(place).is_some_and(|place| place == origin))
    }
}

/// Whether a team that a version of an agent's key added to this node starts at once, or waits until a version that
/// no agent's key signed has the team (the owner's choice, agency#4219).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AddedByAnAgent {
    StartsAtOnce,
    WaitsForAPerson,
}

/// What this release does with a team a version of an agent's key added: it waits, so that a machine starts a runtime
/// for a team only once a person signed a version that has the team, as `agency team-add` once asked of it.
pub const ADDED_BY_AN_AGENT: AddedByAnAgent = AddedByAnAgent::WaitsForAPerson;

/// Whether `team`, which the current version places here, starts, or why it waits: `decided` is the latest kept
/// version no agent's key signed, `None` when the history back to it is not kept, and `is_listed` whether
/// `config.json` has an entry of its own for the team. Under `WaitsForAPerson`, a team that version has (placed
/// anywhere: a move among the org's teams) starts and one it lacks waits; when that version is not known, only a team
/// the machine's own entry names starts, since that entry is the decision of a person at the machine, and every other
/// team waits for the history.
pub fn admitted(
    team: &Id,
    decided: Option<&OrgDefinition>,
    is_listed: bool,
    rule: AddedByAnAgent,
) -> Result<(), Why> {
    match (rule, decided) {
        (AddedByAnAgent::StartsAtOnce, _) => Ok(()),
        (AddedByAnAgent::WaitsForAPerson, Some(decided)) if decided.team(team).is_some() => Ok(()),
        (AddedByAnAgent::WaitsForAPerson, Some(_)) => Err(Why::AddedByAnAgent),
        (AddedByAnAgent::WaitsForAPerson, None) if is_listed => Ok(()),
        (AddedByAnAgent::WaitsForAPerson, None) => Err(Why::HistoryNotKept),
    }
}

/// Why a team is not served.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Why {
    /// `config.json` has no command to run it: no `runtime`, and no entry of its own in `teams`.
    NoRuntime,
    /// The definition names no owner for it, and `config.json` has no entry for it either.
    NoOwner,
    /// A version of an agent's key added it, and no version a person signed has it yet (`ADDED_BY_AN_AGENT`).
    AddedByAnAgent,
    /// The node does not keep, or cannot read, a version on the way back to the latest one no agent's key signed, so
    /// whether a person decided the team is not known, and `config.json` has no entry of its own for it.
    HistoryNotKept,
}

/// A team the definition places on this node that is not served, and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unserved {
    pub org: Id,
    pub team: Id,
    pub why: Why,
}

impl Unserved {
    /// What `agency status` and the log say of it.
    pub fn line(&self) -> String {
        let at = format!("team {}/{}", self.org, self.team);
        let why = match self.why {
            Why::NoRuntime => "config.json has no runtime to run it (set runtime, or the team's own entry in teams)",
            Why::NoOwner => "the org's definition names no owner for it (agency team-parties), and config.json has no entry for it",
            Why::AddedByAnAgent => "an agent's key placed it, and it starts once a version the root signs has it",
            Why::HistoryNotKept => "this node does not keep the org's versions back to one a person signed (agency audit names the one missing), so whether a person placed it is not known; it starts once a version the root signs has it, or once config.json has an entry of its own for it",
        };
        format!("{at} is placed on this node and is not served: {why}")
    }
}

/// The teams to serve, in the order of each definition, and the teams placed here that are not served.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Served {
    pub teams: Vec<HostedTeam>,
    pub unserved: Vec<Unserved>,
}

/// The teams to serve, from the orgs at hand and what is this machine's (the rules are in the module's words), with
/// `rule` for the teams an agent's key added. Each org is read once, in the order given.
pub fn work_out(orgs: &[OrgAtHand<'_>], local: &Local<'_>, rule: AddedByAnAgent) -> Served {
    let mut seen = BTreeSet::new();
    let mut served = Served::default();
    for at_hand in orgs.iter().filter(|one| seen.insert(one.org)) {
        let Held::Read { current, decided } = at_hand.definition else {
            continue;
        };
        if &current.org != at_hand.org || current.member(local.account).is_none() {
            continue;
        }
        for place in current.teams().filter(|place| local.is_here(&place.node)) {
            match placed_here(current, decided, &place.id, local, rule) {
                Ok(team) => served.teams.push(team),
                Err(why) => served.unserved.push(Unserved {
                    org: current.org.clone(),
                    team: place.id.clone(),
                    why,
                }),
            }
        }
    }
    served
}

/// A team the current version places here: the team to serve, or why it is not served.
fn placed_here(
    current: &OrgDefinition,
    decided: Option<&OrgDefinition>,
    team: &Id,
    local: &Local<'_>,
    rule: AddedByAnAgent,
) -> Result<HostedTeam, Why> {
    let org = &current.org;
    let entry = local.entry(org, team);
    admitted(team, decided, entry.is_some(), rule)?;
    let Some(parties) = current.team_parties(team) else {
        return entry
            .map(|entry| entry.clone().as_defined(Some(current)))
            .ok_or(Why::NoOwner);
    };
    let runtime = match (entry, local.runtime) {
        (Some(entry), _) => entry.runtime.clone(),
        (None, Some(runtime)) => runtime.for_team(org, team),
        (None, None) => return Err(Why::NoRuntime),
    };
    let start = HostedTeam::new(org.clone(), team.clone(), parties.owner.clone(), runtime);
    let with_delivery = match entry {
        Some(entry) => start.with_delivery_of(entry),
        None => start,
    };
    Ok(with_delivery.as_defined(Some(current)))
}

/// Whether `doc` was signed by an agent's key: it names a unit beside its signature and its signer is an agent of
/// `before`, the version before it, which is where a delegated version's signer is read from.
pub fn is_agent_signed(doc: &SignedOrg, before: &OrgDefinition) -> bool {
    doc.unit.is_some() && before.agents().iter().any(|agent| agent.id == doc.signer)
}

/// The latest kept version, from `current` back, that no agent's key signed: `current` itself when it is one. `None`
/// when a version on the way back is not kept, or cannot be read, so that nothing is taken as decided by a person
/// that was not seen to be.
pub fn decided_version(store: &dyn crate::ports::Store, current: &SignedOrg) -> Option<SignedOrg> {
    let mut at = current.clone();
    loop {
        if at.unit.is_none() || at.body.version <= 1 {
            return Some(at);
        }
        let before = store
            .load_org_version(&at.body.org, at.body.version - 1)
            .ok()??;
        if !is_agent_signed(&at, &before.body) {
            return Some(at);
        }
        at = before;
    }
}

/// `work_out` over `orgs`, with their definitions as `store` keeps them now, and `decided` for the latest version of
/// each that no agent's key signed (`decided_version`, which a node keeps for each current version): what
/// `Node::served_teams` and a process that has no node yet (the release log of `agency serve`) read alike.
pub fn from_store(
    store: &dyn crate::ports::Store,
    orgs: &[Id],
    local: &Local<'_>,
    decided: &dyn Fn(&SignedOrg) -> Option<std::sync::Arc<SignedOrg>>,
) -> Served {
    let kept: Vec<_> = orgs
        .iter()
        .map(|org| {
            let doc = store.load_org_shared(org);
            let decided = match &doc {
                Ok(Some(doc)) => decided(doc),
                _ => None,
            };
            (org, doc, decided)
        })
        .collect();
    let at_hand: Vec<OrgAtHand<'_>> = kept
        .iter()
        .map(|(org, doc, decided)| OrgAtHand {
            org,
            definition: match doc {
                Err(_) | Ok(None) => Held::Absent,
                Ok(Some(doc)) => Held::Read {
                    current: &doc.body,
                    decided: decided.as_ref().map(|one| &one.body),
                },
            },
        })
        .collect();
    work_out(&at_hand, local, ADDED_BY_AN_AGENT)
}

/// The orgs whose teams a node with `config` may serve: those of its own entries, then those it trusts (the orgs whose
/// definition it may keep), each once.
pub fn orgs_of(config: &NodeConfig) -> Vec<Id> {
    let entries = config.teams.iter().map(|one| one.org.clone());
    let trusted = config.trusted.iter().map(|one| one.org.clone());
    let mut seen = BTreeSet::new();
    entries
        .chain(trusted)
        .filter(|org| seen.insert(org.clone()))
        .collect()
}

/// The last teams the node worked out, so that a pass says which teams it started and stopped serving and whose
/// settings changed, and which teams placed here are not served, once each. In memory only: after a start, every team
/// served is new once.
#[derive(Debug, Default)]
pub struct Applied(Mutex<AppliedState>);

#[derive(Debug, Default)]
struct AppliedState {
    teams: Option<Vec<HostedTeam>>,
    unserved: Vec<Unserved>,
}

impl Applied {
    /// Keeps `now` as the teams served, and answers the lines that say what changed since the last pass: each team now
    /// served that was not, each that was and is not, each whose owner, participants, runtime or delivery changed, and
    /// each team placed here that is not served and was not said so with the same reason in the last pass.
    pub fn apply(&self, now: &Served) -> Vec<String> {
        let mut kept = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let before = kept.teams.replace(now.teams.clone()).unwrap_or_default();
        let newly_unserved: Vec<String> = now
            .unserved
            .iter()
            .filter(|one| !kept.unserved.contains(one))
            .map(Unserved::line)
            .collect();
        kept.unserved = now.unserved.clone();
        changes(&before, &now.teams)
            .into_iter()
            .chain(newly_unserved)
            .collect()
    }
}

/// What changed between two answers of `work_out`, as the log says it.
pub fn changes(before: &[HostedTeam], now: &[HostedTeam]) -> Vec<String> {
    let find = |teams: &[HostedTeam], one: &HostedTeam| {
        teams
            .iter()
            .find(|other| other.org == one.org && other.team == one.team)
            .cloned()
    };
    let started = now.iter().filter_map(|one| match find(before, one) {
        None => Some(format!(
            "team {}/{} is served on this node",
            one.org, one.team
        )),
        Some(was) if &was != one => Some(format!(
            "team {}/{} is served with the settings of the org's definition it holds now",
            one.org, one.team
        )),
        Some(_) => None,
    });
    let stopped = before
        .iter()
        .filter(|one| find(now, one).is_none())
        .map(|one| {
            format!(
                "team {}/{} is no longer served on this node",
                one.org, one.team
            )
        });
    started.chain(stopped).collect()
}

#[cfg(test)]
mod tests;
