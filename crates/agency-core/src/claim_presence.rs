//! The presence prompt a node puts on its own screen for a claim its owner confirmed from an app, when the root key
//! asks for the owner's presence (docs/protocol.md, "Claim link"). The confirmation is held first, as for
//! `agency root-sign`; the prompt names that one held change, and what the owner allows signs it and nothing else.

use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::load;
use crate::pending_root::{self, PendingRootChange, RootChange};
use crate::ports::AllowedSigner;
use crate::screen_prompts::{self, can_ask, locked};
pub use crate::screen_prompts::{answer, Prompt};
use agency_proto::claim::ScreenPrompt;
use agency_proto::org::{printable, SignedOrg};
use agency_proto::Id;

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
    if prompts.is_up_for(&held.id) {
        return Ok(Some(ScreenPrompt::Up));
    }
    Ok(prompts
        .may_show(org, node.now())
        .then_some(ScreenPrompt::Ready))
}

/// The words of a held confirmation's prompt: the seat, its unit and the pairing code, for the owner to compare with the app. The
/// browser's name for itself is left out, so that no words of the person who claims stand in the prompt.
fn words(current: &SignedOrg, change: &PendingRootChange) -> Option<String> {
    let RootChange::ClaimSeat {
        seat,
        seat_label,
        device,
    } = &change.change
    else {
        return None;
    };
    let label_words = |label: &str| serde_json::Value::String(printable(label)).to_string();
    let place = pending_root::seat_words(&current.body, seat, label_words)
        .unwrap_or_else(|| format!("seat {seat} ({}) as a member", label_words(seat_label)));
    Some(format!(
        "Sign 1 change for {}: host {} (pairing code {})",
        current.body.org,
        printable(&place),
        device.public_key.pairing_code()
    ))
}

/// Puts up the prompt for the held confirmation `held` of `org`, or `None` when none may go up now.
pub fn raise(node: &Node, org: &Id, held: &str) -> Result<Option<Prompt>> {
    let current = load(node, org)?;
    if !can_ask(node, &current) {
        return Ok(None);
    }
    let purpose = pending_root::waiting(node)?
        .iter()
        .find(|one| &one.org == org && one.id == held)
        .and_then(|one| words(&current, one));
    Ok(purpose.and_then(|purpose| screen_prompts::raise(node, &current, held, purpose)))
}

/// Signs the confirmation the prompt named with what the owner allowed there. One that was refused, replaced or
/// signed while the prompt was up is left as it is.
pub async fn sign(node: &Node, prompt: Prompt, signer: AllowedSigner) -> Result<()> {
    let org = prompt.org();
    let _versions = crate::orgs::hold_versions(node, org)?;
    let _guard = node.write_lock().lock().await;
    let Some(change) = pending_root::waiting(node)?
        .into_iter()
        .find(|one| &one.org == org && one.id == prompt.about())
    else {
        return Ok(());
    };
    let current = load(node, org)?;
    if current.body.root.public_key != *prompt.key() {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("the root key of org {org} changed while the prompt was up"),
        ));
    }
    if !words(&current, &change)
        .is_some_and(|purpose| prompt.matches(current.body.version, &purpose))
    {
        return Err(Error::new(
            ErrorKind::Conflict,
            "Review the current seat and confirm the claim again.",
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
