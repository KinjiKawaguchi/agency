//! Root changes held for the owner (docs/protocol.md, "Pending root changes"). A root key that needs the owner's
//! presence holds a checked request and gives it a handle (`202`). The owner sees and signs held changes together
//! with `agency root-sign`. A joiner fetches the signed version by its handle; a member's node catches up.
use crate::change_words::fields_of_sentences;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::unseen;
use agency_proto::clock::{self, Duration};
use agency_proto::device::{DeviceChange, DeviceOp};
use agency_proto::history::HistoryChange;
use agency_proto::invite::{code_from_bytes, JoinRequest};
use agency_proto::org::{printable, Device, OrgDefinition, SignedOrg};
use agency_proto::root_change::{
    waiting_message, PendingRootAnswer, RootAnswer, RootChangeKind, RootChangeRef,
    PENDING_ROOT_DAYS,
};
use agency_proto::{Id, Signed};
use serde::{Deserialize, Serialize};

mod seat_words;
pub(crate) use seat_words::{quoted_label, seat_words};

/// A change someone asked the root to sign, checked and held.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingRootChange {
    /// 32 random bytes as base64url; the only handle to it.
    pub id: String,
    pub org: Id,
    pub received_at: String,
    /// The order it came in among the held changes, so a run signs them in that order even within a second.
    #[serde(default)]
    pub order: u64,
    pub change: RootChange,
    /// The version that carried it, once signed; kept until it expires so a joiner can fetch it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_version: Option<u64>,
    /// The version a run of `agency root-sign` signed it into, written before that version is published: a node that
    /// stops between the version and `signed_version` reads it signed by this, never as waiting to be signed again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signing: Option<SigningMark>,
    /// The approvals from the owner's devices spent on it (`held_approvals`): each one's one-time id and device, written
    /// in the same write as `signing` and before the version is published, so that an approval signs one version at
    /// most, a node that stops in between included.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub approvals: Vec<UsedApproval>,
}

/// An approval from one of the owner's devices that a held change was signed on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsedApproval {
    /// The approval's one-time id (`HeldApproval::once`), never its signature: a P-256 signature has two forms that
    /// both verify, its body one.
    pub once: String,
    /// The approving device's id.
    pub device: Id,
    /// The version it was spent on.
    pub version: u64,
}

/// The version a held change is about to be published in: its number and its digest, so that a version a command
/// writes later under the same number is never taken for it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SigningMark {
    pub version: u64,
    pub digest: String,
}

impl PendingRootChange {
    /// The version that carried it: `signed_version`, or the version its mark names when the store holds that version
    /// with the same digest. `None` while it waits, a mark whose version was never published included.
    /// An error when the version the mark names is kept and cannot be read.
    pub fn signed_in(&self, node: &Node) -> Result<Option<u64>> {
        if self.signed_version.is_some() {
            return Ok(self.signed_version);
        }
        let Some(mark) = self.signing.as_ref() else {
            return Ok(None);
        };
        let kept = node.store().load_org_version(&self.org, mark.version)?;
        Ok(kept.and_then(|kept| (kept.digest() == mark.digest).then_some(mark.version)))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum RootChange {
    Join {
        request: Box<Signed<JoinRequest>>,
    },
    Device {
        change: Box<Signed<DeviceChange>>,
    },
    /// The owner confirmed from a client that `seat` becomes a member this node hosts, with the device of the
    /// person who claimed it (docs/protocol.md, "Claim link"). The seat's label is kept as it was, for the words.
    ClaimSeat {
        seat: Id,
        seat_label: String,
        device: Box<Device>,
    },
    /// A version the agent that holds a unit's key signed, held because it arms or removes more than the delegation
    /// allows (docs/protocol.md, "An agent-held delegation"): the owner signs its body as a version of the root key,
    /// while the newest version is still the one the holder signed after. `changes` is what it does, written by this node
    /// from the difference when it came.
    Unit {
        held: Box<SignedOrg>,
        changes: Vec<String>,
    },
    /// A change of the definition the owner's app asked for (an aim, ...): kept under its own `kind` tag.
    #[serde(untagged)]
    Owner(crate::owner_changes::OwnerChange),
}

/// A join this node asked for, held by the org's root node: where to ask, with which handle, and the
/// definition it checked the invite against.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WaitingJoin {
    pub org: Id,
    pub node: String,
    pub pending: String,
    pub current: SignedOrg,
}

impl PendingRootChange {
    /// What it changes, in words, for the terminal, the desk, and the presence prompt. A label came from
    /// someone else: a control character, or one that could reorder or hide in a line (`is_hidden_char`),
    /// is shown as `?`, so it can neither move the terminal's cursor nor push a name out of the prompt.
    pub fn what(&self) -> String {
        printable(&self.raw_what())
    }

    /// `what`, said over `current`, the version it would be signed after: a claimed seat's label and the unit the person
    /// comes into are read from it, so that one renamed while the change waited is named as it is now.
    pub fn what_in(&self, current: &OrgDefinition) -> String {
        let RootChange::ClaimSeat { seat, device, .. } = &self.change else {
            return self.what();
        };
        let Some(place) = seat_words(current, seat) else {
            return self.what();
        };
        printable(&format!(
            "host {place}, with device {} ({})",
            device.label, device.id
        ))
    }

    /// `as_ref_for_desk`, with its words said over `current` (`what_in`), and, for a version an agent signed, the fields
    /// of its lines (`details_in`).
    pub fn as_ref_in(&self, current: &OrgDefinition) -> RootChangeRef {
        RootChangeRef {
            what: self.what_in(current),
            change_details: self.details_in(current),
            ..self.as_ref_for_desk()
        }
    }

    /// The fields of the lines of a version an agent signed, one for each and in their order, worked out again over
    /// `current`. `None` unless `current` has the number before its own, since a field can say what its sentence does not
    /// (the name of what is removed), and where that gives other sentences than the ones it is held with: the lines stand
    /// alone then. The number is enough: the node took the change over its newest version, and keeps one version of each
    /// number.
    fn details_in(&self, current: &OrgDefinition) -> Option<Vec<HistoryChange>> {
        let RootChange::Unit { held, changes } = &self.change else {
            return None;
        };
        if current.version.checked_add(1) != Some(held.body.version) {
            return None;
        }
        fields_of_sentences(changes, current, &held.body)
    }

    /// How the presence prompt and the terminal name it: `what_in`, and the pairing code of the key it adds or removes:
    /// a joiner's account key, a device's key, the key of a seat's claiming device. A label and an account are the
    /// requester's words, and two devices can share a label, so the owner compares the code with what the other side
    /// shows: "approve this key", not "approve something called iPhone". A removed device's key is looked up in
    /// `current`, the org's definition now; one it no longer lists is named without a code.
    pub fn named(&self, current: &OrgDefinition) -> String {
        let code = match &self.change {
            RootChange::Device { change } => match &change.body.op {
                DeviceOp::Add { device } => Some(device.public_key.pairing_code()),
                DeviceOp::Remove { device } | DeviceOp::Rename { device, .. } => current
                    .device(&change.body.account, device)
                    .map(|(_, listed)| listed.public_key.pairing_code()),
            },
            RootChange::Join { request } => Some(request.body.public_key.pairing_code()),
            RootChange::ClaimSeat { device, .. } => Some(device.public_key.pairing_code()),
            RootChange::Owner(_) | RootChange::Unit { .. } => None,
        };
        let custody = match &self.change {
            RootChange::Device { change } => match &change.body.op {
                DeviceOp::Add { device } => device.custody.map(custody_word),
                DeviceOp::Remove { .. } | DeviceOp::Rename { .. } => None,
            },
            RootChange::Join { .. }
            | RootChange::ClaimSeat { .. }
            | RootChange::Owner(_)
            | RootChange::Unit { .. } => None,
        };
        if let RootChange::Owner(change) = &self.change {
            return change.words(Some(current));
        }
        match (custody, code) {
            (Some(custody), Some(code)) => {
                format!(
                    "{} ({custody} key, pairing code {code})",
                    self.what_in(current)
                )
            }
            (None, Some(code)) => format!("{} (pairing code {code})", self.what_in(current)),
            (_, None) => self.what_in(current),
        }
    }

    fn raw_what(&self) -> String {
        match &self.change {
            RootChange::Join { request } => {
                format!(
                    "add member {} ({})",
                    request.body.account, request.body.label
                )
            }
            RootChange::Device { change } => match &change.body.op {
                DeviceOp::Add { device } => {
                    format!("add device {} for {}", device.label, change.body.account)
                }
                DeviceOp::Remove { device } => {
                    format!("remove device {device} of {}", change.body.account)
                }
                DeviceOp::Rename { device, label } => {
                    format!(
                        "rename device {device} of {} to {label}",
                        change.body.account
                    )
                }
            },
            RootChange::ClaimSeat {
                seat,
                seat_label,
                device,
            } => seat_words::unplaced_claim(seat, seat_label, device),
            RootChange::Unit { held, changes } => format!(
                "sign what the agent {} changed in unit {}: {}",
                held.signer,
                held.unit.as_ref().map_or("?", |unit| unit.as_str()),
                changes.join("; ")
            ),
            RootChange::Owner(change) => change.words(None),
        }
    }

    /// What a notification names the change by: 16 hex digits of SHA-256("agency/push-id/v1" || handle). The
    /// handle itself is how a joiner fetches its version, so it never goes to a push service, and the derivation
    /// is its own, so the id shares nothing with the key the store keeps the change under.
    pub fn notice_id(&self) -> String {
        notice_id_of(&self.id)
    }

    /// The account the change is for: the joiner, or the member whose device it is.
    pub fn account(&self) -> &Id {
        account_of(&self.change)
    }

    fn is_expired(&self, node: &Node) -> bool {
        let end = clock::parse(&self.received_at).map(|at| at + Duration::days(PENDING_ROOT_DAYS));
        end.is_none_or(|end| end <= node.now())
    }

    pub fn as_ref_for_desk(&self) -> RootChangeRef {
        let (kind, label, device) = match &self.change {
            RootChange::Owner(change) => (change.kind(), None, None),
            RootChange::Join { request } => (
                RootChangeKind::AddMember,
                Some(request.body.label.clone()),
                None,
            ),
            RootChange::Device { change } => match &change.body.op {
                DeviceOp::Add { device } => (
                    RootChangeKind::AddDevice,
                    Some(device.label.clone()),
                    Some(device.id.clone()),
                ),
                DeviceOp::Remove { device } => {
                    (RootChangeKind::RemoveDevice, None, Some(device.clone()))
                }
                DeviceOp::Rename { device, label } => (
                    RootChangeKind::RenameDevice,
                    Some(label.clone()),
                    Some(device.clone()),
                ),
            },
            RootChange::ClaimSeat { device, .. } => (
                RootChangeKind::ClaimSeat,
                Some(device.label.clone()),
                Some(device.id.clone()),
            ),
            RootChange::Unit { .. } => (RootChangeKind::UnitChange, None, None),
        };
        let (key, key_custody) = match &self.change {
            RootChange::Join { request } => (Some(request.body.public_key.clone()), None),
            RootChange::Device { change } => match &change.body.op {
                DeviceOp::Add { device } => (Some(device.public_key.clone()), device.custody),
                DeviceOp::Remove { .. } | DeviceOp::Rename { .. } => (None, None),
            },
            RootChange::ClaimSeat { device, .. } => {
                (Some(device.public_key.clone()), device.custody)
            }
            RootChange::Owner(_) | RootChange::Unit { .. } => (None, None),
        };
        let desk = match &self.change {
            RootChange::Owner(change) => change.desk(),
            RootChange::Join { .. }
            | RootChange::Device { .. }
            | RootChange::ClaimSeat { .. }
            | RootChange::Unit { .. } => crate::owner_changes::DeskFields::default(),
        };
        let (unit, after, changes) = match &self.change {
            RootChange::Unit { held, changes } => (
                held.unit.clone(),
                Some(held.body.version.saturating_sub(1)),
                changes.iter().map(|one| printable(one)).collect(),
            ),
            _ => (desk.unit, None, vec![]),
        };
        RootChangeRef {
            id: self.id.clone(),
            org: self.org.clone(),
            kind,
            member: self.account().clone(),
            label,
            device,
            key,
            key_custody,
            team: desk.team,
            epic: desk.epic,
            kpi: desk.kpi,
            replaces: desk.replaces,
            unit,
            after,
            changes,
            change_details: None,
            value: desk.value,
            by: desk.by,
            weekly_budget_usd: desk.weekly_budget_usd,
            custody: desk.custody,
            new_kpi: desk.new_kpi,
            what: self.what(),
            received_at: self.received_at.clone(),
        }
    }
}

/// `PendingRootChange::notice_id` of the change whose handle is `handle`.
pub(crate) fn notice_id_of(handle: &str) -> String {
    let text = format!("agency/push-id/v1{handle}");
    agency_proto::digest::sha256_hex(text.as_bytes())[..16].to_owned()
}

/// The account a change is for: the joiner, the member whose device it is, or the seat that becomes a member.
fn account_of(change: &RootChange) -> &Id {
    match change {
        RootChange::Join { request } => &request.body.account,
        RootChange::Device { change } => &change.body.account,
        RootChange::ClaimSeat { seat, .. } => seat,
        RootChange::Owner(change) => change.by(),
        RootChange::Unit { held, .. } => &held.signer,
    }
}

/// Whether a change is one the owner's app asked for, which have a limit of their own (`MOST_HELD_AIMS_PER_ORG`).
fn is_aim(change: &RootChange) -> bool {
    matches!(change, RootChange::Owner(_))
}

/// The confirmation of `seat`'s claim that waits for the owner, if one does: there is at most one for a seat.
pub(crate) fn held_claim(node: &Node, org: &Id, seat: &Id) -> Result<Option<PendingRootChange>> {
    Ok(waiting(node)?.into_iter().find(|one| {
        &one.org == org
            && matches!(&one.change, RootChange::ClaimSeat { seat: held, .. } if held == seat)
    }))
}

/// The most changes one presence prompt signs: every one of them is named in its words.
pub const MOST_PER_PROMPT: usize = 3;

/// The most changes held at once for one account in one org: more wait for these to be signed or to expire. Aim changes
/// are not counted here.
pub const MOST_HELD_PER_ACCOUNT: usize = 5;

/// The most changes the owner's app asked for (aims, targets) held at once in one org, together. They have a limit of
/// their own, so that a local process that the node serves as its owner can fill these places and not the
/// `MOST_HELD_PER_ACCOUNT` that a join or a device change needs.
pub const MOST_HELD_AIMS_PER_ORG: usize = 10;

/// Whether the root's node must hold a change for the owner instead of signing it now: its root key asks
/// for presence, or for a passphrase. A root that is still the account key signs without asking.
pub(crate) fn must_hold(node: &Node, current: &SignedOrg) -> bool {
    let root = &current.body.root.public_key;
    node.root_keys().asks_for(&current.body.org, root) && root != &node.key().public()
}

/// Holds a checked change and answers with its handle.
pub(crate) fn hold(node: &Node, org: &Id, change: RootChange) -> Result<RootAnswer> {
    let account = account_of(&change).clone();
    let waiting_here = waiting(node)?;
    if is_aim(&change) {
        let held_aims = waiting_here
            .iter()
            .filter(|one| &one.org == org && is_aim(&one.change))
            .count();
        if held_aims >= MOST_HELD_AIMS_PER_ORG {
            return Err(Error::new(
                ErrorKind::Conflict,
                "too many changes from the owner's app wait for the owner's signature",
            ));
        }
    } else {
        let held_for = waiting_here
            .iter()
            .filter(|one| &one.org == org && !is_aim(&one.change) && one.account() == &account)
            .count();
        if held_for >= MOST_HELD_PER_ACCOUNT {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!(
                    "{MOST_HELD_PER_ACCOUNT} changes for {account} already wait for the owner of {org}"
                ),
            ));
        }
    }
    let id = format!(
        "{}{}",
        code_from_bytes(node.random()),
        code_from_bytes(node.random())
    );
    let last = node
        .store()
        .pending_roots()?
        .iter()
        .map(|one| one.order)
        .max();
    node.store().put_pending_root(&PendingRootChange {
        id: id.clone(),
        org: org.clone(),
        received_at: node.now_text(),
        order: last.map_or(1, |last| last + 1),
        change,
        signed_version: None,
        signing: None,
        approvals: vec![],
    })?;
    Ok(RootAnswer::Pending(PendingRootAnswer {
        pending: id,
        message: waiting_message(),
    }))
}

/// The changes that wait for the owner, oldest first; expired ones are dropped on the way.
pub fn waiting(node: &Node) -> Result<Vec<PendingRootChange>> {
    let mut all = node.store().pending_roots()?;
    all.sort_by_key(|one| one.order);
    let mut kept = vec![];
    for one in all {
        if one.is_expired(node) {
            crate::invites::release_held_invite(node, &one)?;
            node.store().remove_pending_root(&one.id)?;
        } else if one.signed_in(node)?.is_none() {
            kept.push(one);
        }
    }
    Ok(kept)
}

/// Drops a held change unsigned; a join's invite can be used again.
pub fn refuse(node: &Node, id: &str) -> Result<()> {
    let mut waiting = None;
    for one in node.store().pending_roots()? {
        if one.id == id && one.signed_in(node)?.is_none() {
            waiting = Some(one);
            break;
        }
    }
    let held = waiting.ok_or_else(|| Error::not_found(format!("no held change {id}")))?;
    crate::invites::release_held_invite(node, &held)?;
    node.store().remove_pending_root(id)
}

/// The answer to a joiner asking for its held join by handle: still pending, or the version that signed it.
/// Anything else, an unknown handle included, is not found.
pub fn join_answer(node: &Node, org: &Id, id: &str) -> Result<RootAnswer> {
    let held = node
        .store()
        .pending_roots()?
        .into_iter()
        .find(|one| &one.org == org && one.id == id && !one.is_expired(node))
        .filter(|one| matches!(one.change, RootChange::Join { .. }));
    let Some(held) = held else {
        return Err(unseen::refused(format!(
            "no held join of {org} with that handle"
        )));
    };
    match held.signed_in(node)? {
        None => Ok(RootAnswer::Pending(PendingRootAnswer {
            pending: held.id,
            message: waiting_message(),
        })),
        Some(version) => node
            .store()
            .load_org_version(org, version)?
            .map(|doc| RootAnswer::Signed(Box::new(doc)))
            .ok_or_else(|| Error::new(ErrorKind::NotFound, "not found")),
    }
}

/// Marks a held change signed by `version`, or drops it when it could not be signed any more.
pub(crate) fn settle(node: &Node, held: &PendingRootChange, version: Option<u64>) -> Result<()> {
    match version {
        Some(version) => node.store().put_pending_root(&PendingRootChange {
            signed_version: Some(version),
            ..held.clone()
        }),
        None => {
            crate::invites::release_held_invite(node, held)?;
            node.store().remove_pending_root(&held.id)
        }
    }
}

/// What one `agency root-sign` run did in one org.
#[derive(Debug, Default)]
pub struct SignRun {
    /// Each held change and the version that carried it.
    pub signed: Vec<(PendingRootChange, SignedOrg)>,
    /// Each held change that could not be signed any more, and why (the member left, the device was
    /// revoked, the joiner is in by now).
    pub dropped: Vec<(PendingRootChange, String)>,
    /// Each held change this node may not sign, and why: it stays held, for a node that may (`cannot_sign_here`).
    pub waiting: Vec<(PendingRootChange, &'static str)>,
}

/// How a prompt names where a key it adds is kept.
fn custody_word(custody: agency_proto::Custody) -> &'static str {
    match custody {
        agency_proto::Custody::Hardware => "hardware",
        agency_proto::Custody::Browser => "browser",
        agency_proto::Custody::File => "file",
    }
}

/// The words of the presence prompt for `held`: how many, the org, and every one of them (at most
/// `MOST_PER_PROMPT`), so that one press never approves something the prompt did not name.
pub fn purpose_of(current: &OrgDefinition, held: &[PendingRootChange]) -> String {
    let org = &current.org;
    let named: Vec<String> = held.iter().map(|one| one.named(current)).collect();
    format!(
        "Sign {} change{} for {org}: {}",
        held.len(),
        if held.len() == 1 { "" } else { "s" },
        named.join(", ")
    )
}

/// Signs, in one run after one presence prompt, the held changes of `org` whose handles are `ids` (the ones
/// the owner was shown), each as its own version, in the order they came.
pub async fn sign_held(node: &Node, org: &Id, ids: &[String]) -> Result<SignRun> {
    if ids.len() > MOST_PER_PROMPT {
        return Err(Error::bad_request(format!(
            "one prompt signs at most {MOST_PER_PROMPT} changes, each named"
        )));
    }
    let _versions = crate::orgs::hold_versions(node, org)?;
    let _guard = node.write_lock().lock().await;
    let held: Vec<PendingRootChange> = waiting(node)?
        .into_iter()
        .filter(|one| &one.org == org && ids.contains(&one.id))
        .collect();
    let current = crate::orgs::load(node, org)?;
    if !crate::orgs::is_root(node, &current) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("this node does not hold the root key of org {org}"),
        ));
    }
    if held.is_empty() {
        return Ok(SignRun::default());
    }
    let (held, waiting): (Vec<PendingRootChange>, Vec<PendingRootChange>) = held
        .into_iter()
        .partition(|one| cannot_sign_here(node, &current, one).is_none());
    let waiting: Vec<(PendingRootChange, &'static str)> = waiting
        .into_iter()
        .filter_map(|one| cannot_sign_here(node, &current, &one).map(|why| (one, why)))
        .collect();
    if held.is_empty() {
        return Ok(SignRun {
            waiting,
            ..SignRun::default()
        });
    }
    let mut run = run_signatures(node, &current, &held, &|_| Ok(()))?;
    run.waiting = waiting;
    publish_run(node, org, &run, None)?;
    Ok(run)
}

/// The approval a run of one change is signed on: written with the change's signing mark (`UsedApproval`).
#[derive(Clone, Debug)]
pub(crate) struct ApprovalSpent {
    pub once: String,
    pub device: Id,
}

/// Publishes what a run signed, each change in turn: its mark (and the approval it was signed on, if any) first, then the
/// version, then the change settled; then drops what the run dropped.
pub(crate) fn publish_run(
    node: &Node,
    org: &Id,
    run: &SignRun,
    approval: Option<&ApprovalSpent>,
) -> Result<()> {
    for (one, doc) in &run.signed {
        // A claim's sign-in is kept before its version is published, as `host_seat` does; the claim is marked confirmed
        // only once the version is out, so a failure in between leaves what `claims::confirm` recognises and marks.
        let claimed = match &one.change {
            RootChange::ClaimSeat { seat, device, .. } => Some((seat, &device.public_key)),
            _ => None,
        };
        if let Some((seat, key)) = claimed {
            crate::claims::keep_sign_in(node, org, seat, key)?;
        }
        // The mark goes first: a node that stops after the version is out and before `settle` reads the change as
        // signed, and does not list it to be signed a second time (AppliedOnce in spec/owner-changes). The approval is
        // spent in the same write, so that it never signs a second version (ApprovalOnce).
        let spent = approval.map(|approval| UsedApproval {
            once: approval.once.clone(),
            device: approval.device.clone(),
            version: doc.body.version,
        });
        let marked = PendingRootChange {
            signing: Some(SigningMark {
                version: doc.body.version,
                digest: doc.digest(),
            }),
            approvals: one.approvals.iter().cloned().chain(spent).collect(),
            ..one.clone()
        };
        node.store().put_pending_root(&marked)?;
        crate::orgs::publish(node, doc)?;
        settle(node, &marked, Some(doc.body.version))?;
        if let Some((seat, key)) = claimed {
            crate::claims::mark_confirmed(node, org, seat, key)?;
        }
    }
    for (one, _) in &run.dropped {
        settle(node, one, None)?;
    }
    Ok(())
}

/// Why this node may not sign a held change, or `None` when it may. A change that adds or removes a key kept better than
/// the key that signed it (key custody) is held so that only the root's presence approves it, so it is signed only where
/// signing asks the platform for presence (a keychain root key, not the account key and not a key in a file), whatever
/// else this node signs without it (RED-55). Elsewhere it waits, and the owner is told where it can be signed.
pub fn cannot_sign_here(
    node: &Node,
    current: &SignedOrg,
    one: &PendingRootChange,
) -> Option<&'static str> {
    let why = match &one.change {
        RootChange::Device { change } => agency_proto::device::custody_needs_presence(&current.body, change)
            .map(|_| {
                "it adds or removes a key held apart from files, which is signed only after the platform's presence check, \
                 and this node signs its root versions without one: sign it where the org's root key is in the keychain"
            }),
        // A browser key must never widen who writes to agents: the same presence as a device's custody.
        RootChange::Owner(change) => change.needs_presence(&current.body).then_some(
            "it lets browsers write to a team's agents, which is signed only after the platform's presence check, and \
             this node signs its root versions without one: sign it where the org's root key is in the keychain",
        ),
        RootChange::Join { .. } | RootChange::ClaimSeat { .. } | RootChange::Unit { .. } => None,
    };
    why.filter(|_| !must_hold(node, current))
}

/// Signs each of `held` as its own version after `current`, in order, with the root key: one presence prompt for the run
/// when the key asks one. `vet` sees each body before it is signed, and its refusal stops the run, unsigned.
pub(crate) fn run_signatures(
    node: &Node,
    current: &SignedOrg,
    held: &[PendingRootChange],
    vet: &dyn Fn(&agency_proto::OrgDefinition) -> Result<()>,
) -> Result<SignRun> {
    let org = &current.body.org;
    let key = current.body.root.public_key.clone();
    run_signatures_with(node, current, held, vet, &|work| {
        if key == node.key().public() {
            let account = |text: &[u8]| Ok(node.key().sign(text));
            work(&account)
        } else {
            node.root_keys()
                .with_signer(org, &key, &purpose_of(&current.body, held), work)
        }
    })
}

/// The work of one run of signatures, done with the root key's signer.
type SigningWork<'a> = dyn FnMut(&crate::ports::RootSigner) -> std::result::Result<(), String> + 'a;

/// `run_signatures`, with the signer of the root key got by `unlock`, which hands it to the run's work.
pub(crate) fn run_signatures_with(
    node: &Node,
    current: &SignedOrg,
    held: &[PendingRootChange],
    vet: &dyn Fn(&agency_proto::OrgDefinition) -> Result<()>,
    unlock: &dyn Fn(&mut SigningWork) -> std::result::Result<(), String>,
) -> Result<SignRun> {
    let org = &current.body.org;
    let mut run = SignRun::default();
    let mut unreadable = None;
    let mut refused = None;
    let mut work = |sign: &crate::ports::RootSigner| -> std::result::Result<(), String> {
        let mut doc = current.clone();
        // The addresses that claims signed earlier in this run make a sign-in: their records are kept only after the
        // run, so a later claim for the same address is checked against these too.
        let mut taken: Vec<String> = vec![];
        for one in held {
            let next = next_body(node, &doc, one, &taken);
            if let Err(error) = next.as_ref().map_or(Ok(()), |(body, _)| vet(body)) {
                let why = error.message.clone();
                refused = Some(error);
                return Err(why);
            }
            let next = next.and_then(|(body, address)| {
                crate::orgs::sign_by(node, body, sign).map(|signed| (signed, address))
            });
            match next {
                Ok((signed, address)) => {
                    doc = signed.clone();
                    taken.extend(address);
                    run.signed.push((one.clone(), signed));
                }
                Err(error) if error.kind == ErrorKind::Forbidden => return Err(error.message),
                // A file the check could not read decides nothing about the change: the run stops, and every change
                // stays held, rather than one being dropped for what this node failed to read.
                Err(error) if error.kind == ErrorKind::Internal => {
                    let why = error.message.clone();
                    unreadable = Some(error);
                    return Err(why);
                }
                Err(error) => run.dropped.push((one.clone(), error.message)),
            }
        }
        Ok(())
    };
    let answer = unlock(&mut work);
    if let Some(error) = unreadable.or(refused) {
        return Err(error);
    }
    answer.map_err(|why| {
        Error::new(
            ErrorKind::Forbidden,
            format!("the root key of {org} did not sign: {why}"),
        )
    })?;
    Ok(run)
}

/// The version a held change makes after `doc`, checked again against it: as it was when it came, for its
/// time, and against what the org is now, for everything else.
/// For a claim, also the address that becomes the member's sign-in; `taken` are those claims signed earlier in the
/// same run make one.
fn next_body(
    node: &Node,
    doc: &SignedOrg,
    held: &PendingRootChange,
    taken: &[String],
) -> Result<(agency_proto::OrgDefinition, Option<String>)> {
    match &held.change {
        RootChange::Join { request } => {
            let record = crate::invites::held_invite(node, &request.body)?
                .ok_or_else(|| Error::bad_request("its invite is no longer held for it"))?;
            // The owner withdrew the invite after the join was held: the join is refused, as the owner's own refusal
            // would, and signs nothing. The invite stays withdrawn.
            if record.withdrawn {
                return Err(Error::bad_request("its invite was withdrawn"));
            }
            crate::invites::joined_body(node, doc, &request.body, &record).map(|body| (body, None))
        }
        RootChange::Device { change } => {
            let received = clock::parse(&held.received_at)
                .ok_or_else(|| Error::bad_request("a held change without a time"))?;
            crate::devices::changed_body(node, doc, change, received).map(|body| (body, None))
        }
        RootChange::ClaimSeat { seat, device, .. } => {
            let org = &doc.body.org;
            let address = crate::claims::can_host(node, org, seat, &device.public_key)?;
            if taken.contains(&address) {
                return Err(Error::new(
                    ErrorKind::Conflict,
                    "its address becomes the sign-in of another member in this run",
                ));
            }
            let mut body = agency_proto::OrgDefinition::successor_of(doc, node.now_text());
            crate::seats::host_in(&mut body, org, seat, device.as_ref().clone())?;
            crate::capabilities::check_before_signing(node, &doc.body, &body)?;
            Ok((body, Some(address)))
        }
        RootChange::Unit { held, .. } => {
            crate::unit_versions::held_body(node, doc, held).map(|body| (body, None))
        }
        RootChange::Owner(change) => change.next_body(node, doc).map(|body| (body, None)),
    }
}

#[cfg(test)]
mod tests;
