//! The root's node writing versions: creating an org, rotating its root key, and amending the definition (the one
//! place a new version is made, under the versions lock), with the commands that add and move a team.
use super::load;
use super::publish::{forget_cancelled_root, forget_removed, publish};
use super::sign::{is_root, sign, sign_as};
use crate::capabilities;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::push_devices::keep_org;
use agency_proto::agent_unit_keys::without_removed;
use agency_proto::org::{verify_root_successor, Root, SignedOrg, TeamPlace};
use agency_proto::{Id, OrgDefinition, Person};

/// Creates an org with this node's account as its root key and only member.
pub fn create(node: &Node, org: Id, label: String) -> Result<SignedOrg> {
    let is_known = node.config().trusted_fingerprint(&org).is_some();
    if is_known || node.store().load_org(&org)?.is_some() {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("org {org} already exists"),
        ));
    }
    let config = node.config();
    let account = config.account.id.clone();
    let root_key = node
        .root_keys()
        .create(&org)
        .map_err(|why| Error::internal(format!("cannot make a root key for {org}: {why}")))?;
    let me = Person::new(
        account.clone(),
        config.account.label,
        account.clone(),
        node.key().public(),
    );
    let root = Root::new(account, root_key.clone());
    let body = OrgDefinition::new(org.clone(), label, root, node.now_text()).with_people(vec![me]);
    let doc = sign(node, body)?;
    keep_org(node, &doc)?;
    node.update_config(|config| config.trust(org, root_key.fingerprint()))?;
    Ok(doc)
}

/// Moves an org to a new root key: the next version names it and is signed by the current root key,
/// and every later version by the new one. The new key is made here (`RootKeys`); the old one is
/// forgotten once the version naming the new one is published. Other nodes check it as any next
/// version (`verify_successor`: signed by the root of the version they have).
pub fn rotate_root(node: &Node, org: &Id) -> Result<SignedOrg> {
    let _versions = crate::orgs::hold_versions(node, org)?;
    let current = load(node, org)?;
    if !is_root(node, &current) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("this node does not hold the root key of org {org}"),
        ));
    }
    if node.root_keys().needs_recovery() && current.body.root.recovery.is_none() {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!(
                "a root key kept here cannot be copied out, so org {org} needs a recovery key first: run `agency root-recovery --org {org}`"
            ),
        ));
    }
    let old = current.body.root.public_key.clone();
    let new = node
        .root_keys()
        .create(org)
        .map_err(|why| Error::internal(format!("cannot make a root key for {org}: {why}")))?;
    let mut body = OrgDefinition::successor_of(&current, node.now_text());
    body.root.public_key = new.clone();
    let doc = match sign_as(node, body, &old) {
        Ok(doc) => doc,
        Err(error) => {
            let _ = node.root_keys().forget(org, &new);
            return Err(error);
        }
    };
    publish(node, &doc)?;
    let (old_fingerprint, new_fingerprint) = (old.fingerprint(), new.fingerprint());
    node.update_config(|config| config.retrust(org, &old_fingerprint, new_fingerprint))?;
    if old != node.key().public() {
        node.root_keys()
            .forget(org, &old)
            .map_err(|why| Error::internal(format!("the old root key stays: {why}")))?;
    }
    Ok(doc)
}

/// The lock of `org`'s versions, held while it lives: what `hold_versions` gives, and what a writer that holds it
/// already hands to `amend_with_held` instead of taking it again.
pub(crate) struct VersionsHeld(#[allow(dead_code)] Box<dyn Send>);

/// The lock of `org`'s versions, held by a writer of a version from reading the current one to saving the next. A
/// command of the CLI waits for another one; the node that serves only tries for about two seconds, since a command
/// may hold the lock across the owner's presence prompt: it then answers 503, and the asker tries again.
///
/// A writer that also takes the node's write lock takes this one first: the try then never holds the write lock, so a
/// decision is not kept waiting behind a join that waits on a command.
pub(crate) fn hold_versions(node: &Node, org: &Id) -> Result<VersionsHeld> {
    node.store()
        .lock_versions(org, !node.is_serving())?
        .map(VersionsHeld)
        .ok_or_else(|| {
            Error::new(
                ErrorKind::Unavailable,
                format!(
                    "org {org} is being changed by a command on this node; try again in a moment"
                ),
            )
        })
}

/// On the root key's node: edits the definition into its next version, signs it, and sends it out.
pub fn amend(
    node: &Node,
    org: &Id,
    edit: impl FnOnce(&mut OrgDefinition) -> Result<()>,
) -> Result<SignedOrg> {
    amend_with(node, org, edit, |_| Ok(()))
}

/// `amend`, and `before_publish` runs on the signed version before it is kept and queued: what must go with the
/// version (a record that belongs to it) is written only once the root has signed, and a refusal of `before_publish`
/// publishes nothing.
pub(crate) fn amend_with(
    node: &Node,
    org: &Id,
    edit: impl FnOnce(&mut OrgDefinition) -> Result<()>,
    before_publish: impl FnOnce(&SignedOrg) -> Result<()>,
) -> Result<SignedOrg> {
    // From reading the current version to saving the next: two root commands at once wait for each other.
    let versions = crate::orgs::hold_versions(node, org)?;
    amend_with_held(node, org, &versions, edit, before_publish)
}

/// `amend_with`, for a writer that holds the lock of `org`'s versions already (and the node's write lock after it).
pub(crate) fn amend_with_held(
    node: &Node,
    org: &Id,
    versions: &VersionsHeld,
    edit: impl FnOnce(&mut OrgDefinition) -> Result<()>,
    before_publish: impl FnOnce(&SignedOrg) -> Result<()>,
) -> Result<SignedOrg> {
    let sign = |body| sign(node, body);
    amend_signed_by(node, org, versions, edit, sign, before_publish)
}

/// `amend_with_held`, signed by `sign`: for a root key the owner allowed already, for this one version.
pub(crate) fn amend_signed_by(
    node: &Node,
    org: &Id,
    _versions: &VersionsHeld,
    edit: impl FnOnce(&mut OrgDefinition) -> Result<()>,
    sign: impl FnOnce(OrgDefinition) -> Result<SignedOrg>,
    before_publish: impl FnOnce(&SignedOrg) -> Result<()>,
) -> Result<SignedOrg> {
    let current = load(node, org)?;
    if !is_root(node, &current) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("this node does not hold the root key of org {org}"),
        ));
    }
    let mut body = OrgDefinition::successor_of(&current, node.now_text());
    edit(&mut body)?;
    // What the edit removes leaves the reach of every agent-held delegation that names it, in the same version.
    let body = without_removed(&current.body, body);
    refuse_next_version(node, &current.body, &body)?;
    let doc = sign(body)?;
    // What this node publishes, every node of the org takes: a node that refuses one version refuses each that follows it.
    verify_root_successor(&current, &doc).map_err(|why| {
        Error::new(
            ErrorKind::Conflict,
            format!("other nodes would not take this version, so nothing was published: {why}"),
        )
    })?;
    before_publish(&doc)?;
    publish(node, &doc)?;
    forget_cancelled_root(node, &current, &doc);
    forget_removed(node, &current.body, &doc.body)?;
    Ok(doc)
}

/// What this node refuses of a next version of `current` before it is signed, for what it does to the org's
/// delegations and nodes: it takes out what a delegation names, or uses what a node of the org cannot read.
pub(crate) fn refuse_next_version(
    node: &Node,
    current: &OrgDefinition,
    next: &OrgDefinition,
) -> Result<()> {
    crate::unit_delegations::refuse_removing_delegated(next)?;
    capabilities::check_before_signing(node, current, next)
}

pub fn add_team(node: &Node, org: &Id, team: TeamPlace) -> Result<SignedOrg> {
    amend(node, org, |body| {
        if let Some(department) = &team.department {
            if !body.may_hold(department) {
                return Err(Error::not_found(format!(
                    "no department {department} in org {org}"
                )));
            }
        }
        if body.team(&team.id).is_some() || body.is_unit_id_taken(&team.id) {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("team {} already exists", team.id),
            ));
        }
        body.put_team(team).map_err(Error::bad_request)
    })
}

/// Moves a team's place to another node origin: the next version, changed only there. A malformed origin
/// fails the definition's own check (`validate`). Other nodes route
/// to the team by its place, so after this node's URL changes, its teams are moved to the new origin.
pub fn move_team(node: &Node, org: &Id, team: &Id, origin: String) -> Result<SignedOrg> {
    amend(node, org, |body| {
        let place = body
            .team(team)
            .ok_or_else(|| Error::not_found(format!("team {team} is not in org {org}")))?;
        if place.node == origin {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("team {team} is already at {origin}"),
            ));
        }
        body.put_team(place.with_node(origin))
            .map_err(Error::bad_request)
    })
}
