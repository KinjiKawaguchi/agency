//! Display of one org subject's authority. Only the writer ever takes a decision.
mod agent;
mod change;
mod org;
mod person;

use crate::agent_keys::AgentKeyGrant;
use crate::client::membership;
use crate::config::HostedTeam;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::{org_members, orgs, views};
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::org::SignedOrg;
use agency_proto::org_chart::ChartMemberKind;
use agency_proto::org_permissions::{
    OrgPermissions, PermissionAction, PermissionGroup, PermissionGroupId, PermissionLevel,
    PermissionLine, PermissionRule, PermissionScope,
};
use agency_proto::tickets::Tickets;
use agency_proto::{Id, OrgDefinition, Person, Timestamp};
use futures_util::stream::{self, StreamExt};

fn missing() -> Error {
    Error::not_found("not found")
}

fn readable(node: &Node, org: &Id) -> Result<SignedOrg> {
    let (doc, reader) = membership(node, org)?;
    if !org_members::reads_people(&reader) {
        return Err(Error::new(
            ErrorKind::Forbidden,
            "an answerer does not read the org's members",
        ));
    }
    if !orgs::is_root(node, &doc) {
        return Err(missing());
    }
    Ok(doc)
}

enum Subject<'a> {
    Person(&'a Person),
    Agent(&'a Id, Vec<AgentKeyGrant>),
}

fn subject<'a>(
    body: &'a OrgDefinition,
    kind: ChartMemberKind,
    id: &Id,
    node: &Node,
) -> Result<Subject<'a>> {
    match kind {
        ChartMemberKind::Person => body
            .people
            .iter()
            .find(|p| &p.id == id && !p.is_node())
            .and_then(|p| body.member(&p.account))
            .map(Subject::Person)
            .ok_or_else(missing),
        ChartMemberKind::Agent => {
            let agent = body
                .agents()
                .iter()
                .find(|agent| &agent.id == id)
                .ok_or_else(missing)?;
            let grants = node
                .store()
                .agent_keys()
                .map_err(|_| Error::new(ErrorKind::Unavailable, "agent grants unavailable"))?;
            Ok(Subject::Agent(&agent.id, grants))
        }
    }
}

/// The caller is the node's owner. An absent group line conveys no decision.
pub async fn permissions(
    node: &Node,
    org: &Id,
    kind: ChartMemberKind,
    id: &Id,
) -> Result<OrgPermissions> {
    let doc = readable(node, org)?;
    let who = subject(&doc.body, kind, id, node)?;
    let now = node.now();
    let teams: Vec<_> = doc
        .body
        .teams()
        .filter_map(|team| node.hosted(org, &team.id))
        .collect();
    let answers = stream::iter(teams)
        .map(|team| lines(node, &doc.body, &who, team, now))
        .buffered(views::READS_AT_ONCE)
        .collect::<Vec<_>>()
        .await;
    let change = change::group(node, &doc, &who, now);
    let org_lines = org::lines(node, &doc, &who);
    if readable(node, org)? != doc {
        return Err(Error::new(
            ErrorKind::Conflict,
            "the org changed during the read",
        ));
    }
    Ok(OrgPermissions {
        org: org.clone(),
        version: doc.body.version,
        kind,
        id: id.clone(),
        as_of: Timestamp::parse(&clock::format(now))
            .map_err(|_| Error::internal("invalid time"))?,
        groups: groups(answers, change, org_lines),
    })
}

#[derive(Default)]
struct Lines {
    see: Vec<PermissionLine>,
    work: Vec<PermissionLine>,
}

fn groups(
    answers: Vec<Lines>,
    change: PermissionGroup,
    org_lines: Vec<PermissionLine>,
) -> Vec<PermissionGroup> {
    use PermissionGroupId::{Org, See, Work};
    let mut all = Lines::default();
    for answer in answers {
        all.see.extend(answer.see);
        all.work.extend(answer.work);
    }
    vec![
        PermissionGroup {
            id: See,
            lines: all.see,
            units: None,
        },
        PermissionGroup {
            id: Work,
            lines: all.work,
            units: None,
        },
        change,
        PermissionGroup {
            id: Org,
            lines: org_lines,
            units: None,
        },
    ]
}

struct Team<'a> {
    node: &'a Node,
    body: &'a OrgDefinition,
    hosted: HostedTeam,
    now: OffsetDateTime,
}

impl Team<'_> {
    fn line(
        &self,
        action: PermissionAction,
        rule: PermissionRule,
        allowed: bool,
    ) -> PermissionLine {
        self.targeted(action, rule, allowed, None, None)
    }

    fn targeted(
        &self,
        action: PermissionAction,
        rule: PermissionRule,
        allowed: bool,
        party: Option<Id>,
        custody: Option<agency_proto::Custody>,
    ) -> PermissionLine {
        PermissionLine {
            action,
            rule,
            scope: PermissionScope::Team {
                team: self.hosted.team.clone(),
                party,
                custody,
            },
            level: PermissionLevel::of(allowed),
        }
    }

    async fn tickets(&self) -> Option<Tickets> {
        let offered = self.node.runtime().tickets(&self.hosted).await.ok()?;
        offered.check(&self.body.org, &self.hosted.team).ok()?;
        Some(offered)
    }
}

async fn lines(
    node: &Node,
    body: &OrgDefinition,
    who: &Subject<'_>,
    hosted: HostedTeam,
    now: OffsetDateTime,
) -> Lines {
    let team = Team {
        node,
        body,
        hosted,
        now,
    };
    match who {
        Subject::Person(member) => person::lines(&team, member).await,
        Subject::Agent(id, grants) => agent::lines(&team, id, grants).await.unwrap_or_default(),
    }
}
