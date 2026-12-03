//! Whether a call with an agent key is let through to the agent's tools (docs/protocol.md, "Agent keys"). The checks
//! run in this order, and each runs before any work of the runtime or any write:
//! 1. the key and the time parse;
//! 2. the key has a grant that is neither revoked nor expired, read from the store at each call (so a revoke by the
//!    CLI reaches the running node at the next call), and the signature checks out for the method, the exact
//!    target, the body, the time and the audience, which is this node's own id;
//! 3. the time is at most `SKEW_SECONDS` old and at most `AHEAD_SECONDS` ahead of the node's clock, and at least
//!    `AHEAD_SECONDS` after the node started;
//! 4. the path's org, team and agent are the grant's;
//! 5. the key made fewer than `CALLS_A_MINUTE` calls in the last minute (429), and the signature was not taken
//!    before. A call refused for the rate is not taken, so it may be sent again.
//!
//! A call that fails any of them but the rate gets the answer an unauthenticated federation request gets (404, `unseen`); the
//! node's log names the key by its fingerprint, never the key or the signature. Then the tools check that the agent is
//! an agent of the team (404).
use super::calls::{Taken, AHEAD_SECONDS, CALLS_A_MINUTE};
use super::{AgentKeyGrant, GrantState};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::read_auth::SKEW_SECONDS;
use crate::unseen;
use agency_proto::agent_call::AgentCall;
use agency_proto::client::node_id;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::{Id, PublicKey};

/// The headers of a call as they came, each empty when it is missing.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CallAuth {
    pub key: String,
    pub date: String,
    pub audience: String,
    pub signature: String,
}

/// The call itself: what was sent, and what its path names.
#[derive(Clone, Copy, Debug)]
pub struct Call<'a> {
    pub method: &'a str,
    /// The request target as it came, before any decoding: the path and the query.
    pub target: &'a str,
    pub body: &'a [u8],
    pub org: &'a Id,
    pub team: &'a Id,
    pub name: &'a str,
    /// The address the call came from: the peer's, or the tunnel's `CF-Connecting-IP` when the peer is on this machine.
    pub caller: Option<&'a str>,
}

/// How often a grant's last use is written while the same caller keeps calling.
const STAMP_SECONDS: i64 = 60;

/// The grant a call is made under, once every check passed.
pub fn admit(node: &Node, auth: &CallAuth, call: &Call) -> Result<AgentKeyGrant> {
    let (key, signed_at) = well_formed(auth)?;
    let fingerprint = key.fingerprint();
    let now = node.now();
    let grants = node.store().agent_keys()?;
    let grant = grants
        .iter()
        .find(|grant| grant.public_key == key && grant.state(now) == GrantState::Active);
    let signed = AgentCall::new(
        call.method,
        call.target,
        call.body,
        &auth.date,
        &auth.audience,
    );
    // Spent whether or not a grant holds the key, so that the answer takes as long either way.
    let is_signed = signed.is_signed_by(
        grant.map_or(unseen_key(), |grant| &grant.public_key),
        &auth.signature,
    );
    let Some(grant) = grant else {
        return Err(unseen::refused(format!(
            "an agent call with the key {fingerprint}, which no grant here holds now"
        )));
    };
    let own_id = node_id(&node.config().url);
    if !is_signed || own_id.as_deref() != Some(auth.audience.as_str()) {
        return Err(unseen::refused(format!(
            "an agent call with the key {fingerprint} whose signature is not one for this call to this node"
        )));
    }
    let calls = node.agent_calls();
    if !super::calls::is_in_time(signed_at, now) || !calls.is_since_start(signed_at) {
        return Err(unseen::refused_member(format!(
            "an agent call with the key {fingerprint} signed at {}, more than {SKEW_SECONDS} seconds before or {AHEAD_SECONDS} seconds after this node's clock, or less than {AHEAD_SECONDS} seconds after this node started; check the clocks",
            auth.date
        )));
    }
    if (&grant.org, &grant.team, grant.participant.as_str()) != (call.org, call.team, call.name) {
        return Err(unseen::refused_member(format!(
            "an agent call with the key {fingerprint}, granted to {} of {}/{}, for {} of {}/{}",
            grant.participant, grant.org, grant.team, call.name, call.org, call.team
        )));
    }
    match calls.take(&fingerprint, &auth.signature, signed_at, now) {
        Taken::Once => {}
        Taken::Copy => {
            return Err(unseen::refused(format!(
                "a copy of an agent call with the key {fingerprint} that was already taken"
            )))
        }
        Taken::TooMany(seconds) => {
            return Err(Error::new(
                ErrorKind::TooMany,
                format!("an agent key makes at most {CALLS_A_MINUTE} calls a minute; call again in {seconds} seconds"),
            )
            .retry_after(seconds))
        }
        Taken::Full(seconds) => {
            return Err(Error::new(
                ErrorKind::TooMany,
                format!("this node holds as many agent calls as it keeps for now; call again in {seconds} seconds"),
            )
            .retry_after(seconds))
        }
    }
    stamp(node, &key, call.caller, now);
    Ok(grant.clone())
}

/// The key and the signed time, once both parse. What else is malformed fails the signature or the audience.
fn well_formed(auth: &CallAuth) -> Result<(PublicKey, OffsetDateTime)> {
    let key = PublicKey::try_from(auth.key.clone())
        .map_err(|_| unseen::refused("an agent call without a well-formed key"))?;
    let signed_at = clock::parse(&auth.date)
        .ok_or_else(|| unseen::refused("an agent call without a well-formed time"))?;
    Ok((key, signed_at))
}

/// A key no grant holds, for the check spent on a call whose key is not granted.
fn unseen_key() -> &'static PublicKey {
    unseen::stand_in_key()
}

/// Writes when `key` was last used and by whom, at most once a minute while the caller stays the same. A grants file
/// that another writer holds is left as it is: the next call writes it.
fn stamp(node: &Node, key: &PublicKey, caller: Option<&str>, now: OffsetDateTime) {
    let store = node.store();
    let Ok(Some(_lock)) = store.lock_agent_keys(false) else {
        return;
    };
    let Ok(grants) = store.agent_keys() else {
        return;
    };
    let is_due = |grant: &AgentKeyGrant| {
        grant.last_caller.as_deref() != caller
            || grant
                .last_used_at
                .as_deref()
                .and_then(clock::parse)
                .is_none_or(|at| now - at >= Duration::seconds(STAMP_SECONDS))
    };
    if !grants
        .iter()
        .any(|grant| &grant.public_key == key && is_due(grant))
    {
        return;
    }
    let stamped: Vec<AgentKeyGrant> = grants
        .into_iter()
        .map(|grant| match &grant.public_key == key {
            true => AgentKeyGrant {
                last_used_at: Some(clock::format(now)),
                last_caller: caller.map(str::to_owned),
                ..grant
            },
            false => grant,
        })
        .collect();
    if let Err(error) = store.save_agent_keys(&stamped) {
        node.journal().warn(
            "agent-keys",
            &format!("agent-keys.json: the last use of a key could not be written ({error})"),
        );
    }
}
