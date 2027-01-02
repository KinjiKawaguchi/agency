//! The owner's device approves a change the root's node holds (docs/protocol.md, "An approval of a held change"). The
//! root key stays on this node: one of the owner's devices signs an approval of one held change, by its handle and the
//! digest of its fields (`agency_proto::held_approval`), and this node signs that change with the root key, as `agency
//! root-sign` does for one change, once it took the approval.
//!
//! The node decides, under the lock of the org's versions and the write lock, at the moment it signs:
//! - the owner turned approvals on for the org at this node's terminal (`agency root-approvals`), and the root key signs
//!   without asking for presence: an approval stands in for the owner at the terminal, never for the keychain's prompt;
//! - the change waits, as this node holds it, and its kind is one the node's table lets a device approve, with the custody
//!   the table asks (`held_approval::rank_needed`) and the custody the version itself asks
//!   (`root_approval::approval_custody_needed`, over the very body it signs);
//! - the approval names this org, root, account, newest version, handle and the digest of the change's fields, is by a
//!   listed, unrevoked device of the root's account, is in its time, and was not spent on this change already.
//!
//! The approval is spent in the same write as the change's signing mark, before the version is published
//! (`pending_root::publish_run`), so that it signs one version at most, a node that stops in between included. At most
//! `MOST_APPROVALS_PER_MINUTE` approvals of an org are looked at in a minute, and each refused one is written to the node's
//! journal with its reason and the device's id, never with its bytes.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::pending_root::{
    self, fails, waiting, ApprovalSpent, OnUnread, PendingRootChange, Standing,
};
use agency_proto::held_approval::{
    check_held_approval, rank_needed, HeldApproval, HeldApprovalTerms, HeldApprovalUsed,
    HeldApproved,
};
use agency_proto::org::{Custody, OrgDefinition, SignedOrg};
use agency_proto::root_approval::approval_custody_needed;
use agency_proto::{Id, Signed};

/// The most approvals of one org the node looks at in a minute, taken or refused.
pub const MOST_APPROVALS_PER_MINUTE: usize = 6;

/// The journal's event of the approvals the node refuses or signs on.
pub const EVENT: &str = "held-approval";

/// Whether the owner turned approvals on for `org` at this node's terminal.
pub fn is_on(node: &Node, org: &Id) -> bool {
    node.config().root_approvals.contains(org)
}

/// Turns approvals of `org`'s held changes on or off. On only where this node holds the org's root key and that key signs
/// without asking for presence: a key that asks would stop every approval at a prompt nobody is at the terminal for.
pub fn set(node: &Node, org: &Id, is_on: bool) -> Result<()> {
    if is_on {
        let current = crate::orgs::load(node, org)?;
        if !crate::orgs::is_root(node, &current) {
            return Err(Error::new(
                ErrorKind::Forbidden,
                format!("this node does not hold the root key of org {org}"),
            ));
        }
        if asks_for_presence(node, &current) {
            return Err(Error::new(ErrorKind::Conflict, ASKS_FOR_PRESENCE));
        }
    }
    node.update_config(|config| {
        config.root_approvals.retain(|one| one != org);
        if is_on {
            config.root_approvals.push(org.clone());
        }
    })
}

pub(crate) const ASKS_FOR_PRESENCE: &str =
    "the root key asks for the owner's presence at each signature, so a device's approval \
     cannot stand in for it: sign at the terminal with `agency root-sign`";

/// Whether the root key of `current` asks for presence (or a passphrase) when it signs.
fn asks_for_presence(node: &Node, current: &SignedOrg) -> bool {
    let root = &current.body.root.public_key;
    root != &node.key().public() && node.root_keys().asks_for(&current.body.org, root)
}

/// What a client reads before a device approves the held change `handle` of `org`.
pub fn terms(node: &Node, org: &Id, handle: &str) -> Result<HeldApprovalTerms> {
    let current = signable_org(node, org)?;
    let held = waiting_change(node, org, handle)?;
    rank_needed(&current.body, &held.as_ref_for_desk()).ok_or_else(never_approved)?;
    let change = held.as_ref_in(&current.body);
    let custody = rank_needed(&current.body, &change).ok_or_else(never_approved)?;
    Ok(HeldApprovalTerms {
        org: org.clone(),
        root: current.body.root.public_key.clone(),
        account: current.body.root.account.clone(),
        after: current.body.version,
        after_digest: current.digest(),
        custody,
        change,
    })
}

/// Takes an approval of the held change `handle` of `org` and signs the change on it, as its own version. A refusal is
/// written to the journal with its reason and the approving device's id.
pub async fn approve(
    node: &Node,
    org: &Id,
    handle: &str,
    signed: &Signed<HeldApproval>,
) -> Result<HeldApproved> {
    if !node.take_approval(org, MOST_APPROVALS_PER_MINUTE) {
        let error = Error::new(
            ErrorKind::TooMany,
            "too many approvals for this org in the last minute; try again in a minute",
        );
        note_refused(node, org, &signed.signer, &error);
        return Err(error);
    }
    let answer = approve_held(node, org, handle, signed).await;
    if let Err(error) = &answer {
        note_refused(node, org, &signed.signer, error);
    }
    answer
}

async fn approve_held(
    node: &Node,
    org: &Id,
    handle: &str,
    signed: &Signed<HeldApproval>,
) -> Result<HeldApproved> {
    let _versions = crate::orgs::hold_versions(node, org)?;
    let _guard = node.write_lock().lock().await;
    let current = signable_org(node, org)?;
    let held = waiting_change(node, org, handle)?;
    if held
        .approvals
        .iter()
        .any(|used| used.once == signed.body.once)
    {
        return Err(Error::new(
            ErrorKind::Conflict,
            "this approval was used already",
        ));
    }
    // The kind is asked first: working out the fields of a version's lines, under the lock, is for a change that a device
    // may approve.
    rank_needed(&current.body, &held.as_ref_for_desk()).ok_or_else(never_approved)?;
    let change = held.as_ref_in(&current.body);
    let needed = rank_needed(&current.body, &change).ok_or_else(never_approved)?;
    let device = check_held_approval(&current, &change, signed, node.now())
        .map_err(|why| Error::new(ErrorKind::Unauthorized, why))?;
    let custody = device.custody();
    check_rank(custody, needed)?;
    let vet = |body: &OrgDefinition| -> Result<()> {
        let past = crate::org_past::past_for(node, &current, body)?;
        let needed = approval_custody_needed(&current.body, body, &past)
            .map_err(|why| Error::new(ErrorKind::Forbidden, why.to_string()))?;
        check_rank(custody, needed)
    };
    let run = pending_root::run_signatures(node, &current, std::slice::from_ref(&held), &vet)?;
    let spent = ApprovalSpent {
        once: signed.body.once.clone(),
        device: device.id.clone(),
    };
    pending_root::publish_run(node, org, &run, Some(&spent))?;
    if let Some((_, why)) = run.dropped.first() {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("the change no longer holds, and was dropped: {why}"),
        ));
    }
    let (_, doc) = run.signed.first().ok_or_else(|| {
        Error::new(
            ErrorKind::Internal,
            "the run signed nothing and dropped nothing",
        )
    })?;
    node.journal().info(
        EVENT,
        &format!(
            "signed held change of {org} as version {} on the approval of device {}",
            doc.body.version, device.id
        ),
    );
    Ok(HeldApproved {
        org: org.clone(),
        version: doc.body.version,
    })
}

/// The org, when this node may sign its held changes on an approval: approvals are on, this node holds the root key, and
/// the key signs without asking for presence.
pub(crate) fn signable_org(node: &Node, org: &Id) -> Result<SignedOrg> {
    if !is_on(node, org) {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!(
                "the owner has not turned approvals from devices on for {org} (agency root-approvals)"
            ),
        ));
    }
    let current = crate::orgs::load(node, org)?;
    if !crate::orgs::is_root(node, &current) {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("this node does not hold the root key of org {org}"),
        ));
    }
    if asks_for_presence(node, &current) {
        return Err(Error::new(ErrorKind::Conflict, ASKS_FOR_PRESENCE));
    }
    Ok(current)
}

/// The change of `org` that waits under `handle`, as this node holds it.
fn waiting_change(node: &Node, org: &Id, handle: &str) -> Result<PendingRootChange> {
    waiting(node)?
        .into_iter()
        .find(|one| &one.org == org && one.id == handle)
        .ok_or_else(|| Error::not_found(format!("no held change of {org} with that handle")))
}

fn never_approved() -> Error {
    Error::new(
        ErrorKind::Forbidden,
        "this kind of change is never signed on a device's approval: sign it at the terminal with `agency root-sign`",
    )
}

/// Refused unless a device of `custody` may approve what needs `needed`.
pub(crate) fn check_rank(custody: Custody, needed: Custody) -> Result<()> {
    if custody.rank() >= needed.rank() {
        return Ok(());
    }
    Err(Error::new(
        ErrorKind::Forbidden,
        format!(
            "this change is approved only from a device whose key is kept as {}",
            custody_word(needed)
        ),
    ))
}

fn custody_word(custody: Custody) -> &'static str {
    match custody {
        Custody::Hardware => "hardware",
        Custody::Browser => "a browser's or hardware",
        Custody::File => "a file",
    }
}

/// Writes a refused approval: the org, the device it names and the reason, never its bytes.
fn note_refused(node: &Node, org: &Id, device: &Id, error: &Error) {
    node.journal().warn(
        EVENT,
        &format!(
            "refused an approval of a held change of {org} from device {device}: {}",
            error.message
        ),
    );
}

/// The held changes this node signed on an approval within the time it keeps them (`PENDING_ROOT_DAYS` after they came),
/// oldest first: what the owner's other devices are shown.
pub fn used(node: &Node) -> Result<Vec<HeldApprovalUsed>> {
    let mut used = vec![];
    for one in in_order(node)? {
        if one.is_expired(node) {
            continue;
        }
        let desk = one.as_ref_for_desk();
        let spent = spent_on(node, &one, &mut fails)?;
        used.extend(spent.into_iter().map(|spent| HeldApprovalUsed {
            org: one.org.clone(),
            id: one.id.clone(),
            device: spent.device,
            version: spent.version,
            kind: desk.kind,
            what: desk.what.clone(),
        }));
    }
    Ok(used)
}

/// An approval that a held change was signed on, or may have been.
pub(crate) struct Spent {
    pub device: Id,
    pub version: u64,
    /// Whether the version was signed. Not known while that version cannot be read.
    pub is_known: bool,
}

/// The changes that an approval was spent on, oldest first, each with what it was spent on. `on_unread` takes a version
/// that cannot be read.
pub(crate) fn spent(
    node: &Node,
    on_unread: OnUnread<'_>,
) -> Result<Vec<(PendingRootChange, Vec<Spent>)>> {
    let mut all = vec![];
    for one in in_order(node)? {
        let spent = spent_on(node, &one, on_unread)?;
        all.push((one, spent));
    }
    Ok(all)
}

fn in_order(node: &Node) -> Result<Vec<PendingRootChange>> {
    let mut all = node.store().pending_roots()?;
    all.sort_by_key(|one| one.order);
    Ok(all)
}

fn spent_on(node: &Node, one: &PendingRootChange, on_unread: OnUnread<'_>) -> Result<Vec<Spent>> {
    let (version, is_known) = match one.standing(node, on_unread)? {
        Standing::Waits => return Ok(vec![]),
        Standing::Signed(version) => (version, true),
        Standing::Unknown(version) => (version, false),
    };
    let in_it = one
        .approvals
        .iter()
        .filter(|spent| spent.version == version);
    Ok(in_it
        .map(|spent| Spent {
            device: spent.device.clone(),
            version,
            is_known,
        })
        .collect())
}
