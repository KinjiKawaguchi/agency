//! On the node of a delegation's account (agency#684): the unit's own key, made here, and the changes below its unit,
//! signed with that key and sent to the root's node, which marks them and sends them out. The key is kept as a root
//! key is (`RootKeys`: the owner's presence where the platform asks for it), since it is a person's authority over a
//! subtree, never used unattended.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::orgs::{is_root, load, receive};
use crate::ports::PeerError;
use crate::read_auth::sign_for_peer;
use crate::reorganize::{self, Reorganization};
use crate::routes;
use crate::unit_versions::mark;
use agency_proto::org::{OrgDefinition, SignedOrg};
use agency_proto::root_change::{PendingRootAnswer, RootAnswer};
use agency_proto::unit_keys::Delegation;
use agency_proto::{Id, PublicKey, Signed};

/// Makes a key for `unit` of `org` on this node and answers its public key, for the root to delegate the unit to
/// (`agency unit-key-set`). Nothing is signed: the key counts once the root names it.
pub fn create_key(node: &Node, org: &Id, unit: &Id) -> Result<PublicKey> {
    let current = load(node, org)?;
    if !current.body.is_in_units() || current.body.units().all(|one| &one.id != unit) {
        return Err(Error::not_found(format!("org {org} has no unit {unit}")));
    }
    node.root_keys()
        .create(org)
        .map_err(|reason| Error::new(ErrorKind::Conflict, reason))
}

/// Whether this node's key store asks the owner for presence before a unit's key signs (a keychain). A store that
/// does not (files) signs whenever a process of the owner's OS user asks.
pub fn keys_need_presence(node: &Node) -> bool {
    node.root_keys().needs_presence()
}

/// What the root's node did with a version a unit's key signed.
#[derive(Debug)]
pub enum Sent {
    /// It marked the version, and this node keeps it.
    Marked(Box<SignedOrg>),
    /// It holds the version for its owner to sign (a version of an agent's key that adds a person, a device or a
    /// delegation, or goes past a limit), under this handle.
    Held(PendingRootAnswer),
}

/// Applies `change` below `unit` of `org` as one version signed by the unit's key, has the root's node mark it, and
/// keeps the marked version. When the root's node is further on, this node takes the versions in between and signs
/// the change again on the newest, once.
pub async fn apply(node: &Node, org: &Id, unit: &Id, change: &Reorganization) -> Result<SignedOrg> {
    let sent = send(node, org, |current| signed(node, current, unit, change)).await?;
    match sent {
        Sent::Marked(doc) => Ok(*doc),
        Sent::Held(_) => Err(Error::internal(
            "the root's node held a version of a person's key",
        )),
    }
}

/// Sends the version `sign` makes of the newest version this node holds to the root's node, and keeps what it marks.
/// When the root's node is further on, the versions in between are taken and `sign` is asked again, once.
pub(crate) async fn send(
    node: &Node,
    org: &Id,
    sign: impl Fn(&SignedOrg) -> Result<SignedOrg>,
) -> Result<Sent> {
    if is_root(node, &load(node, org)?) {
        return send_here(node, org, sign);
    }
    let root_node = root_node(node, org)?;
    let mut is_first = true;
    loop {
        let doc = sign(&load(node, org)?)?;
        let path = routes::unit_versions(org);
        match node
            .peers()
            .post_unit_version(&root_node, &path, &doc)
            .await
        {
            Ok(RootAnswer::Signed(marked)) => {
                receive(node, (*marked).clone()).await?;
                return Ok(Sent::Marked(marked));
            }
            Ok(RootAnswer::Pending(held)) => return Ok(Sent::Held(held)),
            Err(PeerError::Status { status: 409, .. }) if is_first => {
                is_first = false;
                take_newer(node, &root_node, org).await?;
            }
            Err(error) => return Err(refused(&root_node, error)),
        }
    }
}

/// `send` on the node that holds the org's root key: no route, no peer. It makes the checks and the mark the root's route
/// makes (`unit_versions::mark`, the one function behind that route), so a version is judged the same wherever its holder
/// runs, and the mark is kept here as `mark` publishes it. A version that is no longer the next one (a command of the
/// root's own got in between) is refused as the route refuses it (409): the holder runs the command again.
fn send_here(
    node: &Node,
    org: &Id,
    sign: impl Fn(&SignedOrg) -> Result<SignedOrg>,
) -> Result<Sent> {
    match mark(node, org, sign(&load(node, org)?)?)? {
        RootAnswer::Signed(marked) => Ok(Sent::Marked(marked)),
        RootAnswer::Pending(held) => Ok(Sent::Held(held)),
    }
}

/// The next version of `current` with `change` made, signed by the key of `unit`, which this node holds for its
/// account.
fn signed(
    node: &Node,
    current: &SignedOrg,
    unit: &Id,
    change: &Reorganization,
) -> Result<SignedOrg> {
    let org = &current.body.org;
    let delegation = own_delegation(node, &current.body, unit)?;
    let mut body = OrgDefinition::successor_of(current, node.now_text());
    reorganize::apply(&mut body, change)?;
    let text = Signed::unit_signing_text(&body, unit)
        .map_err(|error| Error::internal(error.to_string()))?;
    // The prompt names the change, removals always, as a root's prompt does: one press signs exactly this. It is
    // made again for a change signed again on a newer version.
    let purpose = format!(
        "with the key of unit {unit}, {}",
        crate::change_words::describe(Some(&current.body), &body)
    );
    let signature = node
        .root_keys()
        .sign(org, &delegation.public_key, &text, &purpose)
        .map_err(|reason| Error::new(ErrorKind::Forbidden, reason))?;
    Ok(SignedOrg {
        body,
        signer: delegation.account,
        signature,
        unit: Some(unit.clone()),
        sequence: None,
        note: None,
    })
}

/// The delegation of `unit`, when it names this node's account and this node keeps its key.
fn own_delegation(node: &Node, definition: &OrgDefinition, unit: &Id) -> Result<Delegation> {
    let org = &definition.org;
    let delegation = definition
        .root
        .delegations
        .iter()
        .find(|one| &one.unit == unit)
        .ok_or_else(|| {
            Error::not_found(format!("unit {unit} of org {org} has no key of its own"))
        })?;
    if delegation.account != node.account() || !node.root_keys().holds(org, &delegation.public_key)
    {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!(
                "the key of unit {unit} is {}'s, and this node does not keep it",
                delegation.account
            ),
        ));
    }
    Ok(delegation.clone())
}

fn root_node(node: &Node, org: &Id) -> Result<String> {
    node.config()
        .root_node(org)
        .map(str::to_owned)
        .ok_or_else(|| {
            Error::new(
                ErrorKind::Unavailable,
                format!("this node does not know where the root of org {org} runs"),
            )
        })
}

/// Takes every version the root's node has after this node's.
async fn take_newer(node: &Node, root_node: &str, org: &Id) -> Result<()> {
    loop {
        let current = load(node, org)?.body.version;
        let path = routes::versions(org, current);
        let auth = sign_for_peer(node, org, root_node, &path)?;
        let fetched = node
            .peers()
            .get_versions(root_node, &path, &auth)
            .await
            .map_err(|error| Error::new(ErrorKind::Unavailable, error.to_string()))?;
        if fetched.versions.is_empty() {
            return Ok(());
        }
        for version in fetched.versions {
            receive(node, version).await?;
        }
        if load(node, org)?.body.version <= current {
            return Ok(());
        }
    }
}

/// The root's node's answer, in its words. A 404 is also what a root's node of an older release answers, which marks
/// no unit-signed version at all.
fn refused(root_node: &str, error: PeerError) -> Error {
    match error {
        PeerError::Status { status: 404, .. } => Error::new(
            ErrorKind::NotFound,
            format!(
                "{root_node} did not take the version: it holds no delegation this key signs for, or its release marks no version a unit's key signs (update it)"
            ),
        ),
        PeerError::Status {
            status, message, ..
        } => {
            let kind = match status {
                400 => ErrorKind::BadRequest,
                403 => ErrorKind::Forbidden,
                409 => ErrorKind::Conflict,
                429 => ErrorKind::TooMany,
                _ => ErrorKind::Unavailable,
            };
            Error::new(kind, format!("{root_node}: {message}"))
        }
        PeerError::Unreachable(message)
        | PeerError::Unread(message)
        | PeerError::NotConnected(message)
        | PeerError::Unopened(message) => {
            Error::new(ErrorKind::Unavailable, format!("{root_node}: {message}"))
        }
    }
}
