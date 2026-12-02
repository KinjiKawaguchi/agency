//! Root changes held for the owner (docs/protocol.md, "Pending root changes"). When the root key needs the
//! owner's presence, a root's node never signs because someone else asked (a join, a device change): it
//! checks the request as before, holds it, and answers `202` with a handle. The owner sees every held change
//! and signs them in one run (`agency root-sign`), after one presence prompt that names them. A joiner keeps
//! its handle and fetches the signed version with it; a member's node takes it by catch-up.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::unseen;
use agency_proto::clock::{self, Duration};
use agency_proto::device::{DeviceChange, DeviceOp};
use agency_proto::invite::{code_from_bytes, JoinRequest};
use agency_proto::org::{Device, OrgDefinition, SignedOrg};
use agency_proto::root_change::{
    waiting_message, PendingRootAnswer, RootAnswer, RootChangeKind, RootChangeRef,
    PENDING_ROOT_DAYS,
};
use agency_proto::{Id, Signed};
use serde::{Deserialize, Serialize};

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
    /// The owner's app states that `team`'s plan aims `epic` at `kpi`, or, with `replaces`, moves the aim from that KPI
    /// to `kpi` (docs/protocol.md, "An aim, from the owner's client"). `by` is the owner who asked.
    SetAim {
        by: Id,
        team: Id,
        epic: String,
        kpi: Id,
        replaces: Option<Id>,
    },
    /// The owner's app takes the aim of `epic` at `kpi` out of `team`'s plan.
    ClearAim {
        by: Id,
        team: Id,
        epic: String,
        kpi: Id,
    },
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

    /// How the presence prompt and the terminal name it: `what`, and the pairing code of the key it adds or removes:
    /// a joiner's account key, a device's key, the key of a seat's claiming device. A label and an account are the
    /// requester's words, and two devices can share a label, so the owner compares the code with what the other side
    /// shows: "approve this key", not "approve something called iPhone". A removed device's key is looked up in
    /// `current`, the org's definition now; one it no longer lists is named without a code.
    pub fn named(&self, current: &OrgDefinition) -> String {
        let code = match &self.change {
            RootChange::Device { change } => match &change.body.op {
                DeviceOp::Add { device } => Some(device.public_key.pairing_code()),
                DeviceOp::Remove { device } => current
                    .device(&change.body.account, device)
                    .map(|(_, listed)| listed.public_key.pairing_code()),
            },
            RootChange::Join { request } => Some(request.body.public_key.pairing_code()),
            RootChange::ClaimSeat { device, .. } => Some(device.public_key.pairing_code()),
            RootChange::SetAim { .. } | RootChange::ClearAim { .. } => None,
        };
        let custody = match &self.change {
            RootChange::Device { change } => match &change.body.op {
                DeviceOp::Add { device } => device.custody.map(custody_word),
                DeviceOp::Remove { .. } => None,
            },
            RootChange::Join { .. }
            | RootChange::ClaimSeat { .. }
            | RootChange::SetAim { .. }
            | RootChange::ClearAim { .. } => None,
        };
        if let Some(words) = self.aim_words(|kpi| {
            current
                .kpis
                .iter()
                .find(|one| &one.id == kpi)
                .map_or_else(|| kpi.to_string(), |one| one.label.clone())
        }) {
            return words;
        }
        match (custody, code) {
            (Some(custody), Some(code)) => {
                format!("{} ({custody} key, pairing code {code})", self.what())
            }
            (None, Some(code)) => format!("{} (pairing code {code})", self.what()),
            (_, None) => self.what(),
        }
    }

    /// The words of an aim change, naming the project and each KPI by its label as `label` gives it. The project and the
    /// labels are text someone wrote, so each is quoted, shown printable, and has its own quote and backslash escaped:
    /// it can never end the quote and read as another change in a presence prompt (RED-116). `None` for any other change.
    fn aim_words(&self, label: impl Fn(&Id) -> String) -> Option<String> {
        match &self.change {
            RootChange::SetAim {
                team,
                epic,
                kpi,
                replaces: None,
                ..
            } => Some(format!(
                "aim project {} of team {team} at {}",
                quoted(epic),
                quoted(&label(kpi))
            )),
            RootChange::SetAim {
                team,
                epic,
                kpi,
                replaces: Some(old),
                ..
            } => Some(format!(
                "change the aim of project {} of team {team} from {} to {}",
                quoted(epic),
                quoted(&label(old)),
                quoted(&label(kpi))
            )),
            RootChange::ClearAim {
                team, epic, kpi, ..
            } => Some(format!(
                "take the aim {} off project {} of team {team}",
                quoted(&label(kpi)),
                quoted(epic)
            )),
            RootChange::Join { .. } | RootChange::Device { .. } | RootChange::ClaimSeat { .. } => {
                None
            }
        }
    }

    fn raw_what(&self) -> String {
        if let Some(words) = self.aim_words(Id::to_string) {
            return words;
        }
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
            },
            RootChange::ClaimSeat {
                seat,
                seat_label,
                device,
            } => format!(
                "host seat {seat} ({seat_label}) as a member, with device {} ({})",
                device.label, device.id
            ),
            RootChange::SetAim { .. } | RootChange::ClearAim { .. } => {
                unreachable!("an aim change is worded by aim_words")
            }
        }
    }

    /// What a notification names the change by: 16 hex digits of SHA-256("agency/push-id/v1" || handle). The
    /// handle itself is how a joiner fetches its version, so it never goes to a push service, and the derivation
    /// is its own, so the id shares nothing with the key the store keeps the change under.
    pub fn notice_id(&self) -> String {
        let text = format!("agency/push-id/v1{}", self.id);
        agency_proto::digest::sha256_hex(text.as_bytes())[..16].to_owned()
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
            RootChange::SetAim { .. } => (RootChangeKind::SetAim, None, None),
            RootChange::ClearAim { .. } => (RootChangeKind::ClearAim, None, None),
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
            },
            RootChange::ClaimSeat { device, .. } => (
                RootChangeKind::ClaimSeat,
                Some(device.label.clone()),
                Some(device.id.clone()),
            ),
        };
        let (team, epic, kpi, replaces) = match &self.change {
            RootChange::SetAim {
                team,
                epic,
                kpi,
                replaces,
                ..
            } => (Some(team), Some(epic), Some(kpi), replaces.as_ref()),
            RootChange::ClearAim {
                team, epic, kpi, ..
            } => (Some(team), Some(epic), Some(kpi), None),
            RootChange::Join { .. } | RootChange::Device { .. } | RootChange::ClaimSeat { .. } => {
                (None, None, None, None)
            }
        };
        RootChangeRef {
            id: self.id.clone(),
            org: self.org.clone(),
            kind,
            member: self.account().clone(),
            label,
            device,
            team: team.cloned(),
            epic: epic.map(|epic| printable(epic)),
            kpi: kpi.cloned(),
            replaces: replaces.cloned(),
            what: self.what(),
            received_at: self.received_at.clone(),
        }
    }
}

use agency_proto::org::printable;

/// The account a change is for: the joiner, the member whose device it is, or the seat that becomes a member.
fn account_of(change: &RootChange) -> &Id {
    match change {
        RootChange::Join { request } => &request.body.account,
        RootChange::Device { change } => &change.body.account,
        RootChange::ClaimSeat { seat, .. } => seat,
        RootChange::SetAim { by, .. } | RootChange::ClearAim { by, .. } => by,
    }
}

/// Whether a change is an aim change, which has a limit of its own (`MOST_HELD_AIMS_PER_ORG`).
fn is_aim(change: &RootChange) -> bool {
    matches!(
        change,
        RootChange::SetAim { .. } | RootChange::ClearAim { .. }
    )
}

/// A text someone wrote, quoted for a prompt: made printable, with a quote and a backslash escaped.
fn quoted(text: &str) -> String {
    let shown = printable(text);
    format!("\"{}\"", shown.replace('\\', "\\\\").replace('"', "\\\""))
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

/// The most aim changes held at once in one org. They have a limit of their own, so that a local process that the node
/// serves as its owner can fill the places for aims and not the `MOST_HELD_PER_ACCOUNT` that a join or a device change
/// needs.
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
                "too many aim changes wait for the owner's signature",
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
        .pending_roots()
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
    })?;
    Ok(RootAnswer::Pending(PendingRootAnswer {
        pending: id,
        message: waiting_message(),
    }))
}

/// The changes that wait for the owner, oldest first; expired ones are dropped on the way.
pub fn waiting(node: &Node) -> Result<Vec<PendingRootChange>> {
    let mut all = node.store().pending_roots();
    all.sort_by_key(|one| one.order);
    let mut kept = vec![];
    for one in all {
        if one.is_expired(node) {
            crate::invites::release_held_invite(node, &one)?;
            node.store().remove_pending_root(&one.id)?;
        } else if one.signed_version.is_none() {
            kept.push(one);
        }
    }
    Ok(kept)
}

/// Drops a held change unsigned; a join's invite can be used again.
pub fn refuse(node: &Node, id: &str) -> Result<()> {
    let held = node
        .store()
        .pending_roots()
        .into_iter()
        .find(|one| one.id == id && one.signed_version.is_none())
        .ok_or_else(|| Error::not_found(format!("no held change {id}")))?;
    crate::invites::release_held_invite(node, &held)?;
    node.store().remove_pending_root(id)
}

/// The answer to a joiner asking for its held join by handle: still pending, or the version that signed it.
/// Anything else, an unknown handle included, is not found.
pub fn join_answer(node: &Node, org: &Id, id: &str) -> Result<RootAnswer> {
    let held = node
        .store()
        .pending_roots()
        .into_iter()
        .find(|one| &one.org == org && one.id == id && !one.is_expired(node))
        .filter(|one| matches!(one.change, RootChange::Join { .. }));
    let Some(held) = held else {
        return Err(unseen::refused(format!(
            "no held join of {org} with that handle"
        )));
    };
    match held.signed_version {
        None => Ok(RootAnswer::Pending(PendingRootAnswer {
            pending: held.id,
            message: waiting_message(),
        })),
        Some(version) => node
            .store()
            .load_org_version(org, version)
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
    let mut run = run_signatures(node, &current, &held)?;
    run.waiting = waiting;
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
        crate::orgs::publish(node, doc)?;
        settle(node, one, Some(doc.body.version))?;
        if let Some((seat, key)) = claimed {
            crate::claims::mark_confirmed(node, org, seat, key)?;
        }
    }
    for (one, _) in &run.dropped {
        settle(node, one, None)?;
    }
    Ok(run)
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
    let needs_presence = match &one.change {
        RootChange::Device { change } => {
            agency_proto::device::custody_needs_presence(&current.body, change).is_some()
        }
        RootChange::Join { .. }
        | RootChange::ClaimSeat { .. }
        | RootChange::SetAim { .. }
        | RootChange::ClearAim { .. } => false,
    };
    (needs_presence && !must_hold(node, current)).then_some(
        "it adds or removes a key held apart from files, which is signed only after the platform's presence check, and this \
         node signs its root versions without one: sign it where the org's root key is in the keychain",
    )
}

fn run_signatures(node: &Node, current: &SignedOrg, held: &[PendingRootChange]) -> Result<SignRun> {
    let org = &current.body.org;
    let key = current.body.root.public_key.clone();
    let mut run = SignRun::default();
    let mut work = |sign: &crate::ports::RootSigner| -> std::result::Result<(), String> {
        let mut doc = current.clone();
        // The addresses that claims signed earlier in this run make a sign-in: their records are kept only after the
        // run, so a later claim for the same address is checked against these too.
        let mut taken: Vec<String> = vec![];
        for one in held {
            let next = next_body(node, &doc, one, &taken).and_then(|(body, address)| {
                crate::orgs::sign_by(node, body, sign).map(|signed| (signed, address))
            });
            match next {
                Ok((signed, address)) => {
                    doc = signed.clone();
                    taken.extend(address);
                    run.signed.push((one.clone(), signed));
                }
                Err(error) if error.kind == ErrorKind::Forbidden => return Err(error.message),
                Err(error) => run.dropped.push((one.clone(), error.message)),
            }
        }
        Ok(())
    };
    let answer = if key == node.key().public() {
        let account = |text: &[u8]| Ok(node.key().sign(text));
        work(&account)
    } else {
        node.root_keys()
            .with_signer(org, &key, &purpose_of(&current.body, held), &mut work)
    };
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
            let record = crate::invites::held_invite(node, &request.body)
                .ok_or_else(|| Error::bad_request("its invite is no longer held for it"))?;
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
        RootChange::SetAim {
            team,
            epic,
            kpi,
            replaces,
            ..
        } => {
            let mut body = agency_proto::OrgDefinition::successor_of(doc, node.now_text());
            crate::kpis::put_aim(&mut body, team, epic, kpi, replaces.as_ref())?;
            crate::capabilities::check_before_signing(node, &doc.body, &body)?;
            Ok((body, None))
        }
        RootChange::ClearAim {
            team, epic, kpi, ..
        } => {
            let mut body = agency_proto::OrgDefinition::successor_of(doc, node.now_text());
            crate::kpis::drop_aim(&mut body, team, epic, kpi)?;
            Ok((body, None))
        }
    }
}

#[cfg(test)]
mod quoted_tests {
    use super::quoted;

    #[test]
    fn a_text_is_quoted_with_its_quote_and_backslash_escaped() {
        assert_eq!(quoted("app#10"), r#""app#10""#);
        assert_eq!(quoted(r#"a"b"#), r#""a\"b""#);
        assert_eq!(quoted(r"a\b"), r#""a\\b""#);
        assert_eq!(quoted(r#"\""#), r#""\\\"""#);
    }

    #[test]
    fn every_character_that_hides_or_reorders_a_line_is_shown_as_a_question_mark() {
        assert_eq!(quoted("a\nb\u{202e}c\u{200b}d"), r#""a?b?c?d""#);
    }
}
