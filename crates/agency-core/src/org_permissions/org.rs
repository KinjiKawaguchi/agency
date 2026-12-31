//! The matching root account on the root's node. These are direct operations
//! on valid inputs. None of them is a promise about an app request or a prompt.
use super::Subject;
use crate::node::Node;
use crate::{kpis, orgs, recovery, unit_delegations};
use agency_proto::held_approval::requires_terminal;
use agency_proto::org::SignedOrg;
use agency_proto::org_permissions::{
    PermissionAction as Action, PermissionLevel as Level, PermissionLine, PermissionRule as Rule,
    PermissionScope as Scope,
};
use agency_proto::outcome::fits_kpi_limit;
use agency_proto::root_change::RootChangeKind;
use agency_proto::{Id, OrgDefinition};

pub(super) fn root_account(node: &Node, doc: &SignedOrg, who: &Subject<'_>) -> bool {
    matches!(who, Subject::Person(person) if person.account == doc.body.root.account)
        && orgs::is_root(node, doc)
}

pub(super) fn lines(node: &Node, doc: &SignedOrg, who: &Subject<'_>) -> Vec<PermissionLine> {
    let body = &doc.body;
    if !root_account(node, doc, who) || body.root.pending.is_some() {
        return vec![];
    }
    let org = Scope::Org {
        org: body.org.clone(),
    };
    let mut lines = vec![
        direct(
            Action::AddKpi,
            org.clone(),
            fits_kpi_limit(body.kpis.len() + 1),
            Rule::KpiLimit,
        ),
        direct(
            Action::SetFirstRecoveryKey,
            org.clone(),
            recovery::check_first(body).is_ok(),
            Rule::RecoveryKeyExists,
        ),
    ];
    for kpi in &body.kpis {
        let scope = Scope::Kpi {
            org: body.org.clone(),
            kpi: kpi.id.clone(),
        };
        lines.push(root(Action::ChangeKpi, scope.clone()));
        lines.push(direct(
            Action::RemoveKpi,
            scope,
            kpis::check_removal(body, &kpi.id).is_ok(),
            Rule::KpiInUse,
        ));
    }
    lines.extend(delegations(body));
    lines.extend(terminal_only(org));
    lines
}

fn terminal_only(org: Scope) -> impl Iterator<Item = PermissionLine> {
    [
        (Action::ApproveHeldUnit, RootChangeKind::UnitChange),
        (Action::ApproveHeldKpi, RootChangeKind::AddKpi),
    ]
    .into_iter()
    // A universal exclusion holds regardless of device, presence and capacity.
    // No positive answer follows from the absence of this exclusion.
    .filter(|(_, kind)| requires_terminal(*kind))
    .map(move |(action, _)| PermissionLine {
        action,
        scope: org.clone(),
        rule: Rule::TerminalOnly,
        level: Level::Cannot,
    })
}

fn root(action: Action, scope: Scope) -> PermissionLine {
    PermissionLine {
        action,
        scope,
        rule: Rule::RootNode,
        level: Level::Can,
    }
}

fn direct(action: Action, scope: Scope, allowed: bool, refusal: Rule) -> PermissionLine {
    if allowed {
        root(action, scope)
    } else {
        PermissionLine {
            action,
            scope,
            rule: refusal,
            level: Level::Cannot,
        }
    }
}

fn delegations(body: &OrgDefinition) -> impl Iterator<Item = PermissionLine> + '_ {
    let single = body.root.delegations.iter().map(|d| (&d.unit, Vec::new()));
    let delegated = &body.root.agent_delegations;
    let branches = delegated.iter().map(|d| {
        let also_removes = unit_delegations::chain(delegated, &d.unit)
            .into_iter()
            .skip(1)
            .cloned()
            .collect::<Vec<Id>>();
        (&d.unit, also_removes)
    });
    single.chain(branches).map(|(unit, also_removes)| {
        root(
            Action::RemoveDelegation,
            Scope::Delegation {
                unit: unit.clone(),
                also_removes,
            },
        )
    })
}
