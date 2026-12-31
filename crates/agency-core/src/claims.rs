//! Claim links for seats. The secret code is returned once and is stored only as a SHA-256 digest.
use crate::error::{Error, ErrorKind, Result};
use crate::guests::check_email;
use crate::held_approvals;
use crate::node::Node;
use crate::orgs::{is_root, load};
use crate::pending_root::RootChange;
use agency_proto::claim::{proves_key, ClaimInput, ClaimProgress, ClaimStatus};
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::invite::{code_digest, code_from_bytes};
use agency_proto::org::{label_ok_to_write, Device, SignedOrg};
use agency_proto::refusal::RefusalCode;
use agency_proto::root_change::{waiting_message, PendingRootAnswer, RootAnswer};
use agency_proto::{Id, PublicKey, Timestamp};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod address_properties;
mod link_status;

pub use link_status::link_status;

/// How long a link lives: unredeemed, from when it was made; redeemed and not confirmed, from when it was redeemed.
pub const CLAIM_DAYS: i64 = 7;

/// A claim link. `Open` is written as the text `open`, as every record made before the link could be redeemed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClaimRecord {
    pub org: Id,
    pub seat: Id,
    pub email: String,
    pub expires_at: String,
    pub state: ClaimState,
}

/// Where a claim link stands.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ClaimState {
    /// Not redeemed yet.
    Open,
    /// A browser redeemed it with its device key; the owner has not confirmed.
    Redeemed(Redemption),
    /// The owner confirmed, and the seat became a hosted member.
    Confirmed(Redemption),
}

/// What a browser sent when it redeemed a claim link.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Redemption {
    /// The device key the browser made.
    pub public_key: PublicKey,
    /// What the browser calls itself (1 to 80 characters).
    pub label: String,
    pub redeemed_at: String,
}

impl Redemption {
    /// Whether the owner's time to confirm has run out: `CLAIM_DAYS` after it was redeemed, the end itself included. A
    /// time that cannot be read is an end too, as an expiry that cannot be read is.
    fn has_ended(&self, now: OffsetDateTime) -> bool {
        clock::parse(&self.redeemed_at).is_none_or(|at| at + Duration::days(CLAIM_DAYS) <= now)
    }
}

impl ClaimRecord {
    /// Whether the claim is open: a link not redeemed and not expired, or a redemption that waits for the owner and is not
    /// past its end. Only an open claim keeps the person's address: a confirmed one has handed it to the member's
    /// sign-in record, and one that ended has no use for it.
    fn is_open(&self, now: OffsetDateTime) -> bool {
        match &self.state {
            ClaimState::Open => clock::parse(&self.expires_at).is_some_and(|at| at > now),
            ClaimState::Redeemed(redemption) => !redemption.has_ended(now),
            ClaimState::Confirmed(_) => false,
        }
    }

    /// The record as it is kept at `now`: the same, without the address once the claim is not open. An address that is
    /// gone stays gone, so that no write of a record brings it back.
    fn kept_at(mut self, now: OffsetDateTime) -> Self {
        if !self.is_open(now) {
            self.email = String::new();
        }
        self
    }
}

/// Saves `record` as `kept_at` makes it, so that no claim that is not open is written with its address, whichever step writes it.
fn keep_claim(node: &Node, digest: &str, record: ClaimRecord) -> Result<()> {
    node.store().save_claim(digest, &record.kept_at(node.now()))
}

/// Whether a claim waits for the owner: redeemed, not confirmed, and not past its end.
fn is_waiting(state: &ClaimState, now: OffsetDateTime) -> bool {
    matches!(state, ClaimState::Redeemed(redemption) if !redemption.has_ended(now))
}

#[derive(Debug)]
pub struct SeatInvite {
    pub link: String,
    pub email: String,
    pub local_only: bool,
}

/// Makes the one open claim link for `seat`, replacing any earlier one for it. It holds the lock of the org's
/// versions, which the command and the node that serves both see, so that two calls for one seat leave one link.
pub fn seat_invite(node: &Node, org: &Id, seat: Id, email: &str) -> Result<SeatInvite> {
    let _versions = crate::orgs::hold_versions(node, org)?;
    make_link(node, org, seat, email)
}

/// `seat_invite`, for a caller that holds the lock of `org`'s versions.
fn make_link(node: &Node, org: &Id, seat: Id, email: &str) -> Result<SeatInvite> {
    let current = load(node, org)?;
    if !is_root(node, &current) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("only the node with the root key of org {org} can make a seat claim link"),
        ));
    }
    if !current.body.seats.iter().any(|one| one.id == seat) {
        return Err(Error::not_found(format!("no seat {seat} in org {org}")));
    }
    let email = check_email(email)?;
    if node
        .config()
        .access
        .as_ref()
        .is_some_and(|access| access.owner_email.trim().eq_ignore_ascii_case(&email))
    {
        return Err(
            Error::new(ErrorKind::Conflict, "that email is the node owner's")
                .with_code(RefusalCode::ClaimEmailIsOwner),
        );
    }
    if node.store().guest(&email)?.is_some() {
        return Err(
            Error::new(ErrorKind::Conflict, "that email is already a guest")
                .with_code(RefusalCode::ClaimEmailIsGuest),
        );
    }
    let code = code_from_bytes(node.random());
    let digest = code_digest(&code);
    crate::seat_links::end_for_seat(node, org, &seat, &[])?;
    let record = ClaimRecord {
        org: org.clone(),
        seat: seat.clone(),
        email: email.clone(),
        expires_at: clock::format(node.now() + Duration::days(CLAIM_DAYS)),
        state: ClaimState::Open,
    };
    keep_claim(node, &digest, record)?;
    let (base, local_only) = match node.config().access {
        Some(access) => (format!("https://{}", access.public_host), false),
        None => (node.url(), true),
    };
    Ok(SeatInvite {
        link: format!("{base}/claim#code={code}"),
        email,
        local_only,
    })
}

/// `seat_invite` for a caller that runs beside the other writers of claims, as the Client API does: under the write
/// lock too, taken after the lock of the versions.
pub async fn seat_invite_from_client(
    node: &Node,
    org: &Id,
    seat: Id,
    email: &str,
) -> Result<SeatInvite> {
    let _versions = crate::orgs::hold_versions(node, org)?;
    let _guard = node.write_lock().lock().await;
    make_link(node, org, seat, email)
}

/// The seats of `org` with a claim link that can still be redeemed, or a claim that waits for the owner. An error when a
/// claim cannot be read, so that none is passed over.
pub(crate) fn awaited_seats(node: &Node, org: &Id) -> Result<Vec<Id>> {
    let now = node.now();
    let claims = node.store().claims()?.into_iter();
    let open = claims.filter(|(_, record)| &record.org == org && record.is_open(now));
    Ok(open.map(|(_, record)| record.seat).collect())
}

fn unknown() -> Error {
    Error::not_found("that link is not valid or was already used")
}

/// The record of an open link that `code` names, for `email`, and the digest it is kept under: everything that
/// refuses a redeem before the key and label are looked at. An unknown code and a spent one are the same answer.
fn open_claim(node: &Node, code: &str, email: &str) -> Result<(String, ClaimRecord)> {
    let digest = code_digest(code);
    let record = node.store().load_claim(&digest)?.ok_or_else(unknown)?;
    if record.state != ClaimState::Open {
        return Err(unknown());
    }
    let is_expired = clock::parse(&record.expires_at).is_none_or(|at| at <= node.now());
    if is_expired {
        return Err(Error::new(ErrorKind::Gone, "that link has expired"));
    }
    if record.email != email.trim().to_lowercase() {
        return Err(Error::new(
            ErrorKind::Forbidden,
            "that link was made for another address",
        ));
    }
    Ok((digest, record))
}

/// A browser redeems a claim link: `input` is the link's code, the device key the browser made, what it calls itself
/// and the key's signature over the code, `email` the address the person signed in with (Access has verified it). Refused with the same answer for a
/// code that is no code, unknown, or spent (404); 410 once expired; 403 for another address; 409 when the seat
/// has gone, or the key is one the org already has or another claim holds; 400 for a key that is not a device
/// key, a signature that is not that key's over the code, or a label that is not 1 to 80 characters without hidden
/// ones. No answer holds an address, a code or a key. The code is spent here, under the write lock, so no two redeems of one link both succeed.
pub async fn redeem(node: &Node, input: &ClaimInput, email: &str) -> Result<ClaimStatus> {
    let ClaimInput {
        code,
        public_key,
        label,
        signature,
    } = input;
    // Nobody waits for the lock for a link that is not open for this address.
    open_claim(node, code, email)?;
    let _guard = node.write_lock().lock().await;
    let (digest, mut record) = open_claim(node, code, email)?;
    let doc = load(node, &record.org).map_err(|_| unknown())?;
    let seat = doc
        .body
        .seats
        .iter()
        .find(|one| one.id == record.seat)
        .ok_or_else(|| Error::new(ErrorKind::Conflict, "that seat is not in the org any more"))?;
    let key = PublicKey::try_from(public_key.to_owned())
        .map_err(|_| Error::bad_request("the key is not an Ed25519 or P-256 device key"))?;
    // Before anything is said of the key: a key's text is not secret, and only its holder redeems with it.
    if !proves_key(&key, code, signature) {
        return Err(Error::bad_request(
            "the signature does not show that this browser holds the device key",
        ));
    }
    if doc.body.has_key(&key) || is_held_by_a_claim(node, &key)? {
        return Err(Error::new(
            ErrorKind::Conflict,
            "that key is already in use in this org",
        ));
    }
    if !label_ok_to_write(label) {
        return Err(Error::bad_request(
            "the label must be 1 to 80 characters with nothing that hides or reorders text",
        ));
    }
    let status = ClaimStatus {
        state: ClaimProgress::Waiting,
        seat: seat.label.clone(),
        org: doc.body.label.clone(),
        pairing_code: key.pairing_code(),
    };
    record.state = ClaimState::Redeemed(Redemption {
        public_key: key,
        label: label.to_owned(),
        redeemed_at: node.now_text(),
    });
    keep_claim(node, &digest, record)?;
    Ok(status)
}

/// Whether a claim that was redeemed (and not rejected) already holds `key`: one that ended without the owner's
/// confirmation holds nothing any more.
fn is_held_by_a_claim(node: &Node, key: &PublicKey) -> Result<bool> {
    let now = node.now();
    Ok(node
        .store()
        .claims()?
        .iter()
        .any(|(_, record)| match &record.state {
            ClaimState::Redeemed(redemption) => {
                !redemption.has_ended(now) && &redemption.public_key == key
            }
            ClaimState::Confirmed(redemption) => &redemption.public_key == key,
            ClaimState::Open => false,
        }))
}

/// Where the claim of the person who signed in with `email` stands: its seat's and org's labels, the pairing code
/// of the key the browser sent, and whether the owner has confirmed. When more than one seat was claimed with the
/// address, the one redeemed last. Not found when none was redeemed, or when the one redeemed ended unconfirmed.
pub fn state(node: &Node, email: &str) -> Result<ClaimStatus> {
    let email = email.trim().to_lowercase();
    let now = node.now();
    // A confirmed claim keeps no address: the member's sign-in record is what ties the address to its seat.
    let signed_in = node.store().guest(&email)?;
    let is_theirs = |record: &ClaimRecord| match &record.state {
        ClaimState::Confirmed(_) => signed_in
            .as_ref()
            .is_some_and(|guest| guest.org == record.org && guest.member == record.seat),
        _ => record.email == email,
    };
    let mut mine: Vec<(ClaimRecord, Redemption, ClaimProgress)> = node
        .store()
        .claims()?
        .into_iter()
        .filter(|(_, record)| is_theirs(record))
        .filter_map(|(_, record)| match record.state.clone() {
            ClaimState::Redeemed(one) if one.has_ended(now) => None,
            ClaimState::Redeemed(one) => Some((record, one, ClaimProgress::Waiting)),
            ClaimState::Confirmed(one) => Some((record, one, ClaimProgress::In)),
            ClaimState::Open => None,
        })
        .collect();
    mine.sort_by(|a, b| a.1.redeemed_at.cmp(&b.1.redeemed_at));
    let (record, redemption, progress) = mine.pop().ok_or_else(unknown)?;
    let doc = load(node, &record.org).map_err(|_| unknown())?;
    let label = match progress {
        ClaimProgress::In => doc.body.member(&record.seat).map(|one| one.label.clone()),
        ClaimProgress::Waiting => doc
            .body
            .seats
            .iter()
            .find(|one| one.id == record.seat)
            .map(|one| one.label.clone()),
    };
    Ok(ClaimStatus {
        state: progress,
        seat: label.ok_or_else(unknown)?,
        org: doc.body.label.clone(),
        pairing_code: redemption.public_key.pairing_code(),
    })
}

/// Whether `email` has a claim link that can still be used or is waiting for the owner: one not yet redeemed and
/// not expired, or one redeemed and not confirmed within `CLAIM_DAYS` of its redeem. Only such an address is
/// admitted, and only to the claim; after that it is nobody again.
pub fn is_claimant(node: &Node, email: &str) -> Result<bool> {
    let email = email.trim().to_lowercase();
    let now = node.now();
    Ok(node
        .store()
        .claims()?
        .iter()
        .filter(|(_, record)| record.email == email)
        .any(|(_, record)| record.is_open(now)))
}

/// A claim a browser has redeemed and the owner has not confirmed yet, as the owner sees it: no address, no key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingClaim {
    pub org: Id,
    pub seat: Id,
    /// The seat's label as the definition has it (its id when the seat has gone).
    pub seat_label: String,
    /// What the browser calls itself.
    pub device_label: String,
    /// The pairing code of the key the browser sent, for the owner to compare with the one it shows the person.
    pub pairing_code: String,
    pub redeemed_at: String,
}

/// The claims waiting for the owner, the oldest first. One whose time ran out is not among them.
pub fn pending(node: &Node) -> Result<Vec<PendingClaim>> {
    let now = node.now();
    let mut waiting: Vec<PendingClaim> = node
        .store()
        .claims()?
        .into_iter()
        .filter_map(|(_, record)| {
            let ClaimState::Redeemed(redemption) = record.state else {
                return None;
            };
            if redemption.has_ended(now) {
                return None;
            }
            let seat_label = load(node, &record.org)
                .ok()
                .and_then(|doc| {
                    doc.body
                        .seats
                        .iter()
                        .find(|one| one.id == record.seat)
                        .map(|one| one.label.clone())
                })
                .unwrap_or_else(|| record.seat.to_string());
            Some(PendingClaim {
                org: record.org,
                seat: record.seat,
                seat_label,
                device_label: redemption.label,
                pairing_code: redemption.public_key.pairing_code(),
                redeemed_at: redemption.redeemed_at,
            })
        })
        .collect();
    waiting.sort_by(|a, b| a.redeemed_at.cmp(&b.redeemed_at));
    Ok(waiting)
}

/// The claim of `seat` in `org` in the state `want` picks, with the digest it is kept under.
fn claim_of(
    node: &Node,
    org: &Id,
    seat: &Id,
    want: impl Fn(&ClaimState) -> bool,
) -> Result<Option<(String, ClaimRecord)>> {
    Ok(node
        .store()
        .claims()?
        .into_iter()
        .find(|(_, record)| &record.org == org && &record.seat == seat && want(&record.state)))
}

/// What a pairing code is compared as: without dashes or spaces, in lower case.
fn plain(code: &str) -> String {
    code.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>()
        .to_lowercase()
}

/// Whether `seat` is a member this node hosts with `key` as one of its devices: the version a signing published.
fn is_hosted_with(doc: &SignedOrg, seat: &Id, key: &PublicKey) -> bool {
    doc.body.member(seat).is_some_and(|member| {
        member.is_hosted()
            && member
                .devices
                .iter()
                .any(|device| &device.public_key == key)
    })
}

/// The owner confirms the claim of `seat`: `pairing` is the code the owner read off the person's screen, and it
/// must be the pairing code of the key the node holds (so a stale list, or a claim that was replaced, cannot be
/// confirmed). The node then makes the seat a member it hosts (`seats::host_seat`, which checks the seat and the key
/// again and keeps the person's address), and only once the root has signed is the claim confirmed. Confirming a
/// claim that is already confirmed answers as the first time did.
pub async fn confirm(node: &Node, org: &Id, seat: &Id, pairing: &str) -> Result<SignedOrg> {
    // The versions first and the write lock after, as every writer of a version takes them.
    let versions = crate::orgs::hold_versions(node, org)?;
    let _guard = node.write_lock().lock().await;
    let now = node.now();
    let doc = load(node, org)?;
    // A claim that waits, or one whose key the seat's member has already: a signing that stopped between the publish
    // and the mark left that one, and its time may have run out since.
    let Some((digest, mut record)) = claim_of(node, org, seat, |state| {
        is_waiting(state, now)
            || matches!(state, ClaimState::Redeemed(redemption)
                if is_hosted_with(&doc, seat, &redemption.public_key))
    })?
    else {
        if claim_of(node, org, seat, |state| {
            matches!(state, ClaimState::Confirmed(_))
        })?
        .is_some()
        {
            return Ok(doc);
        }
        return Err(Error::not_found(format!(
            "no claim of seat {seat} waits in org {org}"
        )));
    };
    let ClaimState::Redeemed(redemption) = record.state.clone() else {
        return Err(unknown());
    };
    if plain(pairing) != plain(&redemption.public_key.pairing_code()) {
        return Err(Error::new(
            ErrorKind::Conflict,
            "that is not the pairing code of the key this claim holds; compare it again on the person's screen",
        ));
    }
    let is_hosted_already = is_hosted_with(&doc, seat, &redemption.public_key);
    let doc = if is_hosted_already {
        doc
    } else {
        let device = Device::new(
            redemption.public_key.device_id(),
            redemption.label.clone(),
            redemption.public_key.clone(),
            Timestamp::parse(&node.now_text())
                .map_err(|error| Error::internal(error.to_string()))?,
        )
        // A claim link is redeemed in a browser, with a key it does not let out; the root signs the version.
        .with_custody(agency_proto::Custody::Browser);
        crate::seats::host_seat_held(node, org, &versions, seat, device, &record.email)?
    };
    record.state = ClaimState::Confirmed(redemption);
    keep_claim(node, &digest, record)?;
    Ok(doc)
}

/// What the owner's client is answered when it confirms a claim: the version that made the seat a member, or, when
/// it is held, the handle of the confirmation that waits for the owner.
#[derive(Debug)]
pub enum ClientConfirmation {
    Signed(Box<SignedOrg>),
    Held(PendingRootAnswer),
}

/// `confirm` for the owner's client. When the root key asks for the owner's presence, the client is not where the
/// owner is present: the confirmation is checked as `confirm` checks it and held as a root change of its own kind
/// (`claimSeat`), which `agency root-sign` names and signs (docs/protocol.md, "Pending root changes"). It is held too
/// while the org takes approvals from the owner's devices: a browser's key may add a seat there, and must not be what
/// brings a person into it, so a device whose key the hardware keeps approves it, or `agency root-sign` signs it.
pub async fn confirm_from_client(
    node: &Node,
    org: &Id,
    seat: &Id,
    pairing: &str,
) -> Result<ClientConfirmation> {
    let doc = load(node, org)?;
    let is_held = crate::pending_root::must_hold(node, &doc) || held_approvals::is_on(node, org);
    if !is_held {
        return confirm(node, org, seat, pairing)
            .await
            .map(|doc| ClientConfirmation::Signed(Box::new(doc)));
    }
    hold_confirmation(node, org, seat, pairing)
        .await
        .map(ClientConfirmation::Held)
}

/// The redeemed claim of `seat` whose key's pairing code is `pairing`, as `confirm` requires it.
fn redeemed_with_pairing(
    node: &Node,
    org: &Id,
    seat: &Id,
    pairing: &str,
) -> Result<(ClaimRecord, Redemption)> {
    let now = node.now();
    let (_, record) = claim_of(node, org, seat, |state| is_waiting(state, now))?
        .ok_or_else(|| Error::not_found(format!("no claim of seat {seat} waits in org {org}")))?;
    let ClaimState::Redeemed(redemption) = record.state.clone() else {
        return Err(unknown());
    };
    if plain(pairing) != plain(&redemption.public_key.pairing_code()) {
        return Err(Error::new(
            ErrorKind::Conflict,
            "that is not the pairing code of the key this claim holds; compare it again on the person's screen",
        ));
    }
    Ok((record, redemption))
}

/// Holds the owner's confirmation of `seat`'s claim. There is at most one for a seat: the
/// same confirmation again answers the same handle, and one for a key the claim no longer holds is replaced.
async fn hold_confirmation(
    node: &Node,
    org: &Id,
    seat: &Id,
    pairing: &str,
) -> Result<PendingRootAnswer> {
    let _guard = node.write_lock().lock().await;
    let (record, redemption) = redeemed_with_pairing(node, org, seat, pairing)?;
    let email = crate::seats::check_email(&record.email)?;
    crate::seats::check_email_is_free(node, &email, org, seat)?;
    if let Some(held) = crate::pending_root::held_claim(node, org, seat)? {
        let is_same_key = matches!(&held.change, RootChange::ClaimSeat { device, .. } if device.public_key == redemption.public_key);
        if is_same_key {
            return Ok(PendingRootAnswer {
                pending: held.id,
                message: waiting_message(),
            });
        }
        crate::pending_root::refuse(node, &held.id)?;
    }
    let doc = load(node, org)?;
    let seat_label = doc
        .body
        .seats
        .iter()
        .find(|one| &one.id == seat)
        .map(|one| one.label.clone())
        .ok_or_else(|| Error::new(ErrorKind::Conflict, "that seat is not in the org any more"))?;
    let device = Device::new(
        redemption.public_key.device_id(),
        redemption.label,
        redemption.public_key,
        Timestamp::parse(&node.now_text()).map_err(|error| Error::internal(error.to_string()))?,
    )
    .with_custody(agency_proto::Custody::Browser);
    let change = RootChange::ClaimSeat {
        seat: seat.clone(),
        seat_label,
        device: Box::new(device),
    };
    match crate::pending_root::hold(node, org, change)? {
        RootAnswer::Pending(answer) => Ok(answer),
        RootAnswer::Signed(_) => Err(Error::internal("a held change was answered as signed")),
    }
}

/// Whether `seat`'s claim still waits, redeemed with `key`, and its address can still become the member's sign-in:
/// what a held confirmation is checked against again when it is signed. Answers that address.
pub(crate) fn can_host(node: &Node, org: &Id, seat: &Id, key: &PublicKey) -> Result<String> {
    let (_, record) = waiting_with(node, org, seat, key)?;
    let email = crate::seats::check_email(&record.email)?;
    crate::seats::check_email_is_free(node, &email, org, seat)?;
    Ok(email)
}

fn no_longer_waits() -> Error {
    Error::bad_request("the claim no longer waits with that device's key")
}

/// `seat`'s claim, redeemed with `key` and not confirmed, whether or not its time has run out, and the digest it is
/// kept under.
fn redeemed_with(
    node: &Node,
    org: &Id,
    seat: &Id,
    key: &PublicKey,
) -> Result<(String, ClaimRecord)> {
    claim_of(
        node,
        org,
        seat,
        |state| matches!(state, ClaimState::Redeemed(redemption) if &redemption.public_key == key),
    )?
    .ok_or_else(no_longer_waits)
}

/// Whether `seat`'s claim is confirmed, and it was redeemed with `key`.
fn is_confirmed_with(node: &Node, org: &Id, seat: &Id, key: &PublicKey) -> Result<bool> {
    Ok(claim_of(
        node,
        org,
        seat,
        |state| matches!(state, ClaimState::Confirmed(redemption) if &redemption.public_key == key),
    )?
    .is_some())
}

/// `seat`'s claim, while it waits redeemed with `key`: `redeemed_with`, and its time has not run out.
fn waiting_with(
    node: &Node,
    org: &Id,
    seat: &Id,
    key: &PublicKey,
) -> Result<(String, ClaimRecord)> {
    let (digest, record) = redeemed_with(node, org, seat, key)?;
    if !is_waiting(&record.state, node.now()) {
        return Err(no_longer_waits());
    }
    Ok((digest, record))
}

/// Once the root has signed a held confirmation, before the version is published: the person's address becomes the
/// member's sign-in.
pub(crate) fn keep_sign_in(node: &Node, org: &Id, seat: &Id, key: &PublicKey) -> Result<()> {
    let (_, record) = waiting_with(node, org, seat, key)?;
    let email = crate::seats::check_email(&record.email)?;
    crate::guests::keep(
        node,
        &crate::guests::Guest::new(&email, org.clone(), seat.clone()),
    )
}

/// Once a held confirmation's version is published: the claim is confirmed. Its time may have run out since the
/// signing checked it (`can_host`) and the version went out: the member is published by then, so the claim is marked
/// all the same, and `confirm` finds it confirmed. A claim the node's own pass marked first is done.
pub fn mark_confirmed(node: &Node, org: &Id, seat: &Id, key: &PublicKey) -> Result<()> {
    let (digest, mut record) = match redeemed_with(node, org, seat, key) {
        Ok(found) => found,
        // The node's own pass (`mark_hosted_claims`) marked it between the publish and this mark: nothing is left to do.
        Err(error) => {
            return if is_confirmed_with(node, org, seat, key)? {
                Ok(())
            } else {
                Err(error)
            }
        }
    };
    let ClaimState::Redeemed(redemption) = record.state.clone() else {
        return Err(unknown());
    };
    record.state = ClaimState::Confirmed(redemption);
    keep_claim(node, &digest, record)
}

/// The node's own pass over the claims, under the write lock every other writer of a claim holds (a signing run, `confirm`,
/// `reject`), so that what it read of a claim is still what is kept when it saves it, and a claim `reject` dropped is not
/// written back. It does two things.
///
/// It marks confirmed the claims of seats that are members this node hosts with the claim's own key, and that are still
/// not marked, each answered as its org and seat: a signing that stopped between the published version and
/// `mark_confirmed` leaves such a claim, whichever way the owner confirmed it, and the claim's end may have passed since,
/// so neither the owner's list nor the person's screen shows it any more. Nobody has to confirm again. A run whose claim
/// this marked first is not failed: `mark_confirmed` takes it as done.
///
/// And it takes the address out of every record whose claim is not open (`ClaimRecord::kept_at`): one that was
/// confirmed before the address was kept only while a claim is open, a link that expired, a redemption that ended. The
/// record stays, without the address, until a new link for the seat replaces it.
pub async fn mark_hosted_claims(node: &Node) -> Result<Vec<(Id, Id)>> {
    let _guard = node.write_lock().lock().await;
    let now = node.now();
    let mut marked = vec![];
    for (digest, record) in node.store().claims()? {
        let mut next = record.clone();
        if let ClaimState::Redeemed(redemption) = &record.state {
            let is_hosted = load(node, &record.org)
                .is_ok_and(|doc| is_hosted_with(&doc, &record.seat, &redemption.public_key));
            if is_hosted {
                next.state = ClaimState::Confirmed(redemption.clone());
                marked.push((record.org.clone(), record.seat.clone()));
            }
        }
        let next = next.kept_at(now);
        if next != record {
            node.store().save_claim(&digest, &next)?;
        }
    }
    Ok(marked)
}

/// The owner refuses the claim of `seat`: the pending claim is dropped, and the link stays spent (a new link is
/// needed). Not found when none waits.
pub async fn reject(node: &Node, org: &Id, seat: &Id) -> Result<()> {
    let _guard = node.write_lock().lock().await;
    let now = node.now();
    let (digest, _) = claim_of(node, org, seat, |state| is_waiting(state, now))?
        .ok_or_else(|| Error::not_found(format!("no claim of seat {seat} waits in org {org}")))?;
    node.store().remove_claim(&digest)
}
