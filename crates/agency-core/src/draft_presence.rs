//! An approved draft of the org where the root key asks for the owner's presence (docs/protocol.md, "A draft where the
//! root key asks for the owner's presence"). The presence comes on top of the device's approval: `draft_approvals`
//! checks the approval as for any other key and spends it, then the node puts up the key's prompt on its own screen, and
//! what the owner allows there signs that draft and nothing else, after every check is made again.
//!
//! The draft waits in memory only, in `DraftPrompt`, and never among the held changes, so nothing else signs it later. No
//! lock is held while the prompt is up. What a client is told of it afterwards is kept in memory too (`DraftsAsked`).
use crate::draft_approvals;
use crate::error::{Error, ErrorKind, Result};
use crate::held_approvals::{signable_org, ASKS_FOR_PRESENCE};
use crate::node::Node;
use crate::orgs::{is_root, load};
use crate::pending_root;
use crate::ports::AllowedSigner;
use crate::screen_prompts::{self, locked, Prompt};
use agency_proto::claim::ScreenPrompt;
use agency_proto::client::home_node_origin;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::org::{printable, Custody, SignedOrg};
use agency_proto::refusal::RefusalCode;
use agency_proto::root_approval::{
    draft_code, draft_digest, DraftApproval, DraftAsked, DraftAskedState, DraftPresence,
};
use agency_proto::{Id, Timestamp};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// The most changes a prompt says in words. It gives the count of the others, and the app shows them all.
pub const MOST_LINES: usize = 3;

/// The most characters of one change a prompt says.
pub const MOST_LINE_CHARS: usize = 120;

/// How long a client may ask where an approved draft stands: longer than an approval lives.
const KEPT_MINUTES: i64 = 15;

const AT_TERMINAL: &str =
    "the root key is kept under a passphrase, which is asked for at a terminal only: change the \
     org with the agency commands on the machine that holds the key";

const NOT_LOCAL: &str =
    "the root key asks for the owner's presence, and a request from the machine itself raises no \
     prompt: approve the draft in an app that is signed in as the owner";

/// Who asks about a draft.
#[derive(Clone, Copy, Debug, Default)]
pub struct Asker {
    /// The client said that it can wait for the owner at the machine's screen (`?presence=screen`).
    pub waits: bool,
    /// The request came in by the owner's sign-in, and not from the machine itself.
    pub is_owners_sign_in: bool,
}

/// How the root key signs an approved draft.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    AtOnce,
    /// Once the owner allows it at the prompt on this node's screen.
    OnScreen,
}

/// The org, and how this node may sign a draft of it that a device approved. A key that asks for nothing needs the
/// approvals turned on, as for a held change. One that asks on this node's screen needs no switch, since the owner is
/// asked each time, but only the owner's sign-in may raise a prompt, for a client that knows to wait for it.
pub(crate) fn draft_org(node: &Node, org: &Id, asker: Asker) -> Result<(SignedOrg, Way)> {
    let current = load(node, org)?;
    if !is_root(node, &current) || !pending_root::must_hold(node, &current) {
        return signable_org(node, org).map(|current| (current, Way::AtOnce));
    }
    if !screen_prompts::can_ask(node, &current) {
        return Err(
            Error::new(ErrorKind::Conflict, AT_TERMINAL).with_code(RefusalCode::RootKeyAtTerminal)
        );
    }
    if !asker.waits {
        return Err(Error::new(ErrorKind::Conflict, ASKS_FOR_PRESENCE));
    }
    if !asker.is_owners_sign_in {
        return Err(Error::new(ErrorKind::Forbidden, NOT_LOCAL));
    }
    Ok((current, Way::OnScreen))
}

/// Where the owner allows a draft of `current`, for a client to say before a device approves it.
pub(crate) fn presence(node: &Node, current: &SignedOrg, way: Way) -> Option<DraftPresence> {
    if way == Way::AtOnce {
        return None;
    }
    let (org, now) = (&current.body.org, node.now());
    let prompts = locked(node.screen_prompts());
    let prompt = if prompts.is_up() {
        Some(ScreenPrompt::Up)
    } else {
        prompts.may_show(org, now).then_some(ScreenPrompt::Ready)
    };
    Some(DraftPresence {
        machine: machine(node, current),
        prompt,
        ask_again_at: prompts.next_at(org, now).and_then(timestamp),
    })
}

/// What the owner knows this machine by: the label the org gives the node, else the host of the node's URL.
fn machine(node: &Node, current: &SignedOrg) -> String {
    let url = node.config().url;
    let origin = home_node_origin(&url).unwrap_or(url);
    match current.body.nodes().iter().find(|one| one.origin == origin) {
        Some(one) => printable(&one.label),
        None => printable(origin.split_once("://").map_or(&origin, |(_, host)| host)),
    }
}

fn timestamp(at: OffsetDateTime) -> Option<Timestamp> {
    Timestamp::parse(&clock::format(at)).ok()
}

/// The words of the prompt for a draft: how many changes it makes, its code, then the changes that need the hardware
/// before the others, as many as a prompt may say, and how many it leaves out.
fn words(org: &Id, code: &str, mut lines: Vec<(String, Custody)>) -> String {
    let count = lines.len();
    let changes = if count == 1 { "change" } else { "changes" };
    lines.sort_by_key(|(_, custody)| Reverse(custody.rank()));
    let said: Vec<String> = lines
        .iter()
        .take(MOST_LINES)
        .map(|(line, _)| cut(line))
        .collect();
    let left = match count.saturating_sub(MOST_LINES) {
        0 => String::new(),
        left => format!("; and {left} more, which the app shows"),
    };
    format!(
        "Sign {count} {changes} for {org} (draft code {code}): {}{left}",
        said.join("; ")
    )
}

fn cut(line: &str) -> String {
    match line.char_indices().nth(MOST_LINE_CHARS) {
        Some((end, _)) => format!("{}… (cut)", &line[..end]),
        None => line.to_owned(),
    }
}

/// Takes the node's one place for a prompt, for the draft whose digest is `draft`. Nothing is on the screen before
/// `answer`, so that the approval is spent first. Refused while another prompt is up, and after a refusal or too many.
pub(crate) fn raise(
    node: &Node,
    current: &SignedOrg,
    input: &DraftApproval,
    draft: &str,
    lines: Vec<(String, Custody)>,
) -> Result<Prompt> {
    let org = &current.body.org;
    let purpose = words(org, &draft_code(draft), lines);
    if let Some(prompt) = screen_prompts::raise(node, current, &input.approval.body.once, purpose) {
        return Ok(prompt);
    }
    let now = node.now();
    let next_at = locked(node.screen_prompts()).next_at(org, now);
    Err(match next_at {
        Some(at) => Error::new(
            ErrorKind::Conflict,
            format!(
                "the machine that holds the root key puts up no prompt before {}: one was refused, or many went up",
                clock::format(at)
            ),
        )
        .with_code(RefusalCode::PromptPaused)
        .retry_after((at - now).whole_seconds().max(1).unsigned_abs()),
        None => Error::new(
            ErrorKind::Conflict,
            "the machine that holds the root key shows another prompt: answer that one first",
        )
        .with_code(RefusalCode::PromptUp),
    })
}

/// The drafts the owner was asked about, by the approval's one-time id: what a client is told of each.
#[derive(Default)]
pub(crate) struct DraftsAsked(HashMap<String, Asked>);

#[derive(Clone)]
struct Asked {
    org: Id,
    /// The version the draft follows.
    after: u64,
    draft: String,
    at: OffsetDateTime,
    outcome: Outcome,
}

#[derive(Clone)]
enum Outcome {
    Waiting,
    Signed(u64),
    NotAllowed(String),
    Failed(String),
}

fn asked_of(asked: &Mutex<DraftsAsked>) -> MutexGuard<'_, DraftsAsked> {
    asked
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// An approved draft whose prompt is up: the only copy the node keeps of it.
pub struct DraftPrompt {
    prompt: Option<Prompt>,
    asked: Arc<Mutex<DraftsAsked>>,
    input: DraftApproval,
}

impl DraftPrompt {
    /// Keeps the draft of `input`, whose approval is spent, for as long as `prompt` is up.
    pub(crate) fn new(node: &Node, prompt: Prompt, input: &DraftApproval, draft: &str) -> Self {
        let now = node.now();
        let mut asked = asked_of(node.drafts_asked());
        asked
            .0
            .retain(|_, one| now - one.at < Duration::minutes(KEPT_MINUTES));
        asked.0.insert(
            input.approval.body.once.clone(),
            Asked {
                org: prompt.org().clone(),
                after: input.approval.body.after,
                draft: draft.to_owned(),
                at: now,
                outcome: Outcome::Waiting,
            },
        );
        drop(asked);
        Self {
            prompt: Some(prompt),
            asked: Arc::clone(node.drafts_asked()),
            input: input.clone(),
        }
    }

    /// The approval's one-time id, which names the draft to `asked`.
    pub fn once(&self) -> &str {
        &self.input.approval.body.once
    }

    /// Ends the wait: the prompt is off the screen first, so that a client that reads the outcome reads the pause too.
    fn end(&mut self, outcome: Outcome) {
        self.prompt = None;
        if let Some(one) = asked_of(&self.asked).0.get_mut(self.once()) {
            one.outcome = outcome;
        }
    }
}

impl Drop for DraftPrompt {
    /// One dropped before it was settled (the task that asked ended) signs nothing, and does not wait for ever.
    fn drop(&mut self) {
        if self.prompt.is_some() {
            self.end(Outcome::NotAllowed("the prompt was not answered".into()));
        }
    }
}

/// Waits for the owner at the draft's prompt. It blocks, and holds no lock of the node's.
pub fn answer(node: &Node, draft: &mut DraftPrompt) -> std::result::Result<AllowedSigner, String> {
    match &mut draft.prompt {
        Some(prompt) => screen_prompts::answer(node, prompt),
        None => Err("the prompt is not up any more".into()),
    }
}

/// Signs the draft with what the owner allowed at its prompt, or ends the wait with nothing signed.
pub async fn settle(
    node: &Node,
    mut draft: DraftPrompt,
    answer: std::result::Result<AllowedSigner, String>,
) {
    let outcome = match answer {
        Err(why) => {
            draft_approvals::note_not_allowed(node, &draft.input, &why);
            Outcome::NotAllowed(why)
        }
        Ok(signer) => match draft_approvals::sign_allowed(node, &draft.input, signer).await {
            Ok(version) => Outcome::Signed(version),
            Err(error) => Outcome::Failed(error.message),
        },
    };
    draft.end(outcome);
}

/// Where the draft that the approval `once` approved stands. Not found for one the node was not asked about, or no
/// longer knows: a node that started again waits for nobody, and signs nothing on that approval.
pub fn asked(node: &Node, org: &Id, once: &str) -> Result<DraftAsked> {
    let kept = asked_of(node.drafts_asked()).0.get(once).cloned();
    let now = node.now();
    let one = kept
        .filter(|one| &one.org == org && now - one.at < Duration::minutes(KEPT_MINUTES))
        .ok_or_else(|| Error::not_found("no such approved draft is waited for here"))?;
    let current = load(node, org)?;
    let (state, version, message) = match &one.outcome {
        Outcome::Signed(version) => (DraftAskedState::Signed, Some(*version), None),
        Outcome::NotAllowed(why) => (DraftAskedState::NotAllowed, None, Some(why.clone())),
        // A version after the one the draft follows ends the wait, whatever the prompt still shows. It may be the draft's
        // own, published a moment before the outcome was kept.
        Outcome::Waiting | Outcome::Failed(_) if current.body.version > one.after => {
            match signed_as(node, &one)? {
                Some(version) => (DraftAskedState::Signed, Some(version), None),
                None => (DraftAskedState::Outdated, None, None),
            }
        }
        Outcome::Waiting => (DraftAskedState::Waiting, None, None),
        Outcome::Failed(why) => (DraftAskedState::Failed, None, Some(why.clone())),
    };
    let next_at = locked(node.screen_prompts()).next_at(org, now);
    Ok(DraftAsked {
        org: org.clone(),
        once: once.to_owned(),
        state,
        code: draft_code(&one.draft),
        machine: machine(node, &current),
        version,
        message,
        ask_again_at: next_at.and_then(timestamp),
    })
}

/// The number of the version after the one the draft follows, when that version is the draft.
fn signed_as(node: &Node, one: &Asked) -> Result<Option<u64>> {
    let version = one.after + 1;
    let kept = node.store().load_org_version(&one.org, version)?;
    let is_draft = kept.is_some_and(|doc| draft_digest(&doc.body).as_ref() == Some(&one.draft));
    Ok(is_draft.then_some(version))
}

#[cfg(test)]
mod tests;
