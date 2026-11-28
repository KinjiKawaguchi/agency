//! Org definitions. The node with the root key signs each new version and sends it, through the outbox,
//! to the nodes of the org's teams. Other nodes accept only the next version of the one they have, or a
//! first copy signed by a root key they trust.
use crate::capabilities;
use crate::error::{Error, ErrorKind, Result};
use crate::invites::open_invite;
use crate::node::Node;
use crate::outbox::{enqueue, Parcel, ParcelBody};
use crate::ports::RootSigner;
use crate::push_devices::keep_org;
use crate::read_auth::{sign_for_peer, verify_read_once, ReadAuth};
use crate::routes;
use crate::unseen;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::org::{
    verify_genesis, verify_successor, Root, SignedOrg, Succession, TeamPlace, Versions,
    RECOVERY_WAIT_SECONDS,
};
use agency_proto::runtime::is_reserved_name;
use agency_proto::{Id, Kind, OrgDefinition, Person, PublicKey, Signed};

pub(crate) fn load(node: &Node, org: &Id) -> Result<SignedOrg> {
    node.store()
        .load_org(org)
        .ok_or_else(|| Error::not_found(format!("no definition of org {org}")))
}

/// Signs a version with the root key it names: version 1, or any next version that keeps the root.
pub(crate) fn sign(node: &Node, body: OrgDefinition) -> Result<SignedOrg> {
    let key = body.root.public_key.clone();
    sign_as(node, body, &key)
}

/// Signs a version with `key`, a root key this node holds: the org's own root key (`RootKeys`), or the
/// account key for an org made before root keys were kept apart. A rotation signs the version that
/// names the new root with the current one.
fn sign_as(node: &Node, body: OrgDefinition, key: &PublicKey) -> Result<SignedOrg> {
    if key == &node.key().public() {
        return sign_by(node, body, &|text: &[u8]| Ok(node.key().sign(text)));
    }
    let before = node.store().load_org(&body.org);
    let purpose = crate::change_words::describe(before.as_ref().map(|doc| &doc.body), &body);
    let org = body.org.clone();
    sign_by(node, body, &|text: &[u8]| {
        node.root_keys().sign(&org, key, text, &purpose)
    })
}

/// Every label of `body`, with what it names.
fn labels(body: &OrgDefinition) -> Vec<(String, String)> {
    let mut all = vec![("the org".to_owned(), body.label.clone())];
    let departments = body.groups();
    all.extend(departments.map(|one| (format!("department {}", one.id), one.label)));
    all.extend(
        body.people
            .iter()
            .map(|one| (format!("member {}", one.id), one.label.clone())),
    );
    for person in &body.people {
        let devices = person.devices.iter();
        all.extend(devices.map(|one| {
            (
                format!("device {} of {}", one.id, person.id),
                one.label.clone(),
            )
        }));
    }
    all.extend(
        body.teams()
            .map(|one| (format!("team {}", one.id), one.label)),
    );
    all.extend(
        body.seats
            .iter()
            .map(|one| (format!("seat {}", one.id), one.label.clone())),
    );
    let externals = body.externals.iter();
    all.extend(externals.map(|one| (format!("external party {}", one.id), one.label.clone())));
    let kpis = body.kpis.iter();
    all.extend(kpis.map(|one| (format!("KPI {}", one.id), one.label.clone())));
    let agents = body.agents().iter();
    all.extend(agents.map(|one| (format!("agent {}", one.id), one.label.clone())));
    all
}

/// Every text of `body` that says what to ask a member, a seat, or an external party about, with whose it is.
fn ask_about_texts(body: &OrgDefinition) -> Vec<(String, &str)> {
    let mut all = vec![];
    for person in &body.people {
        let texts = person.ask_about.iter();
        all.extend(texts.map(|text| (format!("member {}", person.id), text.as_str())));
    }
    for seat in &body.seats {
        let texts = seat.ask_about.iter();
        all.extend(texts.map(|text| (format!("seat {}", seat.id), text.as_str())));
    }
    for external in &body.externals {
        let texts = external.ask_about.iter();
        all.extend(texts.map(|text| (format!("external party {}", external.id), text.as_str())));
    }
    all
}

/// A label or an ask-about text this node writes now must not hold a character that could reorder or hide
/// how a line reads (`label_ok_to_write`, `is_hidden_char`). What the version before already had stays, so an
/// old org can still be changed.
pub(crate) fn refuse_new_hidden_labels(node: &Node, body: &OrgDefinition) -> Result<()> {
    let before = node.store().load_org(&body.org);
    let kept_labels: std::collections::HashSet<String> = before
        .as_ref()
        .map(|doc| {
            labels(&doc.body)
                .into_iter()
                .map(|(_, label)| label)
                .collect()
        })
        .unwrap_or_default();
    let kept_texts: std::collections::HashSet<&str> = before
        .as_ref()
        .map(|doc| {
            ask_about_texts(&doc.body)
                .into_iter()
                .map(|(_, text)| text)
                .collect()
        })
        .unwrap_or_default();
    for (what, label) in labels(body) {
        if !kept_labels.contains(&label) && !agency_proto::org::label_ok_to_write(&label) {
            return Err(Error::bad_request(format!(
                "the label of {what} has a character that could reorder or hide how it reads"
            )));
        }
    }
    for (what, text) in ask_about_texts(body) {
        let is_hidden = text.chars().any(agency_proto::org::is_hidden_char);
        if !kept_texts.contains(text) && is_hidden {
            return Err(Error::bad_request(format!(
                "what to ask {what} about has a character that could reorder or hide how it reads"
            )));
        }
    }
    Ok(())
}

/// The ids of the people, seats, external parties and agents of `body`, with what each names.
fn identities(body: &OrgDefinition) -> Vec<(&'static str, &Id)> {
    let people = body.people.iter().map(|one| ("a member", &one.id));
    let seats = body.seats.iter().map(|one| ("a seat", &one.id));
    let externals = body
        .externals
        .iter()
        .map(|one| ("an external party", &one.id));
    let agents = body.agents().iter().map(|one| ("an agent", &one.id));
    people.chain(seats).chain(externals).chain(agents).collect()
}

/// Refuses a version that gives a member, a seat, or an external party a name a team runtime reserves
/// (`RESERVED_NAMES`), which the current version does not already have: a runtime would read a decision by
/// it as one by that name. One that is already there is kept, so that an org that has one still signs.
pub(crate) fn refuse_new_reserved_ids(node: &Node, body: &OrgDefinition) -> Result<()> {
    let before = node.store().load_org(&body.org);
    let kept: Vec<&Id> = before
        .as_ref()
        .map(|doc| {
            identities(&doc.body)
                .into_iter()
                .map(|(_, id)| id)
                .collect()
        })
        .unwrap_or_default();
    let taken = identities(body)
        .into_iter()
        .find(|(_, id)| is_reserved_name(id) && !kept.contains(id));
    match taken {
        Some((what, id)) => Err(Error::bad_request(format!(
            "{id} is a name a team runtime reserves, so it cannot be the id of {what}"
        ))),
        None => Ok(()),
    }
}

/// Signs a version with `sign`, a root signer the caller holds (one signature, or a run of them after one
/// presence prompt: `RootKeys::with_signer`).
pub(crate) fn sign_by(node: &Node, body: OrgDefinition, sign: &RootSigner) -> Result<SignedOrg> {
    // A version the root signs never carries a waiting recovery, so signing any version cancels it.
    let mut body = body;
    body.root.pending = None;
    body.validate().map_err(Error::bad_request)?;
    refuse_too_large(&body)?;
    refuse_new_hidden_labels(node, &body)?;
    refuse_new_reserved_ids(node, &body)?;
    let org = body.org.clone();
    let signed = Signed::sign_with(Kind::Org, body, node.account(), sign)
        .map_err(|error| Error::internal(error.to_string()))?;
    signed.map_err(|why| {
        Error::new(
            ErrorKind::Forbidden,
            format!("the root key of {org} did not sign: {why}"),
        )
    })
}

/// The most bytes a version's definition has, as it travels (`wire::encoded_len`), when this node signs it. Another node reads at most 2 MiB of an
/// answer, and the versions route answers at least one version, so a larger one could never be read from here. It is
/// a check on what is written, not part of `validate`: a node takes a version of any size that `validate` takes.
pub const MAX_VERSION_BYTES: usize = 1536 * 1024;

fn refuse_too_large(body: &OrgDefinition) -> Result<()> {
    let size = agency_proto::wire::encoded_len(body);
    if size > MAX_VERSION_BYTES {
        return Err(Error::bad_request(format!(
            "the definition would be {size} bytes, and a version is at most {MAX_VERSION_BYTES}, so other nodes can read it"
        )));
    }
    Ok(())
}

/// Whether this node holds the org's root key: its own root key, or the account key for an org made
/// before root keys were kept apart.
pub fn is_root(node: &Node, doc: &SignedOrg) -> bool {
    let root = &doc.body.root;
    root.account == node.account()
        && (root.public_key == node.key().public()
            || node.root_keys().may_hold(&doc.body.org, &root.public_key))
}

/// Saves a new version and queues it for every other node that hosts one of the org's teams. Teams that
/// run here are skipped even if their place names another origin.
pub(crate) fn publish(node: &Node, doc: &SignedOrg) -> Result<()> {
    keep_org(node, doc)?;
    let me = node.url();
    let targets = doc
        .body
        .teams()
        .filter(|team| !node.runs_here(&doc.body.org, &team.id))
        .map(|team| team.node)
        .filter(|url| url != &me)
        .collect();
    queue_for(node, doc, targets)
}

/// Queues `doc` for each of the nodes, once each.
fn queue_for(node: &Node, doc: &SignedOrg, mut targets: Vec<String>) -> Result<()> {
    targets.sort();
    targets.dedup();
    let now = node.now_text();
    for to in targets {
        enqueue(
            node,
            &Parcel::new(to, ParcelBody::Org(Box::new(doc.clone())), &now),
        )?;
    }
    Ok(())
}

/// The teams `previous` lists and `next` does not.
fn removed_teams(previous: &OrgDefinition, next: &OrgDefinition) -> Vec<TeamPlace> {
    let is_listed = |team: &TeamPlace| next.team(&team.id).is_some();
    previous.teams().filter(|team| !is_listed(team)).collect()
}

/// Queues the version that removes a team for that team's own node as well. Versions go to the nodes of
/// the teams still listed, so without this the node of a removed team would not hear it was removed.
fn tell_removed(node: &Node, previous: &OrgDefinition, doc: &SignedOrg) -> Result<()> {
    let me = node.url();
    let kept: Vec<String> = doc.body.teams().map(|team| team.node).collect();
    let targets = removed_teams(previous, &doc.body)
        .into_iter()
        .map(|team| team.node)
        .filter(|url| url != &me && !kept.contains(url))
        .collect();
    queue_for(node, doc, targets)
}

/// A root key this node made for a recovery that was then cancelled will sign nothing: it is forgotten.
fn forget_cancelled_root(node: &Node, previous: &SignedOrg, next: &SignedOrg) {
    let made = previous
        .body
        .root
        .pending
        .as_ref()
        .and_then(|one| one.public_key.as_ref());
    let Some(made) = made else { return };
    let is_cancelled = next.body.root.pending.is_none() && &next.body.root.public_key != made;
    if is_cancelled && node.root_keys().holds(&next.body.org, made) {
        let _ = node.root_keys().forget(&next.body.org, made);
    }
}

/// After a version that names a new root (signed by the old one, as `verify_successor` checked), the
/// trust this node keeps for the org moves to the new root, so a later first copy is checked against it.
fn follow_new_root(node: &Node, previous: &SignedOrg, next: &SignedOrg) -> Result<()> {
    let (old, new) = (&previous.body.root.public_key, &next.body.root.public_key);
    if old == new {
        return Ok(());
    }
    let (org, from, to) = (&next.body.org, old.fingerprint(), new.fingerprint());
    node.update_config(|config| config.retrust(org, &from, to))
}

/// A team the org removed has no view to keep: this node's replica of it is deleted.
fn forget_removed(node: &Node, previous: &OrgDefinition, next: &OrgDefinition) -> Result<()> {
    for team in removed_teams(previous, next) {
        node.store().delete_replica(&next.org, &team.id)?;
    }
    Ok(())
}

/// Creates an org with this node's account as its root key and only member.
pub fn create(node: &Node, org: Id, label: String) -> Result<SignedOrg> {
    let is_known = node.config().trusted_fingerprint(&org).is_some();
    if is_known || node.store().load_org(&org).is_some() {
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

/// The lock of `org`'s versions, held by a writer of a version from reading the current one to saving the next. A
/// command of the CLI waits for another one; the node that serves never waits, since a command may hold the lock
/// across the owner's presence prompt: it answers 503 at once, and the asker tries again.
pub(crate) fn hold_versions(node: &Node, org: &Id) -> Result<Box<dyn Send>> {
    node.store()
        .lock_versions(org, !node.is_serving())?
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
    let _versions = crate::orgs::hold_versions(node, org)?;
    let current = load(node, org)?;
    if !is_root(node, &current) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("this node does not hold the root key of org {org}"),
        ));
    }
    let mut body = OrgDefinition::successor_of(&current, node.now_text());
    edit(&mut body)?;
    crate::unit_delegations::refuse_removing_delegated(&body)?;
    capabilities::check_before_signing(node, &current.body, &body)?;
    let doc = sign(node, body)?;
    before_publish(&doc)?;
    publish(node, &doc)?;
    forget_cancelled_root(node, &current, &doc);
    tell_removed(node, &current.body, &doc)?;
    forget_removed(node, &current.body, &doc.body)?;
    Ok(doc)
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

/// A team that runs on this node, while its org places it elsewhere (or not at all). It still runs and
/// is served here, but other nodes look for it at `place`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Misplaced {
    pub org: Id,
    pub team: Id,
    pub place: Option<String>,
}

/// The hosted teams whose place in their org is not this node's URL.
pub fn misplaced_teams(node: &Node) -> Vec<Misplaced> {
    let config = node.config();
    let misplaced = config.teams.iter().filter_map(|hosted| {
        let doc = node.store().load_org(&hosted.org);
        let place = doc
            .as_ref()
            .and_then(|doc| doc.body.team(&hosted.team))
            .map(|place| place.node.clone());
        (place.as_deref() != Some(config.url.as_str())).then(|| Misplaced {
            org: hosted.org.clone(),
            team: hosted.team.clone(),
            place,
        })
    });
    misplaced.collect()
}

/// An entry of a hosted team's `people` map that names an id the org has no member, seat, or external party
/// for: a request addressed to that name is answered by no one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownAddressee {
    pub org: Id,
    pub team: Id,
    /// The runtime name, the entry's key.
    pub name: String,
    /// The id the name maps to.
    pub id: Id,
}

/// The entries of the hosted teams' `people` maps that name no member, seat, or external party of the org
/// as this node has it. A team of an org this node has no definition of is left out: what it names cannot
/// be judged yet.
pub fn unknown_addressees(node: &Node) -> Vec<UnknownAddressee> {
    let config = node.config();
    let mut found = vec![];
    for hosted in &config.teams {
        let Some(doc) = node.store().load_org(&hosted.org) else {
            continue;
        };
        let body = &doc.body;
        for (name, id) in &hosted.people {
            let is_known = body
                .people
                .iter()
                .any(|one| &one.id == id || one.formerly.contains(id))
                || body.agents().iter().any(|one| &one.id == id)
                || body.seats.iter().any(|one| &one.id == id)
                || body.externals.iter().any(|one| &one.id == id);
            if !is_known {
                found.push(UnknownAddressee {
                    org: hosted.org.clone(),
                    team: hosted.team.clone(),
                    name: name.clone(),
                    id: id.clone(),
                });
            }
        }
    }
    found
}

/// The entries of the hosted teams' `people` maps that name an agent of the org or an account that only hosts teams.
/// Neither signs a decision, so a request addressed to the name goes to the team's owner (`views::answerers`),
/// which `agency status` says.
pub fn addressees_that_sign_nothing(node: &Node) -> Vec<UnknownAddressee> {
    let config = node.config();
    let mut found = vec![];
    for hosted in &config.teams {
        let Some(doc) = node.store().load_org(&hosted.org) else {
            continue;
        };
        for (name, id) in &hosted.people {
            if doc.body.signs_no_decision(id) {
                found.push(UnknownAddressee {
                    org: hosted.org.clone(),
                    team: hosted.team.clone(),
                    name: name.clone(),
                    id: id.clone(),
                });
            }
        }
    }
    found
}

/// The teams this node hosts whose owner is an account that only hosts teams: the requests that go to the owner are
/// then answered by no one, which `agency status` says.
pub fn teams_owned_by_node_accounts(node: &Node) -> Vec<(Id, Id, Id)> {
    let config = node.config();
    config
        .teams
        .iter()
        .filter(|hosted| {
            node.store().load_org(&hosted.org).is_some_and(|doc| {
                doc.body
                    .people
                    .iter()
                    .any(|one| one.id == hosted.owner && one.is_node())
            })
        })
        .map(|hosted| {
            (
                hosted.org.clone(),
                hosted.team.clone(),
                hosted.owner.clone(),
            )
        })
        .collect()
}

/// The org definition for a member's signed read, or for anyone with an open invite code.
pub fn read_definition(
    node: &Node,
    org: &Id,
    code: Option<&str>,
    auth: &ReadAuth,
    path: &str,
) -> Result<SignedOrg> {
    let doc = node.store().load_org(org);
    let has_invite = code.is_some_and(|code| open_invite(node, org, code).is_some());
    if !has_invite {
        let definition = doc.as_ref().map(|doc| &doc.body);
        verify_read_once(node, definition, doc.is_some(), auth, "GET", path)?;
        return doc
            .ok_or_else(|| unseen::refused("an invite code for an org this node does not have"));
    }
    let doc =
        doc.ok_or_else(|| unseen::refused("an invite code for an org this node does not have"))?;
    Ok(last_by_root(node, doc))
}

/// For an invite: the newest version the root key signed, which the joiner checks against the link's fingerprint
/// before it says anything. A version a unit's key signed proves nothing about the root key, and the joiner takes
/// the versions after it once it is a member (agency#684).
fn last_by_root(node: &Node, latest: SignedOrg) -> SignedOrg {
    let org = latest.body.org.clone();
    let mut version = latest.body.version;
    let mut doc = latest.clone();
    while doc.unit.is_some() && version > 1 {
        version -= 1;
        match node.store().load_org_version(&org, version) {
            Some(before) => doc = before,
            None => return latest,
        }
    }
    doc
}

/// Accepts a definition sent by another node: with a copy, only its next version; without one, only a
/// version signed by the root key whose fingerprint this node trusts. A definition not signed by the
/// root key this node knows for the org (the current one, or the trusted one) is refused like an
/// unknown org (see `unseen`), so only the root's node learns which version this node has.
pub async fn receive(node: &Node, doc: SignedOrg) -> Result<()> {
    // Anyone can send a definition, so nobody waits for the write lock for one that no key this node
    // accepts signed. What is read here may change before the lock is taken, so it is checked again under it.
    if !is_taken(node, &doc) {
        refuse_unsigned(node, node.store().load_org(&doc.body.org).as_ref(), &doc)?;
    }
    let _guard = node.write_lock().lock().await;
    let org = doc.body.org.clone();
    // A version from another node is a writer of a version too: it waits for no command, and a sender whose
    // version is refused with 503 sends it again.
    let _versions = hold_versions(node, &org)?;
    let Some(current) = node.store().load_org(&org) else {
        return receive_first(node, doc);
    };
    // A version this node already took, byte for byte, is answered as taken. It is checked by its
    // digest against this node's own history before any signature: a version that named a new root is
    // signed by the old one, which is no longer the root of the copy here.
    if is_taken(node, &doc) {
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
    match succession {
        // A unit-signed version is taken as a root one is: its key, its mark and its subtree are checked already.
        Succession::Root | Succession::Unit { .. } => {}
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
pub fn recovery_takes_effect(node: &Node, start: &SignedOrg) -> Option<OffsetDateTime> {
    let org = &start.body.org;
    let took = node.store().recovery_started(org, start.body.version)?;
    Some(clock::parse(&took)? + Duration::seconds(RECOVERY_WAIT_SECONDS))
}

fn refuse_an_early_finish(node: &Node, start: &SignedOrg) -> Result<()> {
    let org = &start.body.org;
    match recovery_takes_effect(node, start) {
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
fn is_taken(node: &Node, doc: &SignedOrg) -> bool {
    node.store()
        .load_org_version(&doc.body.org, doc.body.version)
        .is_some_and(|kept| kept.digest() == doc.digest())
}

/// Refuses a definition that is not signed by a key this node accepts for the org: against the copy it has, the root
/// key or the recovery key of that copy; without one, the root key it trusts.
fn refuse_unsigned(node: &Node, current: Option<&SignedOrg>, doc: &SignedOrg) -> Result<()> {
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
    if !unseen::check(doc, Kind::Org, key) && !is_by_recovery() && !is_by_unit_key(current, doc) {
        return Err(unseen::refused(format!(
            "a definition of {org} signed as {}, not with the root key of this node's copy",
            doc.signer
        )));
    }
    Ok(())
}

/// Whether a unit's key of `current` signed `doc`: only that, before the lock; the mark and what the key may change
/// are checked with the rest of the version.
fn is_by_unit_key(current: &SignedOrg, doc: &SignedOrg) -> bool {
    let Some(unit) = &doc.unit else {
        return false;
    };
    current
        .body
        .root
        .delegations
        .iter()
        .find(|one| &one.unit == unit)
        .is_some_and(|one| doc.signer == one.account && doc.verify_unit(&one.public_key))
}

fn refuse_untrusted_first(node: &Node, doc: &SignedOrg) -> Result<()> {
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

fn receive_first(node: &Node, doc: SignedOrg) -> Result<()> {
    refuse_untrusted_first(node, &doc)?;
    if doc.body.version == 1 {
        verify_genesis(&doc).map_err(Error::bad_request)?;
    }
    doc.body.validate().map_err(Error::bad_request)?;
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
    let doc = node.store().load_org(org);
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
        let doc = node.store().load_org_version(org, version).ok_or_else(|| {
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
        let auth = sign_for_peer(node, org, origin, &path);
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

#[cfg(test)]
mod tests {
    use super::labels;
    use agency_proto::keys::AccountKey;
    use agency_proto::org::Root;
    use agency_proto::org_units::Agent;
    use agency_proto::{Id, OrgDefinition};

    #[test]
    fn an_agent_s_label_is_checked_like_every_other_label() {
        let id = |raw: &str| Id::parse(raw).unwrap();
        let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
        let body = OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            root,
            "2026-11-28T00:00:00Z".into(),
        )
        .with_agents(vec![Agent::new(id("lead"), "Lead\u{202e}", None)]);
        let found = labels(&body);
        assert!(
            found.contains(&("agent lead".to_owned(), "Lead\u{202e}".to_owned())),
            "{found:?}"
        );
    }
}
