//! An org's change history in words (docs/protocol.md, "Org definition"): every version this node keeps, which key
//! signed it, and what it changed. The versions are signed and each names the one before it, so this is a record
//! no one can rewrite; these are only its words.
use crate::change_words::every_change_with_fields;
use crate::error::Result;
use crate::node::Node;
use crate::orgs::load;
use crate::push_versions::{readable, UnreadVersion};
use agency_proto::agent_unit_keys::delegation_of;
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::history::{ChangeKind, ChangeSubject, HistoryChange, HistorySigner, SignerKey};
pub use agency_proto::history::{HistoryEntry, SignatureCheck};
use agency_proto::org::{printable, verify_successor, Person, SignedOrg, Succession};
use agency_proto::{Id, Kind, OrgDefinition};
use std::collections::BTreeSet;

mod bound;
pub use bound::within_the_most;

/// Which key of `before` (or, for the first version, of the version itself) signed `doc`: in words and as fields,
/// worked out together so that the two never disagree.
fn signer_of(before: Option<&SignedOrg>, doc: &SignedOrg) -> Option<(String, HistorySigner)> {
    if let (Some(unit), Some(before)) = (&doc.unit, before) {
        return unit_signer_of(before, doc, unit);
    }
    let keyed = &before.unwrap_or(doc).body;
    let root = &keyed.root;
    if doc.verify(Kind::Org, &root.public_key) {
        let words = format!("root key {}", root.public_key.fingerprint());
        return Some((words, holder(SignerKey::Root, keyed, &root.account)));
    }
    let recovery = root
        .recovery
        .as_ref()
        .filter(|key| doc.verify(Kind::Org, key))?;
    let fields = HistorySigner {
        key: SignerKey::Recovery,
        member: None,
        name: None,
    };
    Some((format!("recovery key {}", recovery.fingerprint()), fields))
}

/// The signer fields of a key that the account `account` holds, with the member of that account in `definition`.
fn holder(key: SignerKey, definition: &OrgDefinition, account: &Id) -> HistorySigner {
    let person: Option<&Person> = definition.people.iter().find(|one| &one.account == account);
    HistorySigner {
        key,
        member: person.map(|person| person.id.clone()),
        name: person.map(|person| printable(&person.label)),
    }
}

/// A version a unit's key signed is read with the whole rule: the key, the mark, and what that key may change. The key
/// of a person and the key of an agent are told apart, and an agent's note is quoted last, as the words of whoever
/// asked the agent, which decide nothing.
fn unit_signer_of(
    before: &SignedOrg,
    doc: &SignedOrg,
    unit: &Id,
) -> Option<(String, HistorySigner)> {
    if let Some(version) = agent_version(before, doc) {
        let note = version
            .note
            .map(|note| format!(", asked as \"{note}\""))
            .unwrap_or_default();
        let words = format!(
            "agent {}, with key {} of unit {unit}, marked by the root's node{note}",
            version.agent, version.key
        );
        let agent = before
            .body
            .agents()
            .iter()
            .find(|one| one.id == version.agent);
        let fields = HistorySigner {
            key: SignerKey::Agent,
            member: None,
            name: agent.map(|one| printable(&one.label)),
        };
        return Some((words, fields));
    }
    let is_taken = verify_successor(before, doc) == Ok(Succession::Unit { unit: unit.clone() });
    let delegation = before
        .body
        .root
        .delegations
        .iter()
        .find(|one| &one.unit == unit)?;
    is_taken.then(|| {
        let words = format!(
            "{}, with key {} of unit {unit}, marked by the root's node",
            delegation.account,
            delegation.public_key.fingerprint()
        );
        let fields = holder(SignerKey::Unit, &before.body, &delegation.account);
        (words, fields)
    })
}

/// A version an agent's unit key signed, as `verify_successor` takes it.
struct AgentVersion {
    agent: Id,
    key: String,
    note: Option<String>,
}

/// What `doc` shows of the agent that signed it, when `before` holds the agent's delegation of the unit it names and the
/// whole rule takes it.
fn agent_version(before: &SignedOrg, doc: &SignedOrg) -> Option<AgentVersion> {
    let unit = doc.unit.as_ref()?;
    let delegation = delegation_of(&before.body, unit)?;
    let is_taken =
        verify_successor(before, doc) == Ok(Succession::AgentUnit { unit: unit.clone() });
    is_taken.then(|| AgentVersion {
        agent: delegation.agent.clone(),
        key: delegation.public_key.fingerprint(),
        note: doc.note.as_deref().map(printable),
    })
}

/// The entry of `doc`, given the last version before it that this node keeps (`kept_before`).
fn entry(kept_before: Option<&SignedOrg>, doc: &SignedOrg) -> HistoryEntry {
    let version = doc.body.version;
    // The version just before: none for the first, and unknown when the last kept one is older.
    let just_before = kept_before.filter(|before| before.body.version + 1 == version);
    let is_known = version == 1 || just_before.is_some();
    let (signed_by, signer) = is_known
        .then(|| signer_of(just_before, doc))
        .flatten()
        .unzip();
    let signature = match (is_known, &signed_by) {
        (false, _) => SignatureCheck::NotChecked,
        (true, Some(_)) => SignatureCheck::Valid,
        (true, None) => SignatureCheck::Invalid,
    };
    let follows = match just_before {
        Some(before) => Some(doc.body.prev.as_deref() == Some(before.digest().as_str())),
        None if version == 1 => Some(doc.body.prev.is_none()),
        None => None,
    };
    let (changes, change_details): (Vec<String>, Vec<HistoryChange>) = match kept_before {
        Some(before) => every_change_with_fields(&before.body, &doc.body)
            .into_iter()
            .unzip(),
        None => (
            vec![format!("create the org {}", printable(&doc.body.label))],
            vec![HistoryChange::new(ChangeKind::Added, ChangeSubject::Org)
                .with_name(&doc.body.label)
                .with_says_all(true)],
        ),
    };
    let agent = just_before.and_then(|before| agent_version(before, doc));
    HistoryEntry {
        version,
        at: Some(doc.body.at.clone()),
        signature: Some(signature),
        unit: doc.unit.clone().filter(|_| signed_by.is_some()),
        agent: agent.as_ref().map(|version| version.agent.clone()),
        note: agent.and_then(|version| version.note),
        signed_by,
        signer,
        follows,
        compared_with: kept_before
            .filter(|_| just_before.is_none())
            .map(|before| before.body.version),
        changes,
        change_details: Some(change_details),
        is_kept: true,
    }
}

/// The entries of the versions an agent's unit key signed among the newest `count` versions of `org`, signed at or after
/// `since`, oldest first. It loads those versions and the one before them, and no older one, so that the push pass that
/// asks every 30 seconds does not read a long history each time. It is the push's alone: a version that cannot be read is
/// put in `unread` and read as one this node does not keep, so there is no entry of it nor of the one after it.
pub(crate) fn recent_agent_entries(
    node: &Node,
    org: &Id,
    count: u64,
    since: OffsetDateTime,
    unread: &mut BTreeSet<UnreadVersion>,
) -> Result<Vec<HistoryEntry>> {
    let current = load(node, org)?;
    let first = current.body.version.saturating_sub(count);
    let mut before: Option<SignedOrg> = first
        .checked_sub(1)
        .and_then(|version| readable(node, org, version, unread));
    let mut entries = vec![];
    for version in first..=current.body.version {
        let Some(doc) = readable(node, org, version, unread) else {
            before = None;
            continue;
        };
        let is_recent = clock::parse(&doc.body.at).is_some_and(|at| at >= since);
        if is_recent
            && before
                .as_ref()
                .and_then(|before| agent_version(before, &doc))
                .is_some()
        {
            entries.push(entry(before.as_ref(), &doc));
        }
        before = Some(doc);
    }
    Ok(entries)
}

/// Whether a read of the history asks for `version`, which `doc` is (none when this node does not keep it) and `before`
/// is the last one kept before it.
fn is_wanted(
    query: &HistoryQuery,
    version: u64,
    doc: Option<&SignedOrg>,
    before: Option<&SignedOrg>,
) -> bool {
    let is_in_time = doc.is_none_or(|doc| {
        let at = clock::parse(&doc.body.at);
        query
            .since
            .is_none_or(|since| at.is_none_or(|at| at >= since))
    });
    let is_agents = || {
        doc.zip(before)
            .is_some_and(|(doc, before)| agent_version(before, doc).is_some())
    };
    version > query.after && is_in_time && (!query.is_agents_only || is_agents())
}

/// What a read of the history asks for.
#[derive(Clone, Copy, Debug)]
pub struct HistoryQuery {
    /// Only the versions signed at or after this time (a version this node does not keep is always listed).
    pub since: Option<OffsetDateTime>,
    /// Only the versions above this number.
    pub after: u64,
    /// At most this many entries.
    pub limit: usize,
    /// Only the versions an agent's unit key signed: what the owner can see and undo.
    pub is_agents_only: bool,
}

impl HistoryQuery {
    /// Every version, as `agency audit` lists them.
    pub fn all(since: Option<OffsetDateTime>) -> Self {
        Self {
            since,
            after: 0,
            limit: usize::MAX,
            is_agents_only: false,
        }
    }
}

/// The entries a read asked for, and whether more would have followed them.
pub struct HistoryPage {
    pub entries: Vec<HistoryEntry>,
    pub is_cut: bool,
}

/// The history of `org` from its first version to the one this node holds now, oldest first, as `query` asks. A
/// version that is not returned (at or below `after`, or signed before `since`) is loaded, since the next one is
/// compared with it, but its signature is not checked and its changes are not worded.
pub fn org_history_page(node: &Node, org: &Id, query: &HistoryQuery) -> Result<HistoryPage> {
    let current = load(node, org)?;
    let mut before: Option<SignedOrg> = None;
    let mut entries = vec![];
    for version in 1..=current.body.version {
        let doc = node.store().load_org_version(org, version)?;
        let is_wanted = is_wanted(query, version, doc.as_ref(), before.as_ref());
        if is_wanted && entries.len() >= query.limit {
            return Ok(HistoryPage {
                entries,
                is_cut: true,
            });
        }
        match doc {
            None if is_wanted => entries.push(HistoryEntry {
                version,
                at: None,
                signature: None,
                signed_by: None,
                signer: None,
                follows: None,
                compared_with: None,
                unit: None,
                agent: None,
                note: None,
                changes: vec![],
                change_details: None,
                is_kept: false,
            }),
            None => {}
            Some(doc) => {
                if is_wanted {
                    entries.push(entry(before.as_ref(), &doc));
                }
                before = Some(doc);
            }
        }
    }
    Ok(HistoryPage {
        entries,
        is_cut: false,
    })
}

/// The history of `org` from its first version to the one this node holds now, oldest first; with `since`, only the
/// versions signed at or after it.
pub fn org_history(
    node: &Node,
    org: &Id,
    since: Option<OffsetDateTime>,
) -> Result<Vec<HistoryEntry>> {
    org_history_page(node, org, &HistoryQuery::all(since)).map(|page| page.entries)
}
