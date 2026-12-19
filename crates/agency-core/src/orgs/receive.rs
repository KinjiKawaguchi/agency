//! Taking a version another node sends, and serving the versions this node has: only the next version of the one it
//! holds, or a first copy signed by a root key it trusts, and catching up from a node that is ahead.
use super::lifecycle::hold_versions;
use super::load;
use super::publish::{follow_new_root, forget_cancelled_root, forget_removed};
use crate::error::{Error, ErrorKind, Result};
use crate::invites::open_invite;
use crate::node::Node;
use crate::push_devices::keep_org;
use crate::read_auth::{sign_for_peer, verify_read_once, ReadAuth};
use crate::routes;
use crate::unseen;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::org::{
    verify_genesis, verify_successor, SignedOrg, Succession, Versions, RECOVERY_WAIT_SECONDS,
};
use agency_proto::{Id, Kind};

/// Until when a node still takes the invite code of a definition read from the query string (`?code=`). A joiner of
/// this release sends it in the `x-agency-invite-code` header, so that no URL a proxy or a log keeps holds it; the
/// older joiners, whose link is good for 7 days, send the query. After this date the query is not read.
pub const INVITE_CODE_IN_QUERY_UNTIL: &str = "2027-02-01T00:00:00Z";

/// The invite code of a definition read: the header's, or else the query's while `INVITE_CODE_IN_QUERY_UNTIL` has not
/// passed.
pub fn definition_code<'a>(
    node: &Node,
    header: Option<&'a str>,
    query: Option<&'a str>,
) -> Option<&'a str> {
    let is_query_taken =
        clock::parse(INVITE_CODE_IN_QUERY_UNTIL).is_some_and(|until| node.now() < until);
    header.or_else(|| query.filter(|_| is_query_taken))
}

/// The org definition for a member's signed read, or for anyone with an open invite code.
pub fn read_definition(
    node: &Node,
    org: &Id,
    code: Option<&str>,
    auth: &ReadAuth,
    path: &str,
) -> Result<SignedOrg> {
    let doc = crate::unseen::stored_definition(node, org)?.map(|doc| (*doc).clone());
    let has_invite = match code {
        Some(code) => open_invite(node, org, code)?.is_some(),
        None => false,
    };
    if !has_invite {
        let definition = doc.as_ref().map(|doc| &doc.body);
        verify_read_once(node, definition, doc.is_some(), auth, "GET", path)?;
        return doc
            .ok_or_else(|| unseen::refused("an invite code for an org this node does not have"));
    }
    let doc =
        doc.ok_or_else(|| unseen::refused("an invite code for an org this node does not have"))?;
    crate::unit_readers::last_by_root(node, doc)
}

/// Accepts a definition sent by another node: with a copy, only its next version; without one, only a
/// version signed by the root key whose fingerprint this node trusts. A definition not signed by the
/// root key this node knows for the org (the current one, or the trusted one) is refused like an
/// unknown org (see `unseen`), so only the root's node learns which version this node has.
pub async fn receive(node: &Node, doc: SignedOrg) -> Result<()> {
    // Anyone can send a definition, so nobody waits for the write lock for one that no key this node
    // accepts signed. What is read here may change before the lock is taken, so it is checked again under it.
    if !is_taken(node, &doc)? {
        refuse_unsigned(node, judged_copy(node, &doc.body.org).as_ref(), &doc)?;
    }
    let org = doc.body.org.clone();
    // A version from another node is a writer of a version too: it waits for no command, and a sender whose
    // version is refused with 503 sends it again.
    let _versions = hold_versions(node, &org)?;
    let _guard = node.write_lock().lock().await;
    let Some(current) = judged_copy(node, &org) else {
        return receive_first(node, doc);
    };
    // A version this node already took, byte for byte, is answered as taken. It is checked by its
    // digest against this node's own history before any signature: a version that named a new root is
    // signed by the old one, which is no longer the root of the copy here.
    if is_taken(node, &doc)? {
        return Ok(());
    }
    refuse_unsigned(node, Some(&current), &doc)?;
    if current.body.version >= doc.body.version {
        let is_same = current.body.version == doc.body.version && current.digest() == doc.digest();
        return if is_same {
            Ok(())
        } else {
            Err(Error::new(
                ErrorKind::Conflict,
                format!("this node has version {} of {org}", current.body.version),
            ))
        };
    }
    let succession = verify_successor(&current, &doc).map_err(Error::bad_request)?;
    let is_agent = matches!(succession, Succession::AgentUnit { .. });
    super::refuse_new_local_origins(node, Some(&current.body), &doc.body, is_agent)?;
    match succession {
        // A unit-signed version is taken as a root one is: its key, its mark and its subtree are checked already.
        Succession::Root | Succession::Unit { .. } | Succession::AgentUnit { .. } => {}
        Succession::RecoveryStart => {
            // Noted before the version is kept: a start kept without its note could never finish.
            let now = clock::format(node.now());
            node.store()
                .note_recovery_start(&org, doc.body.version, &now)?;
        }
        Succession::RecoveryFinish => refuse_an_early_finish(node, &current)?,
    }
    // The trust moves first: if keeping the version then fails, a retry takes it again, and the trust
    // already names its root; the other order could keep the version with the trust left behind.
    follow_new_root(node, &current, &doc)?;
    keep_org(node, &doc)?;
    forget_cancelled_root(node, &current, &doc);
    forget_removed(node, &current.body, &doc.body)
}

/// When a recovery started by `start` takes effect on this node: `RECOVERY_WAIT_SECONDS` after this
/// node took the start, by its own clock.
/// None when this node noted no start; an error when the note is there and cannot be read.
pub fn recovery_takes_effect(node: &Node, start: &SignedOrg) -> Result<Option<OffsetDateTime>> {
    let org = &start.body.org;
    let Some(took) = node.store().recovery_started(org, start.body.version)? else {
        return Ok(None);
    };
    Ok(clock::parse(&took).map(|at| at + Duration::seconds(RECOVERY_WAIT_SECONDS)))
}

pub(super) fn refuse_an_early_finish(node: &Node, start: &SignedOrg) -> Result<()> {
    let org = &start.body.org;
    match recovery_takes_effect(node, start)? {
        Some(at) if at <= node.now() => Ok(()),
        Some(at) => Err(Error::new(
            ErrorKind::Conflict,
            format!(
                "the recovery of {org} takes effect on this node at {}",
                clock::format(at)
            ),
        )),
        None => Err(Error::new(
            ErrorKind::Conflict,
            format!("this node has no record of when the recovery of {org} started"),
        )),
    }
}

/// Whether this node took this version already, byte for byte.
pub(super) fn is_taken(node: &Node, doc: &SignedOrg) -> Result<bool> {
    let kept = node
        .store()
        .load_org_version(&doc.body.org, doc.body.version)?;
    Ok(kept.is_some_and(|kept| kept.digest() == doc.digest()))
}

/// Refuses a definition that is not signed by a key this node accepts for the org: against the copy it has, the root
/// key or the recovery key of that copy; without one, the root key it trusts.
pub(super) fn refuse_unsigned(
    node: &Node,
    current: Option<&SignedOrg>,
    doc: &SignedOrg,
) -> Result<()> {
    let org = &doc.body.org;
    let Some(current) = current else {
        return refuse_untrusted_first(node, doc);
    };
    let root = &current.body.root;
    let key = (doc.signer == root.account).then_some(&root.public_key);
    let recovery = root
        .recovery
        .as_ref()
        .filter(|_| doc.signer == root.account);
    let is_by_recovery = || recovery.is_some_and(|key| doc.verify(Kind::Org, key));
    if !unseen::check(doc, Kind::Org, key)
        && !is_by_recovery()
        && !crate::unit_readers::is_by_unit_key(current, doc)
    {
        return Err(unseen::refused(format!(
            "a definition of {org} signed as {}, not with the root key of this node's copy",
            doc.signer
        )));
    }
    Ok(())
}

pub(super) fn refuse_untrusted_first(node: &Node, doc: &SignedOrg) -> Result<()> {
    let root = &doc.body.root;
    let trusted = node
        .config()
        .trusted_fingerprint(&doc.body.org)
        .map(str::to_owned);
    let is_trusted_root =
        trusted == Some(root.public_key.fingerprint()) && doc.signer == root.account;
    if unseen::check(doc, Kind::Org, is_trusted_root.then_some(&root.public_key)) {
        return Ok(());
    }
    let org = &doc.body.org;
    Err(unseen::refused(match trusted {
        None => format!("a first definition of {org}, an org this node does not trust"),
        Some(_) => {
            format!("a first definition of {org} not signed by the root key this node trusts")
        }
    }))
}

pub(super) fn receive_first(node: &Node, doc: SignedOrg) -> Result<()> {
    refuse_untrusted_first(node, &doc)?;
    if doc.body.version == 1 {
        verify_genesis(&doc).map_err(Error::bad_request)?;
    }
    doc.body.validate().map_err(Error::bad_request)?;
    super::refuse_new_local_origins(node, None, &doc.body, false)?;
    keep_org(node, &doc)
}

/// At most this many versions go in one answer of the versions route; a node further behind asks again.
pub const VERSIONS_PER_ANSWER: u64 = 20;

/// The most bytes of encoded versions one answer of the versions route holds (it holds one version, whatever its
/// size, when the first is larger). Another node reads at most 2 MiB of an answer.
pub const VERSIONS_ANSWER_BYTES: usize = 1024 * 1024;

/// The versions of an org's definition after `after`, oldest first, at most `VERSIONS_PER_ANSWER` and at most
/// `VERSIONS_ANSWER_BYTES` of them encoded but always at least one (a reader asks again from the last it took),
/// for a member's signed read of `path` (`routes::versions`). They come from this node's history, so a
/// node that joined later than `after` does not have them all and says so.
pub fn read_versions(
    node: &Node,
    org: &Id,
    after: u64,
    auth: &ReadAuth,
    path: &str,
) -> Result<Versions> {
    let doc = crate::unseen::stored_definition(node, org)?;
    let definition = doc.as_ref().map(|doc| &doc.body);
    verify_read_once(node, definition, doc.is_some(), auth, "GET", path)?;
    let current = doc
        .ok_or_else(|| unseen::refused("a read of the versions of an org this node does not have"))?
        .body
        .version;
    let last = current.min(after.saturating_add(VERSIONS_PER_ANSWER));
    let mut versions = vec![];
    let mut bytes = 0;
    for version in after.saturating_add(1)..=last {
        let doc = node
            .store()
            .load_org_version(org, version)?
            .ok_or_else(|| {
                Error::not_found(format!(
                    "this node does not have every version of {org} after {after}"
                ))
            })?;
        let size = agency_proto::wire::encoded_len(&doc);
        if !versions.is_empty() && bytes + size > VERSIONS_ANSWER_BYTES {
            break;
        }
        bytes += size;
        versions.push(doc);
    }
    Ok(Versions { versions })
}

/// A version another node posted. One that is more than the next version is taken after the versions in between,
/// read from the root's node this node joined through (agency#1077): a node that missed versions, such as the joins
/// after its own while it ran no team, could otherwise never take the version that places a team on it. Anyone can
/// post a version, so only one the current root key signed is worth a read of the root's node; any other is refused
/// as `receive` refuses it.
pub async fn receive_posted(node: &Node, doc: SignedOrg) -> Result<()> {
    if let Some(root_node) = root_to_catch_up_from(node, &doc) {
        let (org, target) = (&doc.body.org, doc.body.version);
        // A catch-up that cannot progress (the root's node is down, or has nothing past this copy) is not read again
        // for every repost: the sender is asked to try later, as it is while the root's node cannot be reached.
        if node.is_catch_up_waiting(org, target) {
            return Err(Error::new(
                ErrorKind::Unavailable,
                format!("catching up on {org} to version {target} failed a moment ago"),
            ));
        }
        let caught = catch_up(node, &root_node, org, target).await;
        node.note_catch_up(org, target, caught.is_err());
        caught?;
    }
    receive(node, doc).await
}

/// The root's node to take the versions before `doc` from: when `doc` is past the next version of this node's copy,
/// is signed by the copy's root key, and this node knows where the root runs.
fn root_to_catch_up_from(node: &Node, doc: &SignedOrg) -> Option<String> {
    let current = judged_copy(node, &doc.body.org)?;
    let root = &current.body.root;
    let is_ahead = doc.body.version > current.body.version + 1;
    let is_roots = doc.signer == root.account && doc.verify(Kind::Org, &root.public_key);
    if !(is_ahead && is_roots) {
        return None;
    }
    node.config().root_node(&doc.body.org).map(str::to_owned)
}

/// This node's copy of `org` as a version another node sends is judged against it. A copy that is there and cannot be
/// read is judged as none, which admits less than any copy: only a version the root key this node trusts signed
/// (`refuse_untrusted_first`), and never one older than the versions kept, which `save_org` refuses. That version is
/// the way back from a copy that cannot be read (agency#1014): the root's node signs one and this node takes it.
fn judged_copy(node: &Node, org: &Id) -> Option<SignedOrg> {
    node.store().load_org(org).ok().flatten()
}

/// Brings this node's copy of an org up to `target` from the node at `origin`, one version at a time:
/// each must be the next one, linked to the one before and signed by its root (`receive`). A node that
/// missed versions (it was offline, or it reads rarely) otherwise could never take a newer one, since
/// it accepts only the next version of the one it has.
pub async fn catch_up(node: &Node, origin: &str, org: &Id, target: u64) -> Result<()> {
    loop {
        let current = load(node, org)?.body.version;
        if current + 1 >= target {
            return Ok(());
        }
        let path = routes::versions(org, current);
        let auth = sign_for_peer(node, org, origin, &path)?;
        let fetched = node
            .peers()
            .get_versions(origin, &path, &auth)
            .await
            .map_err(|error| Error::new(ErrorKind::Unavailable, error.to_string()))?;
        if fetched.versions.is_empty() {
            return Err(Error::new(
                ErrorKind::Unavailable,
                format!("{origin} has no versions of {org} after {current}"),
            ));
        }
        for version in fetched.versions {
            receive(node, version).await?;
        }
        // An answer that moves nothing on (versions this node already has) would ask again forever.
        if load(node, org)?.body.version <= current {
            return Err(Error::new(
                ErrorKind::Unavailable,
                format!("{origin} sent no version of {org} after {current}"),
            ));
        }
    }
}
