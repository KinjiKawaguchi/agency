//! The subject is an org agent. A matching label alone never identifies
//! the runtime participant to which the node granted a key.
use super::{Lines, Team};
use crate::agent_keys::{AgentKeyGrant, GrantState};
use crate::agent_tools::{self, move_ticket, By};
use crate::{agent_messages, views};
use agency_proto::org_permissions::{PermissionAction::*, PermissionLine, PermissionRule::*};
use agency_proto::{Id, TeamView};

pub(super) async fn lines(team: &Team<'_>, id: &Id, grants: &[AgentKeyGrant]) -> Option<Lines> {
    let hosted = &team.hosted;
    let mut active = grants.iter().filter(|g| {
        g.org == hosted.org && g.team == hosted.team && g.state(team.now) == GrantState::Active
    });
    active.clone().next()?;
    let view = team.node.runtime().view_with_team_turn(hosted).await.ok()?;
    let (view, _) = views::check_view(view, &hosted.org, &hosted.team).ok()?;
    let name = views::join_hosted(team.body, hosted, &view.people)
        .said()
        .into_iter()
        .find(|party| &party.id == id)?
        .name;
    if move_ticket::org_id_of(hosted, &name).as_ref() != Some(id) {
        return None;
    }
    let grant = active.find(|g| g.participant == name)?;
    let by = By::AgentKey(grant.fingerprint());
    agent_tools::team_of_agent(team.node, &hosted.org, &hosted.team, &name, &by).ok()?;
    agent_tools::check_participant(&hosted.org, &hosted.team, &name, &by, &view).ok()?;
    let mut out = Lines::default();
    if agent_tools::check_waiting(&view, &name).is_ok()
        && team
            .node
            .runtime()
            .described(hosted)
            .await
            .is_ok_and(|one| one.supports("ask"))
    {
        out.work.push(team.line(SendRequest, AgentKey, true));
    }
    out.work.extend(message(team, &view, &name));
    decisions(team, id, &mut out).await;
    Some(out)
}

fn message(team: &Team<'_>, view: &TeamView, name: &str) -> Option<PermissionLine> {
    let from = agent_tools::talk_target_of(view, name)?;
    let sent = team.node.store().agent_messages_sent(&team.body.org).ok()?;
    agent_messages::check_rate(&sent, &team.hosted.team, &from, team.now).ok()?;
    Some(team.line(MessageOtherAgent, AgentKey, true))
}

async fn decisions(team: &Team<'_>, id: &Id, out: &mut Lines) {
    let signs = !team.body.signs_no_decision(id);
    out.work.push(team.line(AnswerRequest, MemberDevice, signs));
    let Some(tickets) = team.tickets().await else {
        return;
    };
    let offered = tickets.all();
    if offered.iter().any(|t| t.move_with.is_some()) {
        let delegated = move_ticket::is_delegated(team.body, &team.hosted.team, Some(id), team.now);
        out.work
            .push(team.line(MoveTicket, UnitDelegation, delegated));
    }
    if offered.iter().any(|t| t.prioritize_with.is_some()) {
        out.work.push(team.line(Prioritize, MemberDevice, signs));
    }
    if offered.iter().any(|t| t.assign_with.is_some()) {
        out.work.push(team.line(Assign, MemberDevice, signs));
    }
}
