//! Agent keys (agency#1167, step 2): the node owner grants an Ed25519 key to one participant of one team this node
//! runs, so that the agent which holds the key's private half can use that participant's own tools from any machine.
//! The grants stay on this node (`agent-keys.json`) and are in no org definition. A grant expires after the days its
//! owner gave it (90 by default, 365 at most), can be revoked at once, and is kept until it would have expired, so
//! that the log can still name it; it is pruned at the next change of the grants after that. A revoked grant is never
//! pruned, so that its key is never granted again; past its expiry it keeps no address.
//!
//! A grant names no member and no account: it holds for whoever has the key file, for as long as it lasts. The node
//! keeps only the public key.
use crate::config::NodeConfig;
use crate::error::{Error, ErrorKind, Result};
use crate::ports::{AgentKeyStore, ConfigStore, OrgStore};
use agency_proto::agent_tools::check_name;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::runtime::RESERVED_NAMES;
use agency_proto::{Id, OrgDefinition, PublicKey};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// How long a grant lasts when its owner names no number of days.
pub const DEFAULT_DAYS: u32 = 90;
/// The longest a grant lasts.
pub const MAX_DAYS: u32 = 365;
/// The fewest hex characters of a fingerprint that name a grant to revoke.
pub const MIN_PREFIX: usize = 8;

/// One key granted to one participant of one team this node runs.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentKeyGrant {
    pub org: Id,
    pub team: Id,
    pub participant: String,
    pub public_key: PublicKey,
    pub added_at: String,
    pub expires_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_at: Option<String>,
    /// When the key last made a call that the node let through.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_used_at: Option<String>,
    /// The address that call came from (the peer's, or the tunnel's `CF-Connecting-IP` when the peer is on this machine), so that a key used from
    /// somewhere unexpected is something the owner can see.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_caller: Option<String>,
    /// The addresses and networks the grant takes calls from (`agency agent-key add --from`), as `CallerRange` writes them; none: from anywhere.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub callers: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GrantState {
    Active,
    Revoked,
    Expired,
}

impl GrantState {
    pub fn word(self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Revoked => "revoked",
            Self::Expired => "expired",
        }
    }
}

impl AgentKeyGrant {
    /// The key's fingerprint, as the protocol writes every key's (32 hex characters).
    pub fn fingerprint(&self) -> String {
        self.public_key.fingerprint()
    }

    /// Revoked first: a revoked grant says so for good, whether or not it has expired too. A time that does
    /// not parse counts as passed.
    pub fn state(&self, now: OffsetDateTime) -> GrantState {
        if self.revoked_at.is_some() {
            GrantState::Revoked
        } else if has_passed(&self.expires_at, now) {
            GrantState::Expired
        } else {
            GrantState::Active
        }
    }
}

fn has_passed(at: &str, now: OffsetDateTime) -> bool {
    clock::parse(at).is_none_or(|at| at <= now)
}

/// What the owner asks for with `agency agent-key add`.
#[derive(Clone, Debug)]
pub struct NewGrant {
    pub org: Id,
    pub team: Id,
    pub participant: String,
    pub public_key: PublicKey,
    pub days: u32,
    /// The addresses and networks the grant takes calls from; empty for anywhere.
    pub callers: Vec<String>,
}

/// The fingerprints of the keys a grant holds at `now`: neither revoked nor expired.
pub fn holding(grants: &[AgentKeyGrant], now: OffsetDateTime) -> BTreeSet<String> {
    grants
        .iter()
        .filter(|grant| grant.state(now) == GrantState::Active)
        .map(|grant| grant.public_key.fingerprint())
        .collect()
}

/// The grants still kept at `now`: those that have not reached their expiry, and every revoked one. A revoked grant
/// past its expiry keeps no time or address of its last use.
pub fn kept(grants: &[AgentKeyGrant], now: OffsetDateTime) -> Vec<AgentKeyGrant> {
    grants
        .iter()
        .filter_map(|grant| match has_passed(&grant.expires_at, now) {
            false => Some(grant.clone()),
            true if grant.revoked_at.is_some() => Some(AgentKeyGrant {
                last_used_at: None,
                last_caller: None,
                ..grant.clone()
            }),
            true => None,
        })
        .collect()
}

/// The grants with `new` added, and the grant made: refused for a team this node does not run, a name no agent has
/// (a name the team's `people` maps to anything but an agent of `definition`, the org's definition this node holds,
/// or any mapped name when it holds none: see `may_act_as`), a key that is not Ed25519, a number of days out of 1 to `MAX_DAYS`, an address it would accept calls from that does
/// not parse or more than `MAX_CALLERS` of them, a key the grants still hold, and a key that was ever revoked. A key
/// whose grant expired without a revoke may be granted again.
pub fn add(
    config: &NodeConfig,
    definition: Option<&OrgDefinition>,
    grants: &[AgentKeyGrant],
    new: NewGrant,
    now: OffsetDateTime,
) -> Result<(Vec<AgentKeyGrant>, AgentKeyGrant)> {
    let hosted = config
        .hosted(&new.org, &new.team)
        .cloned()
        .map(|hosted| hosted.as_defined(definition));
    let Some(hosted) = &hosted else {
        return Err(Error::not_found(format!(
            "this node runs no team {}/{}",
            new.org, new.team
        )));
    };
    if !may_act_as(definition, hosted, &new.participant) {
        return Err(Error::bad_request(format!(
            "{} is a name of {}/{} that its `people` map to a member of the org, to an id the org does not have, or to an id this node cannot say is an agent: a key never acts as a member",
            new.participant, new.org, new.team
        )));
    }
    check_name("the agent's name", &new.participant).map_err(Error::bad_request)?;
    if RESERVED_NAMES.contains(&new.participant.as_str()) {
        return Err(Error::bad_request(format!(
            "{} is a name the team's runtime keeps for itself, not an agent",
            new.participant
        )));
    }
    if !new.public_key.is_ed25519() {
        return Err(Error::bad_request("an agent key is an Ed25519 key"));
    }
    if !(1..=MAX_DAYS).contains(&new.days) {
        return Err(Error::bad_request(format!(
            "a grant lasts 1 to {MAX_DAYS} days"
        )));
    }
    let callers = callers::normalized(&new.callers)?;
    let kept = kept(grants, now);
    if let Some(revoked) = kept
        .iter()
        .find(|grant| grant.public_key == new.public_key && grant.revoked_at.is_some())
    {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!(
                "the key {} was revoked, from {} of {}/{}; a revoked key is never granted again: make a new key",
                revoked.fingerprint(),
                revoked.participant,
                revoked.org,
                revoked.team
            ),
        ));
    }
    if let Some(held) = kept.iter().find(|grant| grant.public_key == new.public_key) {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!(
                "the key {} is granted already, to {} of {}/{} ({}); make a new key for another grant",
                held.fingerprint(),
                held.participant,
                held.org,
                held.team,
                held.state(now).word()
            ),
        ));
    }
    let grant = AgentKeyGrant {
        org: new.org,
        team: new.team,
        participant: new.participant,
        public_key: new.public_key,
        added_at: clock::format(now),
        expires_at: clock::format(now + Duration::days(i64::from(new.days))),
        revoked_at: None,
        last_used_at: None,
        last_caller: None,
        callers,
    };
    let grants = kept.into_iter().chain([grant.clone()]).collect();
    Ok((grants, grant))
}

/// The one grant whose fingerprint starts with `prefix` (at least `MIN_PREFIX` hex characters, any case): refused when
/// none does or when more than one does.
pub fn find<'a>(grants: &'a [AgentKeyGrant], prefix: &str) -> Result<&'a AgentKeyGrant> {
    let prefix = prefix.to_ascii_lowercase();
    if prefix.len() < MIN_PREFIX || !prefix.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(Error::bad_request(format!(
            "name a grant by its fingerprint, or by its first {MIN_PREFIX} hex characters or more"
        )));
    }
    let mut matching = grants
        .iter()
        .filter(|grant| grant.fingerprint().starts_with(&prefix));
    match (matching.next(), matching.next()) {
        (Some(grant), None) => Ok(grant),
        (None, _) => Err(Error::not_found(format!(
            "no grant has a fingerprint that starts with {prefix}"
        ))),
        (Some(_), Some(_)) => Err(Error::bad_request(format!(
            "more than one grant has a fingerprint that starts with {prefix}; give more of it"
        ))),
    }
}

/// The grants with the one `prefix` names revoked at `now`, and that grant. A grant revoked already stays as it was.
pub fn revoke(
    grants: &[AgentKeyGrant],
    prefix: &str,
    now: OffsetDateTime,
) -> Result<(Vec<AgentKeyGrant>, AgentKeyGrant)> {
    let kept = kept(grants, now);
    let named = find(&kept, prefix)?.public_key.clone();
    let grants: Vec<AgentKeyGrant> = kept
        .into_iter()
        .map(|grant| match grant.revoked_at {
            None if grant.public_key == named => AgentKeyGrant {
                revoked_at: Some(clock::format(now)),
                ..grant
            },
            _ => grant,
        })
        .collect();
    let revoked = grants
        .iter()
        .find(|grant| grant.public_key == named)
        .cloned()
        .expect("the grant named is kept");
    Ok((grants, revoked))
}

/// `agency agent-key add`: the grant made, written under the grants' lock.
pub fn add_grant(
    store: &(impl ConfigStore + AgentKeyStore + OrgStore),
    new: NewGrant,
    now: OffsetDateTime,
) -> Result<AgentKeyGrant> {
    let config = store.load_config()?;
    let _lock = store.lock_agent_keys(true)?;
    let definition = store.load_org(&new.org)?;
    let (grants, grant) = add(
        &config,
        definition.as_ref().map(|signed| &signed.body),
        &store.agent_keys()?,
        new,
        now,
    )?;
    store.save_agent_keys(&grants)?;
    Ok(grant)
}

/// What `revoke_grant` did: the grant it revoked, and why the requests the key filed could not be marked revoked, when
/// they could not.
#[derive(Debug)]
pub struct Revoked {
    pub grant: AgentKeyGrant,
    pub unmarked: Option<Error>,
}

/// `agency agent-key revoke`: the grant revoked, written under the grants' lock, then the requests the key filed
/// marked revoked. The revoke never waits on that record: when it cannot be read or written, the grant is revoked all
/// the same, its requests keep the mark `agent-key`, and `unmarked` says why.
pub fn revoke_grant(
    store: &impl AgentKeyStore,
    prefix: &str,
    now: OffsetDateTime,
) -> Result<Revoked> {
    let _lock = store.lock_agent_keys(true)?;
    let (grants, grant) = revoke(&store.agent_keys()?, prefix, now)?;
    store.save_agent_keys(&grants)?;
    let fingerprint = grant.public_key.fingerprint();
    let marked = store
        .agent_asks()
        .and_then(|kept| store.save_agent_asks(&asks::revoked(kept, &fingerprint, now)));
    Ok(Revoked {
        grant,
        unmarked: marked.err(),
    })
}

mod acting;
mod admission;
mod asks;
mod callers;
mod calls;
mod removed;
pub use acting::may_act_as;
pub use admission::{admit, Call, CallAuth};
pub use asks::{marked, note_ask, AgentAsk, Filed};
pub use callers::{accepts, CallerRange, MAX_CALLERS};
pub use calls::{AgentCalls, AHEAD_SECONDS, CALLS_A_MINUTE, SIGNATURES_A_KEY};
pub use removed::{mapping_here, mapping_of, Mapping};

#[cfg(test)]
mod revoked_properties;
#[cfg(test)]
mod tests;
