//! The presence prompt a node puts on its own screen for a claim its owner confirmed from an app, when the root key
//! asks for the owner's presence (docs/protocol.md, "Claim link"). The confirmation is held first, as for
//! `agency root-sign`; the prompt names that one held change, and what the owner allows signs it and nothing else.

use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::{is_root, load};
use crate::pending_root::{self, PendingRootChange, RootChange};
use crate::ports::AllowedSigner;
use agency_proto::claim::{claim_id, ScreenPrompt};
use agency_proto::clock::{Duration, OffsetDateTime};
use agency_proto::org::{printable, SignedOrg};
use agency_proto::{Id, PublicKey};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// The most prompts a node puts on its screen for claims in one minute.
pub const MOST_PROMPTS_PER_MINUTE: usize = 3;

/// How long after a prompt that was refused, or ran out of time, the same seat's claim is not asked about.
pub const PROMPT_PAUSE_MINUTES: i64 = 10;

/// The node's prompts for claims: at most one on the screen at a time. In memory only, so a restarted node may ask
/// again once the owner confirms again. The prompt that is up is known by its held change, and a pause by the claim
/// id (the org and the seat), which stays when the claim or its held change is another.
#[derive(Default)]
pub(crate) struct Prompts {
    up: Option<String>,
    shown: Vec<OffsetDateTime>,
    refused: HashMap<String, OffsetDateTime>,
}

impl Prompts {
    fn may_show(&self, claim: &str, now: OffsetDateTime) -> bool {
        let recent = self
            .shown
            .iter()
            .filter(|at| now - **at < Duration::minutes(1))
            .count();
        let is_paused = self
            .refused
            .get(claim)
            .is_some_and(|at| now - *at < Duration::minutes(PROMPT_PAUSE_MINUTES));
        self.up.is_none() && recent < MOST_PROMPTS_PER_MINUTE && !is_paused
    }

    /// Whether the prompt for the held change `held` of `claim` goes up now; it is up until `close`.
    fn show(&mut self, held: &str, claim: &str, now: OffsetDateTime) -> bool {
        if !self.may_show(claim, now) {
            return false;
        }
        self.shown.retain(|at| now - *at < Duration::minutes(1));
        self.shown.push(now);
        self.up = Some(held.to_owned());
        true
    }

    fn close(&mut self, claim: &str, refused_at: Option<OffsetDateTime>) {
        self.up = None;
        if let Some(at) = refused_at {
            self.refused
                .retain(|_, before| at - *before < Duration::minutes(PROMPT_PAUSE_MINUTES));
            self.refused.insert(claim.to_owned(), at);
        }
    }
}

fn locked(prompts: &Mutex<Prompts>) -> MutexGuard<'_, Prompts> {
    prompts
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A prompt that is up, for the one held confirmation it names. Dropped before the owner allowed it, it counts as
/// refused.
pub struct Prompt {
    prompts: Arc<Mutex<Prompts>>,
    org: Id,
    held: String,
    claim: String,
    key: PublicKey,
    purpose: String,
    refused_at: Option<OffsetDateTime>,
}

impl Drop for Prompt {
    fn drop(&mut self) {
        locked(&self.prompts).close(&self.claim, self.refused_at);
    }
}

/// Whether this node can ask on its screen for a version of `current`'s org.
fn can_ask(node: &Node, current: &SignedOrg) -> bool {
    is_root(node, current)
        && pending_root::must_hold(node, current)
        && node.root_keys().prompts_on_screen()
}

/// What a confirm of `seat`'s held claim would find: the prompt for it up, or one that would go up. `None` when the
/// claim is not held, or a confirm would raise no prompt.
pub fn state(node: &Node, org: &Id, seat: &Id) -> Result<Option<ScreenPrompt>> {
    let Some(held) = pending_root::held_claim(node, org, seat)? else {
        return Ok(None);
    };
    if !can_ask(node, &load(node, org)?) {
        return Ok(None);
    }
    let prompts = locked(node.screen_prompts());
    if prompts.up.as_deref() == Some(held.id.as_str()) {
        return Ok(Some(ScreenPrompt::Up));
    }
    Ok(prompts
        .may_show(&claim_id(org, seat), node.now())
        .then_some(ScreenPrompt::Ready))
}

/// The claim id a held confirmation is for, and the words of its prompt: the seat, its unit and the pairing code, for the owner
/// to compare with the app. The browser's name for itself is left out, so that no words of the person who claims stand
/// in the prompt.
fn asked_about(current: &SignedOrg, change: &PendingRootChange) -> Option<(String, String)> {
    let RootChange::ClaimSeat {
        seat,
        seat_label,
        device,
    } = &change.change
    else {
        return None;
    };
    let place = pending_root::seat_words(&current.body, seat)
        .unwrap_or_else(|| format!("seat {seat} ({seat_label}) as a member"));
    let words = format!(
        "Sign 1 change for {}: host {} (pairing code {})",
        current.body.org,
        printable(&place),
        device.public_key.pairing_code()
    );
    Some((claim_id(&current.body.org, seat), words))
}

/// Puts up the prompt for the held confirmation `held` of `org`, or `None` when none may go up now.
pub fn raise(node: &Node, org: &Id, held: &str) -> Result<Option<Prompt>> {
    let current = load(node, org)?;
    if !can_ask(node, &current) {
        return Ok(None);
    }
    let asked = pending_root::waiting(node)?
        .iter()
        .find(|one| &one.org == org && one.id == held)
        .and_then(|one| asked_about(&current, one));
    let Some((claim, purpose)) = asked else {
        return Ok(None);
    };
    let now = node.now();
    if !locked(node.screen_prompts()).show(held, &claim, now) {
        return Ok(None);
    }
    Ok(Some(Prompt {
        prompts: Arc::clone(node.screen_prompts()),
        org: org.clone(),
        held: held.to_owned(),
        claim,
        key: current.body.root.public_key,
        purpose,
        refused_at: Some(now),
    }))
}

/// Waits for the owner at the prompt. It blocks, and holds no lock of the node's.
pub fn answer(node: &Node, prompt: &mut Prompt) -> std::result::Result<AllowedSigner, String> {
    let answer = node
        .root_keys()
        .ask(&prompt.org, &prompt.key, &prompt.purpose);
    prompt.refused_at = answer.is_err().then(|| node.now());
    answer
}

/// Signs the confirmation the prompt named with what the owner allowed there. One that was refused, replaced or
/// signed while the prompt was up is left as it is.
pub async fn sign(node: &Node, prompt: Prompt, signer: AllowedSigner) -> Result<()> {
    let org = &prompt.org;
    let _versions = crate::orgs::hold_versions(node, org)?;
    let _guard = node.write_lock().lock().await;
    let Some(change) = pending_root::waiting(node)?
        .into_iter()
        .find(|one| &one.org == org && one.id == prompt.held)
    else {
        return Ok(());
    };
    let current = load(node, org)?;
    if current.body.root.public_key != prompt.key {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("the root key of org {org} changed while the prompt was up"),
        ));
    }
    let run = pending_root::run_signatures_with(
        node,
        &current,
        std::slice::from_ref(&change),
        &|_| Ok(()),
        &|work| work(&*signer),
    )?;
    pending_root::publish_run(node, org, &run, None)?;
    match run.dropped.into_iter().next() {
        Some((_, why)) => Err(Error::bad_request(why)),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests;
