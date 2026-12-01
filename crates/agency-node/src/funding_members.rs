//! How many sessions run on each funding source, from the harness's list of members (`scrum member list --json`): one
//! object for each configured member, with whether it `running`, its `source` (the funding source's name, or null) and
//! its `standby` (`{ reason, since }`, or null). The harness knows which source each member runs on; the node does not.
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize)]
struct Member {
    #[serde(default)]
    source: Option<String>,
    #[serde(default)]
    running: bool,
    /// `{ reason, since }` for a member that waits on standby, null for one that does not: only whether it is there.
    #[serde(default)]
    standby: Option<serde::de::IgnoredAny>,
}

impl Member {
    /// Whether the member's session works now: it runs, and is not on standby.
    fn is_running(&self) -> bool {
        self.running && self.standby.is_none()
    }
}

/// The members running on each source in `members_json`, an array of members; members of no source are left out.
pub fn running_by_source(members_json: &str) -> Result<BTreeMap<String, u32>, String> {
    let members: Vec<Member> = serde_json::from_str(members_json)
        .map_err(|error| format!("the member list is not a JSON array of members: {error}"))?;
    let mut counts = BTreeMap::new();
    for member in members.iter().filter(|member| member.is_running()) {
        if let Some(source) = member.source.as_deref().filter(|source| !source.is_empty()) {
            *counts.entry(source.to_owned()).or_insert(0) += 1;
        }
    }
    Ok(counts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_the_running_members_of_each_source() {
        let list = r#"[
            {"name": "AgencyRed", "role": "member", "running": true, "state": "idle", "source": "max-1", "tool": "claude", "standby": null, "agencyMcp": true},
            {"name": "AgencyWeb", "running": true, "state": "busy", "source": "max-1", "standby": null},
            {"name": "AgencyCore", "running": true, "state": "waiting", "source": "max-2"},
            {"name": "AgencyHarness", "running": true, "state": "idle", "source": "max-2", "standby": {"reason": "usage", "since": "2026-12-01T00:00:00Z"}},
            {"name": "AgencyLead", "running": false, "state": "not running", "source": "max-1", "standby": null},
            {"name": "AgencyDoc", "running": true, "state": "unknown", "source": null},
            {"name": "AgencyOps", "running": true},
            {"name": "AgencyPay", "running": true, "source": ""},
            {"name": "AgencyNew", "source": "max-1"}
        ]"#;
        let counts = running_by_source(list).unwrap();
        assert_eq!(
            counts,
            BTreeMap::from([("max-1".to_owned(), 2), ("max-2".to_owned(), 1)]),
            "standby, not running, no source, and no running field are not counted; the state names are not read"
        );
    }

    #[test]
    fn an_empty_list_has_no_counts_and_anything_else_is_refused() {
        assert!(running_by_source("[]").unwrap().is_empty());
        for bad in ["", "not json", "{}", r#"{"members": []}"#, r#"["a"]"#] {
            assert!(running_by_source(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_running_that_is_not_a_boolean_is_refused() {
        assert!(running_by_source(r#"[{"running": "running", "source": "a"}]"#).is_err());
    }
}
