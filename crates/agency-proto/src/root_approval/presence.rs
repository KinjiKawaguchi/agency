//! The wire of a draft that the root key's presence prompt signs (docs/protocol.md, "A draft where the root key asks for
//! the owner's presence"): what a client is told before a device approves the draft, and where the prompt stands after.
use super::custody::{approval_custody_needed, NeverApproved};
use super::past::OrgPast;
use super::words::differences;
use crate::claim::ScreenPrompt;
use crate::ids::Id;
use crate::org::{Custody, OrgDefinition};
use crate::timestamp::Timestamp;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

mod delegations;

pub const PROMPT_LINE_CHARS: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Impact {
    Gives,
    Changes,
    Takes,
}

pub struct DraftPromptWords {
    change_count: usize,
    lines: Vec<(Impact, Custody, String)>,
}

impl DraftPromptWords {
    /// The canonical count and the prompt's lines, most consequential first.
    pub fn ordered(mut self) -> (usize, Vec<String>) {
        self.lines
            .sort_by_key(|(impact, custody, _)| (*impact, std::cmp::Reverse(custody.rank())));
        (
            self.change_count,
            self.lines.into_iter().map(|(_, _, line)| line).collect(),
        )
    }
}

/// The short code of a draft, which the prompt and the app both show, for the owner to compare: the first 12 characters
/// of `draft_digest`, written as a pairing code is.
pub fn draft_code(digest: &str) -> String {
    let digits: Vec<char> = digest.chars().take(12).collect();
    let groups: Vec<String> = digits.chunks(4).map(|one| one.iter().collect()).collect();
    groups.join("-")
}

/// The lines of `draft_words`, each with the least custody of a device that could approve that change alone, for a prompt
/// to say first what weighs most. It decides nothing: what a draft needs is `approval_custody_needed` of the whole. A
/// change that makes no body alone counts as the hardware's, and none needs more than the whole.
pub fn draft_words_by_custody(
    newest: &OrgDefinition,
    draft: &OrgDefinition,
    past: &OrgPast,
) -> Result<Vec<(String, Custody)>, NeverApproved> {
    let prompt = draft_prompt_words(newest, draft, past)?;
    Ok(prompt
        .lines
        .into_iter()
        .map(|(_, custody, line)| (line, custody))
        .collect())
}

pub fn draft_prompt_words(
    newest: &OrgDefinition,
    draft: &OrgDefinition,
    past: &OrgPast,
) -> Result<DraftPromptWords, NeverApproved> {
    let whole = approval_custody_needed(newest, draft, past)?;
    let custody_of = |alone: Option<OrgDefinition>| {
        alone
            .and_then(|body| approval_custody_needed(newest, &body, past).ok())
            .filter(|custody| custody.rank() < whole.rank())
            .unwrap_or(whole)
    };
    let changes = differences(newest, draft);
    let change_count = changes.len();
    let lines = changes
        .into_iter()
        .flat_map(|one| {
            let custody = custody_of(one.alone(newest));
            let words = if one.at(&["root", "agentDelegations"]) {
                delegations::agents(
                    &newest.root.agent_delegations,
                    &draft.root.agent_delegations,
                )
            } else if one.at(&["root", "delegations"]) {
                delegations::people(&newest.root.delegations, &draft.root.delegations)
            } else if one.at(&["revoked"]) {
                delegations::revocations(newest, draft)
            } else {
                vec![]
            };
            let words = if words.is_empty() {
                vec![(Impact::Changes, one.line)]
            } else {
                words
            };
            words
                .into_iter()
                .map(move |(impact, line)| (impact, custody, line))
        })
        .collect();
    Ok(DraftPromptWords {
        change_count,
        lines,
    })
}

/// Where the owner allows a draft, for a root key that asks for presence on its machine's screen: told before a device
/// approves, so that the app says which machine to go to.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DraftPresence {
    /// The machine that holds the root key, by the label the org gives its node, else by its host name.
    pub machine: String,
    /// `ready` when an approval would raise the prompt now, `up` while one is on the screen (of this or another change).
    /// Absent while none may go up, until `askAgainAt`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub prompt: Option<ScreenPrompt>,
    /// When a prompt may go up again, after one that was refused or after too many in a minute.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ask_again_at: Option<Timestamp>,
}

/// Where an approved draft stands that the owner was asked about on the machine's screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DraftAskedState {
    /// The prompt is on the screen.
    Waiting,
    /// The owner allowed it, and the draft is the version `version`.
    Signed,
    /// The owner refused the prompt, or it ran out of time. Nothing was signed.
    NotAllowed,
    /// Another version of the org was signed while it waited, so nothing signs this draft any more.
    Outdated,
    /// The owner allowed it, and the node did not sign it: `message` says why.
    Failed,
}

/// The answer to an approval of a draft that the owner must still allow on the machine (`202`), and to a client that asks
/// where it stands (`GET /api/orgs/<org>/draft/asked/<once>`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct DraftAsked {
    pub org: Id,
    /// The approval's one-time id, which names it.
    pub once: String,
    pub state: DraftAskedState,
    /// `draft_code` of the draft, as the prompt shows it.
    pub code: String,
    /// The machine to go to, as in `DraftPresence`.
    pub machine: String,
    /// The version the draft was signed as.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional, type = "number")]
    pub version: Option<u64>,
    /// Why nothing was signed, in the machine's or the node's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub message: Option<String>,
    /// When a prompt may go up again, when it may not now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ask_again_at: Option<Timestamp>,
}

#[cfg(test)]
mod tests;
