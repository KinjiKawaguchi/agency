//! What the node answered to the two writes of talk, as the app acts on it. Each status has one meaning here, and no
//! answer carries more than the node's own words: never a token, a key or a request's text.
use crate::{Error, Result, printable_text};
use serde::Deserialize;

/// The longest reason of a node that is kept, in characters.
const MOST_REASON_CHARACTERS: usize = 300;

/// The longest wait a node's `Retry-After` can ask for that is kept, in seconds: an hour, the age at which a message
/// is no longer taken.
const MOST_RETRY_SECONDS: u32 = 3600;

/// How the node took a message: kept for the team's node (202) or handed to it at once (200). Neither says the agent
/// has read it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MessageTaken {
    Queued,
    Delivered,
}

/// What came of the post of a signed message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MessageAnswer {
    Taken(MessageTaken),
    /// The sign-in is gone: the node says to sign in again (401 `signInAgain`), or gives a 401 with no code and a read
    /// with the same sign-in is refused too, or the access in front of the node sends it to sign in (a redirect).
    SignInGone,
    /// The node did not take the message as signed by one of the account's devices: this device was removed from the
    /// account or is not one it lists (401 `deviceNotListed`), or its key is not the one the account lists
    /// (`signatureDoesNotMatch`), or a 401 with no code that a read with the same sign-in is not refused for. A new
    /// sign-in does not mend it.
    DeviceNotAccepted,
    /// The node does not take this account's messages (403).
    NotAccount,
    /// The node refused this message with its reason (400, 404, 409, any other 4xx): it is dead, whatever its id.
    Refused(Option<String>),
    /// The node is full, or asks to wait (503, 429): later, with the same message.
    Busy {
        retry_after_seconds: Option<u32>,
    },
    /// The node did not answer, answered with a server error, or answered a success in words that cannot be read:
    /// the message may have been kept.
    NotAnswering,
}

/// What came of a read mark.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReadMarkAnswer {
    /// The node moved the mark, and says how many entries are still unread.
    Marked { unread: u32 },
    /// The node does not take this account's read marks (403): none is tried again.
    Refused,
    /// The account holds no such conversation any more (404).
    NotHeld,
    /// The sign-in is gone (401, or the access in front of the node redirects): it is mended first.
    SignInGone,
    /// Any other answer, or none: the next newest entry or the next opening tries again.
    Failed,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Outcome {
    outcome: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Marked {
    unread: u32,
}

/// The answer to a post of a message from its status, body and `Retry-After`. A 401 is told by the `code` the node gives
/// it; one with no code (an older node), or one the app does not know, is told by a read of the same sign-in
/// (`is_signed_in`, asked only then, and `None` when it could not say). A redirect never gets here: the transport
/// refuses it.
pub(crate) fn message_answer(
    status: u16,
    body: &[u8],
    retry_after: Option<&str>,
    is_signed_in: impl FnOnce() -> Option<bool>,
) -> MessageAnswer {
    match status {
        200 | 202 => taken(status, body),
        401 => match code(body).as_deref() {
            Some("signInAgain") => MessageAnswer::SignInGone,
            Some("deviceNotListed" | "signatureDoesNotMatch") => MessageAnswer::DeviceNotAccepted,
            _ => match is_signed_in() {
                Some(true) => MessageAnswer::DeviceNotAccepted,
                Some(false) => MessageAnswer::SignInGone,
                None => MessageAnswer::NotAnswering,
            },
        },
        403 => MessageAnswer::NotAccount,
        429 | 503 => MessageAnswer::Busy {
            retry_after_seconds: retry_after.and_then(seconds),
        },
        400..=499 => MessageAnswer::Refused(reason(body)),
        _ => MessageAnswer::NotAnswering,
    }
}

/// A read mark's answer from its status and body.
pub(crate) fn read_mark_answer(status: u16, body: &[u8]) -> ReadMarkAnswer {
    match status {
        200 => match serde_json::from_slice::<Marked>(body) {
            Ok(marked) => ReadMarkAnswer::Marked {
                unread: marked.unread,
            },
            Err(_) => ReadMarkAnswer::Failed,
        },
        401 => ReadMarkAnswer::SignInGone,
        403 => ReadMarkAnswer::Refused,
        404 => ReadMarkAnswer::NotHeld,
        _ => ReadMarkAnswer::Failed,
    }
}

/// The body of a read mark: the entry the screen drew, one to 200 characters of no control character, as the node
/// takes it.
pub(crate) fn read_mark_body(through: &str) -> Result<Vec<u8>> {
    let characters = through.chars().count();
    if characters == 0 || characters > 200 || through.chars().any(char::is_control) {
        return Err(Error::InvalidRequest);
    }
    serde_json::to_vec(&serde_json::json!({ "through": through }))
        .map_err(|_| Error::InvalidRequest)
}

/// A success is the outcome the status says (202 queued, 200 delivered); a body that is something else leaves it
/// unsaid what became of the message.
fn taken(status: u16, body: &[u8]) -> MessageAnswer {
    let Ok(Outcome { outcome }) = serde_json::from_slice(body) else {
        return MessageAnswer::NotAnswering;
    };
    match (status, outcome.as_str()) {
        (202, "queued") => MessageAnswer::Taken(MessageTaken::Queued),
        (200, "delivered") => MessageAnswer::Taken(MessageTaken::Delivered),
        _ => MessageAnswer::NotAnswering,
    }
}

/// The `code` of a node's refusal: what it names the cause of a 401 by, whatever words it gives with it.
fn code(body: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    Some(value.get("code")?.as_str()?.to_owned())
}

/// The node's own words for a refusal, made printable and cut: its `error`, when the body has one.
fn reason(body: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    let text = printable_text(value.get("error")?.as_str()?);
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    Some(text.chars().take(MOST_REASON_CHARACTERS).collect())
}

/// A `Retry-After` of whole seconds, at most an hour. A date, or anything else, is no wait.
fn seconds(text: &str) -> Option<u32> {
    if text.is_empty() || text.len() > 6 || !text.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    text.parse::<u32>()
        .ok()
        .map(|seconds| seconds.min(MOST_RETRY_SECONDS))
}
