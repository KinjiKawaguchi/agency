//! What a team runtime says of its members (`members` in agency-runtime/1): the facts of the harness's own member
//! list that the node needs to count the sessions that run on each funding source. Names and times only, never the
//! content of a session (docs/protocol.md, "Node and team runtime").
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use ts_rs::TS;

/// The members of a team.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RuntimeMembers {
    pub members: Vec<RuntimeMember>,
}

/// One member: whether its session runs, the funding source it runs on, and whether it waits on standby.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RuntimeMember {
    /// The member's name as the harness lists it.
    pub name: String,
    /// Whether the member's session runs now.
    pub running: bool,
    /// The id of the node's funding source the session runs on. A value only while the member runs: none when it
    /// is not running, was refused a start, or runs on a login of its own.
    #[serde(default)]
    pub source: Option<String>,
    /// The harness's own standby, none for a member that is not on standby. An expired one is not included.
    #[serde(default)]
    pub standby: Option<MemberStandby>,
}

/// Why a member waits, and since when.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemberStandby {
    pub reason: String,
    pub since: String,
}

impl RuntimeMember {
    /// The source the member's session works on now: it runs, is not on standby, and has a source.
    fn working_source(&self) -> Option<&str> {
        if !self.running || self.standby.is_some() {
            return None;
        }
        self.source.as_deref().filter(|source| !source.is_empty())
    }
}

impl RuntimeMembers {
    /// How many members work on each source: the members of no source are left out.
    pub fn working_by_source(&self) -> BTreeMap<String, u32> {
        let mut counts = BTreeMap::new();
        for source in self
            .members
            .iter()
            .filter_map(RuntimeMember::working_source)
        {
            *counts.entry(source.to_owned()).or_insert(0) += 1;
        }
        counts
    }
}
