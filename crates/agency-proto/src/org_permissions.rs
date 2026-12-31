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
    #[serde(deserialize_with = "known_lines")]
    pub lines: Vec<PermissionLine>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub units: Option<Vec<PermissionUnit>>,
}

fn known_lines<'de, D: serde::Deserializer<'de>>(
    input: D,
) -> Result<Vec<PermissionLine>, D::Error> {
    let lines = Vec::<serde_json::Value>::deserialize(input)?;
    Ok(lines
        .into_iter()
        .filter_map(|line| serde_json::from_value(line).ok())
        .collect())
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

/// A team, a delegated unit, a range of removals in one version, or the org itself.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(untagged, deny_unknown_fields)]
#[ts(export)]
pub enum PermissionScope {
    Team {
        team: Id,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        party: Option<Id>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        custody: Option<Custody>,
    },
    Removals {
        unit: Id,
        minimum: u32,
        maximum: u32,
    },
    Unit {
        unit: Id,
    },
    Delegation {
        unit: Id,
        #[serde(rename = "alsoRemoves")]
        also_removes: Vec<Id>,
    },
    Kpi {
        org: Id,
        kpi: Id,
    },
    Org {
        org: Id,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "kind"
)]
#[ts(export)]
pub enum PermissionUnit {
    #[serde(rename = "person")]
    PersonKey {
        unit: Id,
        departments: Vec<Id>,
        teams: Vec<Id>,
        agents: Vec<Id>,
        unit_quota: u32,
        agent_quota: u32,
    },
    #[serde(rename = "agent")]
    AgentKey {
        unit: Id,
        whole_subtree: bool,
        units: Vec<Id>,
        agents: Vec<Id>,
        additional_units: u32,
        additional_agents: u32,
        removable_agents: Vec<Id>,
        removable_seats: Vec<Id>,
        retirement_slots: u32,
        until: Option<Timestamp>,
        per_hour: Option<u32>,
        per_day: Option<u32>,
        removals_per_version: Option<u32>,
        removals_per_hour: Option<u32>,
        weekly_budget_ceiling_usd: u32,
        #[ts(type = "number")]
        weekly_budget_total_usd: u64,
        #[ts(type = "number")]
        weekly_budget_limit_usd: u64,
    },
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
    InviteMember,
    SignUnitVersion,
    EditSubtree,
    EditWithinReach,
    RemoveWithinReach,
    ArmUnitChange,
    SetWeeklyBudget,
    ExceedBudgetLimit,
    ChangeDelegatedUnit,
    AddKpi,
    ChangeKpi,
    RemoveKpi,
    SetFirstRecoveryKey,
    RemoveDelegation,
    ApproveHeldUnit,
    ApproveHeldKpi,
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
    RootNode,
    PersonUnitKey,
    AgentUnitKey,
    UnitSuspended,
    PendingRecovery,
    DelegationExpired,
    RequestLimit,
    MarkLimit,
    RemovalLimit,
    Arming,
    BudgetLimit,
    KpiLimit,
    KpiInUse,
    RecoveryKeyExists,
    TerminalOnly,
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
    /// A hold spends no mark. An uncertain place on the waiting list is no answer.
    pub fn for_version(held: bool, room_for_hold: bool, can_mark: bool) -> Option<Self> {
        if held {
            room_for_hold.then_some(Self::NeedsApproval)
        } else {
            Some(Self::of(can_mark))
        }
    }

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
    fn every_hold_capacity_and_mark_result_has_one_display_decision() {
        use PermissionLevel::*;
        for held in [false, true] {
            for room in [false, true] {
                for mark in [false, true] {
                    let result = PermissionLevel::for_version(held, room, mark);
                    assert_eq!(result.is_none(), held && !room);
                    assert_eq!(result == Some(NeedsApproval), held && room);
                    assert_eq!(result == Some(Can), !held && mark);
                    assert_eq!(result == Some(Cannot), !held && !mark);
                }
            }
        }
    }

    #[test]
    fn team_only_lines_round_trip_and_unknown_actions_scopes_and_levels_are_skipped() {
        use super::PermissionGroup;
        use serde_json::json;
        let old = json!({"id":"work", "lines":[
            {"action":"messageAgent","scope":{"team":"ops","custody":"hardware"},
             "rule":"teamOwner","level":"can"}
        ]});
        let group: PermissionGroup = serde_json::from_value(old.clone()).unwrap();
        assert_eq!(serde_json::to_value(group).unwrap(), old);
        let mut future = old.clone();
        for (key, value) in [
            ("action", json!("futureAction")),
            ("level", json!("futureLevel")),
            ("scope", json!({"team":"ops", "futureRestriction":true})),
        ] {
            let mut line = old["lines"][0].clone();
            line[key] = value;
            future["lines"].as_array_mut().unwrap().push(line);
        }
        let read: PermissionGroup = serde_json::from_value(future).unwrap();
        assert_eq!(serde_json::to_value(read).unwrap(), old);
    }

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
