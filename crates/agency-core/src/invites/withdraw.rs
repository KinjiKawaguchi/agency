//! Withdrawing an invite and listing the ones still open (agency#2977). The code is never kept, so the owner names
//! an invite by its id: the start of the digest it is kept under.
use super::{is_open, open_invite, InviteRecord};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::{is_root, load};
use agency_proto::invite::code_digest;
use agency_proto::{Id, Role};

/// How many characters of an invite's digest name it to the owner: enough that two of a node's invites do not share them.
const ID_LENGTH: usize = 12;
/// The fewest characters of an id that `withdraw_invite` takes, so that a stray short text never names an invite.
const MOST_SHORT_ID: usize = 8;

/// An invite that can still be used, as the owner sees it: the code is never kept, so it is named by `id`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenInvite {
    pub id: String,
    pub role: Role,
    pub department: Option<Id>,
    pub seat: Option<Id>,
    pub expires_at: String,
}

fn listed(digest: &str, record: InviteRecord) -> OpenInvite {
    OpenInvite {
        id: digest.chars().take(ID_LENGTH).collect(),
        role: record.role,
        department: record.department,
        seat: record.seat,
        expires_at: record.expires_at,
    }
}

/// The invites of `org` that can still be used, soonest to end first. They are kept on the root key's node only.
pub fn open_invites(node: &Node, org: &Id) -> Vec<OpenInvite> {
    let mut open: Vec<OpenInvite> = node
        .store()
        .invites()
        .into_iter()
        .filter(|(_, record)| is_open(node, org, record))
        .map(|(digest, record)| listed(&digest, record))
        .collect();
    open.sort_by(|one, other| (&one.expires_at, &one.id).cmp(&(&other.expires_at, &other.id)));
    open
}

/// On the root key's node: withdraws an invite that has not been used, named by its code or by its id
/// (`open_invites`). A join with it is refused from then on, as for a code no invite has. The write lock is held
/// from the check to the write, as for a join, so an invite is either used by a join or withdrawn, never both.
pub async fn withdraw_invite(node: &Node, org: &Id, which: &str) -> Result<OpenInvite> {
    let current = load(node, org)?;
    if !is_root(node, &current) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("only the node with the root key of org {org} can withdraw an invite"),
        ));
    }
    let _guard = node.write_lock().lock().await;
    let digest = digest_named(node, org, which)?;
    let mut record = node
        .store()
        .load_invite(&digest)
        .filter(|record| is_open(node, org, record))
        .ok_or_else(|| no_open_invite(which))?;
    record.withdrawn = true;
    node.store().save_invite(&digest, &record)?;
    Ok(listed(&digest, record))
}

fn no_open_invite(which: &str) -> Error {
    Error::not_found(format!(
        "no open invite {which}: it may be used, withdrawn or expired"
    ))
}

/// The digest of the open invite that `which` names: its code, or the start of its digest (its id).
fn digest_named(node: &Node, org: &Id, which: &str) -> Result<String> {
    let by_code = code_digest(which);
    if open_invite(node, org, which).is_some() {
        return Ok(by_code);
    }
    let is_id = which.len() >= MOST_SHORT_ID && which.chars().all(|c| c.is_ascii_hexdigit());
    if !is_id {
        return Err(no_open_invite(which));
    }
    let wanted = which.to_ascii_lowercase();
    let mut named = node
        .store()
        .invites()
        .into_iter()
        .filter(|(digest, record)| digest.starts_with(&wanted) && is_open(node, org, record))
        .map(|(digest, _)| digest);
    match (named.next(), named.next()) {
        (Some(digest), None) => Ok(digest),
        (Some(_), Some(_)) => Err(Error::new(
            ErrorKind::Conflict,
            format!("{which} names more than one open invite: give more of its id"),
        )),
        _ => Err(no_open_invite(which)),
    }
}
