//! The authority of a key for an otherwise valid version. Only the mark path
//! judges an actual successor or spends the key's request and mark allowances.
mod agent;
mod removals;

use super::Subject;
use crate::node::Node;
use crate::ports::UnitMark;
use crate::{orgs, unit_delegations, unit_versions};
use agency_proto::clock::OffsetDateTime;
use agency_proto::org::SignedOrg;
use agency_proto::org_permissions::{
    PermissionAction as Action, PermissionGroup, PermissionGroupId, PermissionLevel as Level,
    PermissionLine, PermissionRule as Rule, PermissionScope as Scope, PermissionUnit,
};
use agency_proto::unit_keys::{check_current_subtree, Delegation};
use agency_proto::{Id, OrgDefinition};

#[derive(Default)]
struct Changes {
    units: Vec<PermissionUnit>,
    lines: Vec<PermissionLine>,
}

pub(super) fn group(
    node: &Node,
    doc: &SignedOrg,
    who: &Subject<'_>,
    now: OffsetDateTime,
) -> PermissionGroup {
    let mut out = Changes::default();
    let body = &doc.body;
    if let Subject::Person(person) = who {
        if body.root.account == person.account && orgs::is_root(node, doc) {
            out.lines.push(PermissionLine {
                action: Action::InviteMember,
                scope: Scope::Org {
                    org: body.org.clone(),
                },
                rule: Rule::RootNode,
                level: Level::Can,
            });
        }
    }
    if body.is_in_units()
        && body.root.sequencer.as_ref().is_some_and(|key| {
            // The writer alone checks readability. That check can load key material.
            node.sequencer_keys().holds(&body.org, key)
        })
    {
        delegated(node, body, who, now, &mut out);
    }
    PermissionGroup {
        id: PermissionGroupId::Change,
        lines: out.lines,
        units: (!out.units.is_empty()).then_some(out.units),
    }
}

struct Read<'a> {
    node: &'a Node,
    body: &'a OrgDefinition,
    now: OffsetDateTime,
    marks: Option<Vec<UnitMark>>,
    room_for_hold: bool,
}

fn delegated(
    node: &Node,
    body: &OrgDefinition,
    who: &Subject<'_>,
    now: OffsetDateTime,
    out: &mut Changes,
) {
    let marks = std::cell::OnceCell::new();
    let read = || {
        marks.get_or_init(|| Read {
            node,
            body,
            now,
            marks: node.store().unit_marks(&body.org).ok(),
            room_for_hold: match who {
                Subject::Person(_) => false,
                Subject::Agent(id, _) => room_for_hold(node, &body.org, id),
            },
        })
    };
    match who {
        Subject::Person(person) => {
            for d in &body.root.delegations {
                if d.account == person.account {
                    person_key(read(), d, out);
                }
            }
        }
        Subject::Agent(id, _) => {
            for d in &body.root.agent_delegations {
                if &d.agent == *id {
                    agent::key(read(), d, out);
                }
            }
        }
    }
}

/// The writer releases invites and drops expired entries. The stored count is
/// an upper bound that lets us establish capacity without doing either.
fn room_for_hold(node: &Node, org: &Id, agent: &Id) -> bool {
    node.store().pending_roots().is_ok_and(|records| {
        records
            .iter()
            .filter(|one| &one.org == org && one.account() == agent)
            .count()
            < crate::pending_root::MOST_HELD_PER_ACCOUNT
    })
}

impl Read<'_> {
    fn active(&self, unit: &Id, out: &mut Changes) -> bool {
        let org = &self.body.org;
        if !self
            .node
            .unit_request_available(org, unit, unit_versions::REQUESTS_PER_HOUR, self.now)
        {
            out.refused(unit, Rule::RequestLimit);
            return false;
        }
        match unit_delegations::suspended_by(self.node, self.body, unit) {
            Err(_) => return false,
            Ok(Some(_)) => {
                out.refused(unit, Rule::UnitSuspended);
                return false;
            }
            Ok(None) => {}
        }
        if self.body.root.pending.is_some() {
            out.refused(unit, Rule::PendingRecovery);
            return false;
        }
        true
    }
}

impl Changes {
    fn refused(&mut self, unit: &Id, rule: Rule) {
        self.lines
            .push(line(unit, Action::SignUnitVersion, rule, Level::Cannot));
    }
}

fn line(unit: &Id, action: Action, rule: Rule, level: Level) -> PermissionLine {
    PermissionLine {
        action,
        scope: Scope::Unit { unit: unit.clone() },
        rule,
        level,
    }
}

fn person_key(read: &Read<'_>, d: &Delegation, out: &mut Changes) {
    if !read.active(&d.unit, out)
        || read.marks.is_none()
        || check_current_subtree(read.body, d).is_err()
    {
        return;
    }
    let (units, agents) = unit_delegations::whole_unit(read.body, &d.unit);
    let (teams, departments) = units.into_iter().partition(|id| {
        read.body
            .units()
            .any(|one| one.id == *id && one.team.is_some())
    });
    out.units.push(PermissionUnit::PersonKey {
        unit: d.unit.clone(),
        departments,
        teams,
        agents,
        unit_quota: d.units,
        agent_quota: d.agents,
    });
    out.lines.push(line(
        &d.unit,
        Action::EditSubtree,
        Rule::PersonUnitKey,
        Level::Can,
    ));
    out.lines.push(line(
        &d.unit,
        Action::ChangeDelegatedUnit,
        Rule::PersonUnitKey,
        Level::Cannot,
    ));
}
