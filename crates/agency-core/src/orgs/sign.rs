//! Signing a version of an org definition: the root key it names, the checks every version this node writes passes
//! (labels, reserved names, size), and whether this node holds the root.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::ports::RootSigner;
use agency_proto::org::SignedOrg;
use agency_proto::runtime::is_reserved_name;
use agency_proto::{Id, Kind, OrgDefinition, PublicKey, Signed};

/// Signs a version with the root key it names: version 1, or any next version that keeps the root.
pub(crate) fn sign(node: &Node, body: OrgDefinition) -> Result<SignedOrg> {
    let key = body.root.public_key.clone();
    sign_as(node, body, &key)
}

/// Signs a version with `key`, a root key this node holds: the org's own root key (`RootKeys`), or the
/// account key for an org made before root keys were kept apart. A rotation signs the version that
/// names the new root with the current one.
pub(super) fn sign_as(node: &Node, body: OrgDefinition, key: &PublicKey) -> Result<SignedOrg> {
    if key == &node.key().public() {
        return sign_by(node, body, &|text: &[u8]| Ok(node.key().sign(text)));
    }
    let before = node.store().load_org(&body.org)?;
    let purpose = crate::change_words::describe(before.as_ref().map(|doc| &doc.body), &body);
    let org = body.org.clone();
    sign_by(node, body, &|text: &[u8]| {
        node.root_keys().sign(&org, key, text, &purpose)
    })
}

/// Every label of `body`, with what it names.
pub(super) fn labels(body: &OrgDefinition) -> Vec<(String, String)> {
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
pub(super) fn ask_about_texts(body: &OrgDefinition) -> Vec<(String, &str)> {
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
    let before = node.store().load_org(&body.org)?;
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
        let is_hidden = agency_proto::org::has_hidden(text);
        if !kept_texts.contains(text) && is_hidden {
            return Err(Error::bad_request(format!(
                "what to ask {what} about has a character that could reorder or hide how it reads"
            )));
        }
    }
    Ok(())
}

/// The ids of the people, seats, external parties and agents of `body`, with what each names.
pub(crate) fn identities(body: &OrgDefinition) -> Vec<(&'static str, &Id)> {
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
    let before = node.store().load_org(&body.org)?;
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

/// What this node refuses to sign in `body`, the next version of the org it keeps, whoever wrote it: a definition that
/// does not validate or is too large to be read from here, a new hidden character, reserved id or team off the public
/// internet, and the removal of a member a node's proof names.
pub(crate) fn refuse_to_sign(node: &Node, body: &OrgDefinition) -> Result<()> {
    body.validate().map_err(Error::bad_request)?;
    refuse_too_large(body)?;
    refuse_new_hidden_labels(node, body)?;
    refuse_new_reserved_ids(node, body)?;
    let previous = node.store().load_org(&body.org)?;
    let previous = previous.as_ref().map(|doc| &doc.body);
    super::refuse_new_local_origins(node, previous, body, false)?;
    previous.map_or(Ok(()), |previous| refuse_departed_proof_key(previous, body))
}

/// Signs a version with `sign`, a root signer the caller holds (one signature, or a run of them after one
/// presence prompt: `RootKeys::with_signer`).
pub(crate) fn sign_by(node: &Node, body: OrgDefinition, sign: &RootSigner) -> Result<SignedOrg> {
    // A version the root signs never carries a waiting recovery, so signing any version cancels it.
    let mut body = body;
    body.root.pending = None;
    refuse_to_sign(node, &body)?;
    let org = body.org.clone();
    // Before anything is signed: the links of every seat this version takes out or brings back end (`seat_links`).
    let previous = node.store().load_org(&org)?;
    crate::seat_links::end_for_changed_seats(node, previous.as_ref().map(|doc| &doc.body), &body)?;
    let signed = Signed::sign_with(Kind::Org, body, node.account(), sign)
        .map_err(|error| Error::internal(error.to_string()))?;
    signed.map_err(|why| {
        Error::new(
            ErrorKind::Forbidden,
            format!("the root key of {org} did not sign: {why}"),
        )
    })
}

/// Refuses a version that removes a member whose account key a node's proof names (`departed_proof_key`): the proof
/// would go on taking their key as the node's once they have left. Every version the root's node signs passes it, a
/// take-back among them.
pub(crate) fn refuse_departed_proof_key(
    before: &OrgDefinition,
    after: &OrgDefinition,
) -> Result<()> {
    match after.departed_proof_key(before) {
        Some((node, _)) => Err(Error::new(
            ErrorKind::Conflict,
            format!(
                "the proof of node {node} names the account key of a member this version removes: \
                 change the proof first (agency node-proof). A take-back refused here suspends no key: \
                 agency unit-key-suspend stops one on its own"
            ),
        )),
        None => Ok(()),
    }
}

/// The most bytes a version's definition has, as it travels (`wire::encoded_len`), when this node signs it. Another node reads at most 2 MiB of an
/// answer, and the versions route answers at least one version, so a larger one could never be read from here. It is
/// a check on what is written, not part of `validate`: a node takes a version of any size that `validate` takes.
pub const MAX_VERSION_BYTES: usize = 1536 * 1024;

pub(super) fn refuse_too_large(body: &OrgDefinition) -> Result<()> {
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
