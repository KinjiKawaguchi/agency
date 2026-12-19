//! This node as its home org's definition describes it (agency#4633, `nodes[]`): the entry for this node's origin in the
//! definition of the org `homeOrg` in `config.json` names, and no other org's. A node in two orgs is set up only by its
//! own org, never by the root of another.
//!
//! What the entry decides, and what it leaves to `config.json`:
//! - the funding threshold: the signed `sevenDayThreshold` applies to every source when the entry has one; each source
//!   keeps its own otherwise;
//! - who may read the funding in the home org: the signed `readers` narrow `federation.fundingReaders` and never add to
//!   it, so a member only one of them lists is refused. A read in another org is decided by the local list alone.
use crate::config::{FundingConfig, NodeConfig};
use crate::error::Result;
use crate::ports::OrgStore;
use agency_proto::client::home_node_origin;
use agency_proto::org_nodes::OrgNode;
use agency_proto::{Id, OrgDefinition};

/// The entry of this node in `home`, when `home` is the definition of the node's home org and describes the node's
/// origin. Another org's definition gives none, whatever it says of this node.
pub fn own_entry(config: &NodeConfig, home: &OrgDefinition) -> Option<OrgNode> {
    if config.home_org.as_ref() != Some(&home.org) {
        return None;
    }
    let origin = home_node_origin(&config.url)?;
    home.node(&origin).cloned()
}

/// This node's entry, read from the definition of its home org the store keeps: none when `config.json` names no home
/// org, the node keeps no definition of it, or the definition does not describe this node. A definition the node keeps
/// and cannot read is an error, never taken for no entry.
pub fn load_own_entry(
    config: &NodeConfig,
    store: &(impl OrgStore + ?Sized),
) -> Result<Option<OrgNode>> {
    let Some(org) = &config.home_org else {
        return Ok(None);
    };
    // Shared, not copied: a read of a team asks it every time (agency#1082).
    let kept = store.load_org_shared(org)?;
    Ok(kept.and_then(|doc| own_entry(config, &doc.body)))
}

/// The line the node logs once when it starts, when `homeOrg` is set and yet the node can take no entry from it: it keeps
/// no definition of the org, or its own `url` is no origin to find itself by. The node then runs on its local funding
/// readers and thresholds only, and says so. A definition it keeps and cannot read is not this case: a funding read in
/// that org is refused until it can be read.
pub fn warning_at_start(config: &NodeConfig, store: &(impl OrgStore + ?Sized)) -> Option<String> {
    let org = config.home_org.as_ref()?;
    if home_node_origin(&config.url).is_none() {
        return Some(format!(
            "homeOrg is {org}, but this node's url is no origin to find its entry by: it uses its local funding readers and thresholds only"
        ));
    }
    match store.load_org(org) {
        Ok(None) => Some(format!(
            "homeOrg is {org}, which this node keeps no definition of: it uses its local funding readers and thresholds only"
        )),
        Ok(Some(_)) | Err(_) => None,
    }
}

/// The node's funding sources, each with the threshold `entry` gives when it gives one, else with its own.
pub fn funding_sources(config: &NodeConfig, entry: Option<&OrgNode>) -> Vec<FundingConfig> {
    let signed = entry
        .and_then(|node| node.funding.as_ref())
        .and_then(|rules| rules.seven_day_threshold);
    config
        .funding
        .iter()
        .cloned()
        .map(|source| match signed {
            Some(percent) => FundingConfig {
                seven_day_threshold: Some(u32::from(percent)),
                ..source
            },
            None => source,
        })
        .collect()
}

/// Whether `member` of `org`, reading with the key whose fingerprint is `key`, may read this node's funding: listed in
/// `federation.fundingReaders`, and, for a read in the home org whose entry names readers, also one of those, with the
/// same key.
pub fn may_read_funding(
    config: &NodeConfig,
    entry: Option<&OrgNode>,
    org: &Id,
    member: &Id,
    key: &str,
) -> bool {
    let is_local = config
        .federation
        .funding_readers
        .iter()
        .any(|reader| reader.is(org, member, key));
    is_local && is_within_signed(config, entry, org, member, key)
}

/// Whether the signed readers let `member` read: always for a read in another org than the home org, and for an entry
/// that names no readers; otherwise only for a reader it names with that key.
fn is_within_signed(
    config: &NodeConfig,
    entry: Option<&OrgNode>,
    org: &Id,
    member: &Id,
    key: &str,
) -> bool {
    if config.home_org.as_ref() != Some(org) {
        return true;
    }
    let readers = entry
        .and_then(|node| node.funding.as_ref())
        .map(|rules| &rules.readers[..])
        .unwrap_or_default();
    readers.is_empty()
        || readers
            .iter()
            .any(|reader| &reader.member == member && reader.key == key)
}

#[cfg(test)]
mod tests;
