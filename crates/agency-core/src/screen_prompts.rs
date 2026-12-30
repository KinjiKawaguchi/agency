//! The root key's presence prompts that a node puts on its own screen because the owner asked in an app: for a claim's
//! confirmation (`claim_presence`) and for an approved draft of the org (`draft_presence`). They share these limits: one
//! prompt on the screen at a time, at most `MOST_PROMPTS_PER_MINUTE` in a minute, and none for an org for
//! `PROMPT_PAUSE_MINUTES` after one of its prompts was refused or ran out of time.

use crate::node::Node;
use crate::orgs::is_root;
use crate::pending_root;
use crate::ports::AllowedSigner;
use agency_proto::clock::{Duration, OffsetDateTime};
use agency_proto::org::SignedOrg;
use agency_proto::{Id, PublicKey};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// The most prompts a node puts on its screen in one minute.
pub const MOST_PROMPTS_PER_MINUTE: usize = 3;

/// How long after a prompt that was refused, or ran out of time, nothing of the same org is asked about.
pub const PROMPT_PAUSE_MINUTES: i64 = 10;

/// The node's prompts. In memory only, so a restarted node may ask again once the owner asks again. The prompt that is up
/// is known by what it is about: a held change's handle, or a draft approval's one-time id.
#[derive(Default)]
pub(crate) struct Prompts {
    up: Option<String>,
    shown: Vec<OffsetDateTime>,
    refused: HashMap<Id, OffsetDateTime>,
}

impl Prompts {
    pub(crate) fn is_up(&self) -> bool {
        self.up.is_some()
    }

    pub(crate) fn is_up_for(&self, about: &str) -> bool {
        self.up.as_deref() == Some(about)
    }

    /// When a prompt for `org` may go up again, or `None` when the count and the pause allow one now.
    pub(crate) fn next_at(&self, org: &Id, now: OffsetDateTime) -> Option<OffsetDateTime> {
        let after_pause = self
            .refused
            .get(org)
            .map(|at| *at + Duration::minutes(PROMPT_PAUSE_MINUTES));
        // The one that must leave the last minute before another may go up.
        let after_count = self
            .shown
            .iter()
            .rev()
            .nth(MOST_PROMPTS_PER_MINUTE - 1)
            .map(|at| *at + Duration::minutes(1));
        after_pause.max(after_count).filter(|at| *at > now)
    }

    pub(crate) fn may_show(&self, org: &Id, now: OffsetDateTime) -> bool {
        !self.is_up() && self.next_at(org, now).is_none()
    }

    /// Whether the prompt about `about` of `org` goes up now; it is up until `close`.
    fn show(&mut self, about: &str, org: &Id, now: OffsetDateTime) -> bool {
        if !self.may_show(org, now) {
            return false;
        }
        self.shown.retain(|at| now - *at < Duration::minutes(1));
        self.shown.push(now);
        self.up = Some(about.to_owned());
        true
    }

    fn close(&mut self, org: &Id, refused_at: Option<OffsetDateTime>) {
        self.up = None;
        if let Some(at) = refused_at {
            self.refused
                .retain(|_, before| at - *before < Duration::minutes(PROMPT_PAUSE_MINUTES));
            self.refused.insert(org.clone(), at);
        }
    }
}

pub(crate) fn locked(prompts: &Mutex<Prompts>) -> MutexGuard<'_, Prompts> {
    prompts
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A prompt that is up, for the one thing it names. Dropped before the owner allowed it, it counts as refused.
pub struct Prompt {
    prompts: Arc<Mutex<Prompts>>,
    org: Id,
    about: String,
    key: PublicKey,
    version: u64,
    purpose: String,
    refused_at: Option<OffsetDateTime>,
}

impl Drop for Prompt {
    fn drop(&mut self) {
        locked(&self.prompts).close(&self.org, self.refused_at);
    }
}

impl Prompt {
    pub(crate) fn org(&self) -> &Id {
        &self.org
    }

    pub(crate) fn about(&self) -> &str {
        &self.about
    }

    /// The root key the owner is asked for.
    pub(crate) fn key(&self) -> &PublicKey {
        &self.key
    }

    pub(crate) fn matches(&self, version: u64, purpose: &str) -> bool {
        self.version == version && self.purpose == purpose
    }

    /// Takes the prompt back before the owner was asked: it pauses nothing.
    pub(crate) fn take_back(mut self) {
        self.refused_at = None;
    }
}

/// Whether this node can ask on its screen for a version of `current`'s org.
pub(crate) fn can_ask(node: &Node, current: &SignedOrg) -> bool {
    is_root(node, current)
        && pending_root::must_hold(node, current)
        && node.root_keys().prompts_on_screen()
}

/// Puts up the prompt that says `purpose`, about `about`, or `None` when none may go up now.
pub(crate) fn raise(
    node: &Node,
    current: &SignedOrg,
    about: &str,
    purpose: String,
) -> Option<Prompt> {
    let org = &current.body.org;
    let now = node.now();
    if !locked(node.screen_prompts()).show(about, org, now) {
        return None;
    }
    Some(Prompt {
        prompts: Arc::clone(node.screen_prompts()),
        org: org.clone(),
        about: about.to_owned(),
        key: current.body.root.public_key.clone(),
        version: current.body.version,
        purpose,
        refused_at: Some(now),
    })
}

/// Waits for the owner at the prompt. It blocks, and holds no lock of the node's.
pub fn answer(node: &Node, prompt: &mut Prompt) -> std::result::Result<AllowedSigner, String> {
    let answer = node
        .root_keys()
        .ask(&prompt.org, &prompt.key, &prompt.purpose);
    prompt.refused_at = answer.is_err().then(|| node.now());
    answer
}

#[cfg(test)]
mod tests;
