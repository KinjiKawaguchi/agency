use crate::{keys::read_key, ProtocolError};
use agency_proto::held_approval::{held_change_digest, HeldApproval, HeldApprovalTerms};
use agency_proto::root_approval::{is_once, MOST_APPROVAL_SECONDS};
use agency_proto::{clock, Id, Kind, PublicKey, Signed, Timestamp};
use serde::Serialize;
use std::sync::Arc;

/// The fields of a held change that an approval binds, as the library read them: the sheet is drawn from these and
/// the digest is computed from the same parse, so what the owner sees is what the device signs. The node's own words
/// (`what`) and when the change came are not here: the first is never approvable, the second binds nothing.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct HeldChangeFields {
    pub id: String,
    pub org: String,
    pub kind: String,
    pub member: String,
    pub label: Option<String>,
    pub device: Option<String>,
    pub key: Option<String>,
    pub key_custody: Option<String>,
    pub team: Option<String>,
    pub epic: Option<String>,
    pub kpi: Option<String>,
    pub replaces: Option<String>,
    pub unit: Option<String>,
    pub value: Option<String>,
    pub by: Option<String>,
    pub weekly_budget_usd: Option<u32>,
    pub after: Option<u64>,
    pub changes: Vec<String>,
    pub custody: Option<Vec<String>>,
}

/// What `GET /api/orgs/<org>/root-changes/<id>/approval` answered, read strictly.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct HeldTerms {
    pub org: String,
    pub root: String,
    pub account: String,
    pub after: u64,
    pub after_digest: String,
    /// The least custody of the device that may approve it: `hardware`, `browser` or `file`.
    pub custody: String,
    pub change: HeldChangeFields,
}

/// Immutable across a platform authentication prompt. Completion accepts only the signature.
#[derive(Debug, uniffi::Object)]
pub struct PreparedHeldApproval {
    body: HeldApproval,
    signer: Id,
    key: PublicKey,
    text: Vec<u8>,
}

fn invalid() -> ProtocolError {
    ProtocolError::InvalidHeldApproval
}

/// The text a closed value is written as in JSON (an id, a key, a kind, a custody, a date, a target's value).
fn written<T: Serialize>(value: &T) -> Result<String, ProtocolError> {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(text)) => Ok(text),
        _ => Err(invalid()),
    }
}

fn written_option<T: Serialize>(value: &Option<T>) -> Result<Option<String>, ProtocolError> {
    value.as_ref().map(written).transpose()
}

fn parse_terms(json: &str) -> Result<HeldApprovalTerms, ProtocolError> {
    // A held change is a few hundred bytes, its lines of words included: more than 64 KiB is not one.
    if json.len() > 65_536 {
        return Err(invalid());
    }
    let terms: HeldApprovalTerms = serde_json::from_str(json).map_err(|_| invalid())?;
    if terms.change.org != terms.org {
        return Err(invalid());
    }
    // `HeldChangeFields` carries no new KPI, so the owner would not be shown what the digest binds: not offered.
    if terms.change.new_kpi.is_some() {
        return Err(invalid());
    }
    // The digest leaves these out, so no sheet says words from them, and no device approves a change that has them.
    if terms.change.change_details.is_some() {
        return Err(invalid());
    }
    check_change_keys(json, &terms)?;
    Ok(terms)
}

/// A field of the change that this library does not read is refused, not dropped: it is neither shown nor digested here, so the
/// node, which digests every field it holds, would refuse the approval after the owner was asked. `RootChangeRef` stays lenient for
/// the readers of `/api/me`, so the fields it reads are what it writes back: a key the node sent that the parse did not keep (an
/// unknown one, or a null) is not one this library can show.
fn check_change_keys(json: &str, terms: &HeldApprovalTerms) -> Result<(), ProtocolError> {
    let sent: serde_json::Value = serde_json::from_str(json).map_err(|_| invalid())?;
    let read = serde_json::to_value(&terms.change).map_err(|_| invalid())?;
    let (Some(sent), Some(read)) = (sent["change"].as_object(), read.as_object()) else {
        return Err(invalid());
    };
    if sent.keys().all(|key| read.contains_key(key)) {
        Ok(())
    } else {
        Err(invalid())
    }
}

fn fields_of(terms: &HeldApprovalTerms) -> Result<HeldChangeFields, ProtocolError> {
    let change = &terms.change;
    let custody = change
        .custody
        .as_ref()
        .map(|list| list.iter().map(written).collect::<Result<Vec<_>, _>>())
        .transpose()?;
    Ok(HeldChangeFields {
        id: change.id.clone(),
        org: change.org.to_string(),
        kind: written(&change.kind)?,
        member: change.member.to_string(),
        label: change.label.clone(),
        device: written_option(&change.device)?,
        key: written_option(&change.key)?,
        key_custody: written_option(&change.key_custody)?,
        team: written_option(&change.team)?,
        epic: change.epic.clone(),
        kpi: written_option(&change.kpi)?,
        replaces: written_option(&change.replaces)?,
        unit: written_option(&change.unit)?,
        value: written_option(&change.value)?,
        by: written_option(&change.by)?,
        weekly_budget_usd: change.weekly_budget_usd,
        after: change.after,
        changes: change.changes.clone(),
        custody,
    })
}

/// Reads the answer of the approval route as the library will digest it: a field it does not read, a kind it does not
/// know, a change of another org than the terms', or more than 64 KiB is `InvalidHeldApproval`, and nothing is offered.
/// The sheet is drawn from the result, never from another reading of the same text.
#[uniffi::export]
pub fn read_held_terms(terms_json: String) -> Result<HeldTerms, ProtocolError> {
    let terms = parse_terms(&terms_json)?;
    Ok(HeldTerms {
        org: terms.org.to_string(),
        root: written(&terms.root)?,
        account: terms.account.to_string(),
        after: terms.after,
        after_digest: terms.after_digest.clone(),
        custody: written(&terms.custody)?,
        change: fields_of(&terms)?,
    })
}

/// Builds the approval of the held change in `terms_json` and retains the bytes the approving device's key must sign.
/// The change's digest is computed here from the fields read, never taken from anyone; the rest of the body is the
/// terms' (org, root, account, the newest version and its digest) and the caller's: the approving `device` (also the
/// signed document's signer), `at` and `ends` (RFC 3339 UTC; `ends` after `at` and at most ten minutes later) and
/// `once`, 16 random bytes as 32 lowercase hex characters. Whether the device is listed, what custody it has, whether
/// the times hold on the node's clock and whether the change still waits remain the node's checks.
#[uniffi::export]
pub fn prepare_held_approval(
    terms_json: String,
    device: String,
    public_key: String,
    at: String,
    ends: String,
    once: String,
) -> Result<Arc<PreparedHeldApproval>, ProtocolError> {
    let terms = parse_terms(&terms_json)?;
    let device = Id::parse(&device).map_err(|_| ProtocolError::InvalidSigner)?;
    let key = read_key(public_key)?;
    let (at, ends) = (read_time(&at)?, read_time(&ends)?);
    check_life(&at, &ends)?;
    if !is_once(&once) {
        return Err(invalid());
    }
    let body = HeldApproval {
        org: terms.org.clone(),
        root: terms.root.clone(),
        account: terms.account.clone(),
        device: device.clone(),
        handle: terms.change.id.clone(),
        change: held_change_digest(&terms.change).ok_or_else(invalid)?,
        after: terms.after,
        after_digest: terms.after_digest.clone(),
        once,
        at,
        ends,
    };
    let text = Signed::signing_text(Kind::HeldApproval, &body).map_err(|_| invalid())?;
    Ok(Arc::new(PreparedHeldApproval {
        body,
        signer: device,
        key,
        text,
    }))
}

fn read_time(raw: &str) -> Result<Timestamp, ProtocolError> {
    Timestamp::parse(raw).map_err(|_| invalid())
}

/// `ends` is after `at` and at most `MOST_APPROVAL_SECONDS` later: the node refuses a longer life.
fn check_life(at: &Timestamp, ends: &Timestamp) -> Result<(), ProtocolError> {
    let (Some(at), Some(ends)) = (clock::parse(at.as_str()), clock::parse(ends.as_str())) else {
        return Err(invalid());
    };
    let life = (ends - at).whole_seconds();
    if life <= 0 || life > MOST_APPROVAL_SECONDS {
        return Err(invalid());
    }
    Ok(())
}

/// Exact UTF-8 bytes, including the protocol kind line; the caller signs them without re-encoding.
#[uniffi::export]
pub fn held_approval_signing_text(prepared: Arc<PreparedHeldApproval>) -> Vec<u8> {
    prepared.text.clone()
}

/// The digest of the change's fields that the approval names: hex SHA-256 of their canonical text.
#[uniffi::export]
pub fn held_approval_change_digest(prepared: Arc<PreparedHeldApproval>) -> String {
    prepared.body.change.clone()
}

/// Completes the approval with a standard padded-base64 signature: 64 Ed25519 bytes or 64 P-256 r || s bytes (low s), never DER.
/// Returns the signed approval as canonical JSON, the body of `POST /api/orgs/<org>/root-changes/<id>/approve`.
/// Cancelling the platform prompt requires no call to this function and produces no document.
#[uniffi::export]
pub fn complete_held_approval(
    prepared: Arc<PreparedHeldApproval>,
    signature: String,
) -> Result<String, ProtocolError> {
    if signature.len() != 88 {
        return Err(ProtocolError::InvalidSignature);
    }
    let signed = Signed::completed(
        Kind::HeldApproval,
        prepared.body.clone(),
        prepared.signer.clone(),
        signature,
        &prepared.key,
    )
    .map_err(|_| ProtocolError::InvalidSignature)?;
    agency_proto::canonical::canonical_of(&signed).map_err(|_| invalid())
}
