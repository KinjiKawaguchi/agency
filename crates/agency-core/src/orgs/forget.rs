//! Forgetting an org that is no longer used, on its root's node (`agency org-forget`): one with no team on any node
//! and no member but the root's person. Its definition, its history and its marks move into a dated archive of the data
//! directory, its root key and sequencer key into a dated archive of their stores, and the node no longer has the org:
//! it lists it nowhere, so the apps stop listing it at their next read.
//!
//! Nothing is signed and nothing is sent: an org that no other node takes part in has no one to tell. The owner
//! confirms with the root key's own check (a keychain's presence, a passphrase), which `forget` asks before it moves
//! anything.
use super::{hold_versions, is_root, load};
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use agency_proto::org::SignedOrg;
use agency_proto::{Id, PublicKey};

/// What keeps an org in use, each in words the owner reads: a team and its node, a member other than the root's
/// person, a team this node still runs, a change held for the owner's signature.
pub fn still_used(node: &Node, doc: &SignedOrg) -> Result<Vec<String>> {
    let org = &doc.body.org;
    let config = node.config();
    let hosted = config.teams.iter().filter(|one| &one.org == org);
    let held = node.store().pending_roots()?;
    let held = held
        .iter()
        .filter(|one| &one.org == org && one.signed_version.is_none());
    Ok(in_definition(doc)
        .into_iter()
        .chain(hosted.map(|one| format!("team {} in this node's config.json", one.team)))
        .chain(held.map(|one| format!("a change held for the root's signature ({})", one.id)))
        .collect())
}

/// What the definition itself still holds: its teams, wherever they run, and its members but the root's person.
fn in_definition(doc: &SignedOrg) -> Vec<String> {
    let body = &doc.body;
    let teams = body
        .teams()
        .map(|team| format!("team {} on {}", team.id, team.node));
    let others = body
        .people
        .iter()
        .filter(|person| person.account != body.root.account)
        .map(|person| format!("member {} ({})", person.id, person.label));
    teams.chain(others).collect()
}

/// Where forgetting put what it moved: the archive of the org's files, and where each key went or why it stayed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Forgotten {
    pub archive: String,
    pub keys: Vec<KeyArchived>,
}

/// One key of the org after forgetting: `kept_at` where its store keeps it now, or `stays` why it is where it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyArchived {
    pub what: &'static str,
    pub fingerprint: String,
    pub outcome: std::result::Result<String, String>,
}

/// Forgets `org` on this node, its root's node. Refused while anything keeps it in use (`still_used`, every one named)
/// and when the root key does not confirm; nothing is moved then. The definition's files move last, so a failure on
/// the way leaves the org where it was, and running the command again moves what is left.
pub fn forget(node: &Node, org: &Id) -> Result<Forgotten> {
    let _versions = hold_versions(node, org)?;
    let current = load(node, org)?;
    if !is_root(node, &current) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            format!("this node does not hold the root key of org {org}"),
        ));
    }
    let uses = still_used(node, &current)?;
    if !uses.is_empty() {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!(
                "org {org} is still used, so it was not forgotten: {}",
                uses.join("; ")
            ),
        ));
    }
    let name = archive_name(node, org);
    confirm(node, &current, &name)?;
    crate::holds::forget_org(node, org)?;
    let archive = node.store().archive_org(org, &name)?;
    node.update_config(|config| config.untrust(org))?;
    Ok(Forgotten {
        archive,
        keys: archive_keys(node, &current, &name),
    })
}

/// The archive's name: the moment by this node's clock, to the second, and the org, so that one sorts by date and
/// two forgets of the same id never meet.
fn archive_name(node: &Node, org: &Id) -> String {
    let at = node.now();
    format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z-{org}",
        at.year(),
        u8::from(at.month()),
        at.day(),
        at.hour(),
        at.minute(),
        at.second()
    )
}

/// The root key's own check, with what is about to happen in its words. A root that is still the account key asks
/// nothing, as every signature of such an org does.
fn confirm(node: &Node, current: &SignedOrg, name: &str) -> Result<()> {
    let org = &current.body.org;
    let key = &current.body.root.public_key;
    if key == &node.key().public() {
        return Ok(());
    }
    let purpose = format!(
        "forget org {org}: its definition, history and keys move to the archive {name}, and this node no longer has it"
    );
    let message = format!("agency org-forget {org} {name}");
    node.root_keys()
        .sign(org, key, message.as_bytes(), &purpose)
        .map(|_| ())
        .map_err(|why| {
            Error::new(
                ErrorKind::Forbidden,
                format!("org {org} was not forgotten: the root key did not confirm ({why})"),
            )
        })
}

/// Moves the root key and the sequencer key into their stores' archives. The org is gone by then, so a key that cannot
/// move stays where it is and is named, for the owner to delete.
fn archive_keys(node: &Node, current: &SignedOrg, name: &str) -> Vec<KeyArchived> {
    let org = &current.body.org;
    let root = &current.body.root;
    let mut keys = vec![];
    if root.public_key != node.key().public() {
        keys.push(key_archived(
            "root key",
            &root.public_key,
            node.root_keys().archive(org, &root.public_key, name),
        ));
    }
    if let Some(sequencer) = &root.sequencer {
        keys.push(key_archived(
            "sequencer key",
            sequencer,
            node.sequencer_keys().archive(org, sequencer, name),
        ));
    }
    keys
}

fn key_archived(
    what: &'static str,
    key: &PublicKey,
    outcome: std::result::Result<String, String>,
) -> KeyArchived {
    KeyArchived {
        what,
        fingerprint: key.fingerprint(),
        outcome,
    }
}

#[cfg(test)]
mod tests {
    use super::in_definition;
    use agency_proto::keys::AccountKey;
    use agency_proto::org::{Person, Root, TeamPlace};
    use agency_proto::signed::{Kind, Signed};
    use agency_proto::{Id, OrgDefinition};

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    fn org(people: Vec<Person>, teams: Vec<TeamPlace>) -> agency_proto::org::SignedOrg {
        let root = AccountKey::from_seed([2; 32]);
        let body = OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            Root::new(id("alice"), root.public()),
            "2026-12-12T12:00:00Z".into(),
        )
        .with_people(people)
        .with_teams(teams);
        Signed::sign(Kind::Org, body, id("alice"), &root).unwrap()
    }

    fn person(raw: &str, label: &str) -> Person {
        Person::new(
            id(raw),
            label,
            id(raw),
            AccountKey::from_seed([raw.len() as u8; 32]).public(),
        )
    }

    #[test]
    fn the_root_s_person_alone_keeps_nothing_in_use() {
        let doc = org(vec![person("alice", "Alice")], vec![]);
        assert!(in_definition(&doc).is_empty());
    }

    #[test]
    fn every_team_and_every_other_member_is_named() {
        let doc = org(
            vec![person("alice", "Alice"), person("bob", "Bob")],
            vec![TeamPlace::new(id("app"), "App", "http://b.example:7700")],
        );
        assert_eq!(
            in_definition(&doc),
            vec![
                "team app on http://b.example:7700".to_owned(),
                "member bob (Bob)".to_owned()
            ]
        );
    }
}
