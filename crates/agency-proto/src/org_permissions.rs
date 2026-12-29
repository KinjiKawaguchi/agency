//! Display only. A scope the node cannot determine is absent, never a refusal.
use crate::org_chart::ChartMemberKind;
use crate::{Custody, Id, Timestamp};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct OrgPermissions {
    pub org: Id,
    #[ts(type = "number")]
    pub version: u64,
    pub kind: ChartMemberKind,
    pub id: Id,
    pub as_of: Timestamp,
    pub groups: Vec<PermissionGroup>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PermissionGroup {
    pub id: PermissionGroupId,
    pub lines: Vec<PermissionLine>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PermissionGroupId {
    See,
    Work,
    Change,
    Org,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PermissionLine {
    pub action: PermissionAction,
    pub scope: PermissionScope,
    pub rule: PermissionRule,
    pub level: PermissionLevel,
}

/// A team's offered targets only. A party identifies a seat or external party.
/// Custody distinguishes writing text from picking an option.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export, optional_fields)]
pub struct PermissionScope {
    pub team: Id,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub party: Option<Id>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custody: Option<Custody>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PermissionAction {
    ReadRequests,
    ReadTeam,
    ReadTickets,
    ReadUsage,
    AnswerRequest,
    AnswerFor,
    MessageAgent,
    SetStatus,
    Prioritize,
    Assign,
    SendRequest,
    MessageOtherAgent,
    MoveTicket,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PermissionRule {
    Addressee,
    Relay,
    Member,
    TeamOwner,
    AgentKey,
    UnitDelegation,
    MemberDevice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum PermissionLevel {
    Can,
    NeedsApproval,
    Cannot,
}

impl PermissionLevel {
    /// See and work actions admit or refuse. Neither has an owner hold.
    pub fn of(allowed: bool) -> Self {
        if allowed {
            Self::Can
        } else {
            Self::Cannot
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PermissionLevel;
    use crate::about::{About, Capability, CapabilityKind};
    use serde::Deserialize;

    #[test]
    fn only_a_pass_is_shown_as_can_and_neither_result_offers_approval() {
        for pass in [false, true] {
            let level = PermissionLevel::of(pass);
            assert_eq!(level == PermissionLevel::Can, pass);
            assert_eq!(level == PermissionLevel::Cannot, !pass);
            assert_ne!(level, PermissionLevel::NeedsApproval);
        }
    }

    /// A reader that understands orgChart and no permission line still
    /// reads the same discovery answer and contract versions.
    #[test]
    fn permissions_are_an_optional_read_with_no_new_contract() {
        #[derive(Deserialize)]
        struct ChartReader {
            capabilities: Vec<String>,
            contracts: crate::about::Contracts,
        }

        let current = About::of_release("1.0.0");
        let written = serde_json::to_vec(&current).unwrap();
        let earlier_client: ChartReader = serde_json::from_slice(&written).unwrap();
        assert!(earlier_client.capabilities.iter().any(|c| c == "orgChart"));
        assert_eq!(earlier_client.contracts, current.contracts);
        assert!(current.lists(Capability::OrgPermissions));
        assert_eq!(Capability::OrgPermissions.name(), "orgPermissions");
        assert_eq!(Capability::OrgPermissions.kind(), CapabilityKind::Feature);
        let earlier_node = About {
            capabilities: current
                .capabilities
                .iter()
                .filter(|c| *c != "orgPermissions")
                .cloned()
                .collect(),
            ..current
        };
        let read: About =
            serde_json::from_value(serde_json::to_value(earlier_node).unwrap()).unwrap();
        read.check().unwrap();
        assert!(read.lists(Capability::OrgChart));
        assert!(!read.lists(Capability::OrgPermissions));
    }
}
