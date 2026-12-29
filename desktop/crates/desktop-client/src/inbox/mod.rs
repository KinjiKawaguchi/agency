mod wire;

use crate::{
    Error, ReadRoute, Result, decision_log::DecisionLog, printable::made_printable,
    transport::path_id,
};
use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeSet;
pub use wire::*;

#[derive(Clone, Debug)]
pub struct Me {
    pub account: Account,
    pub orgs: Vec<Org>,
    pub root_changes: Vec<RootChange>,
    pub is_guest: bool,
    /// The node keeps titles and labels off every notification (`hidesTitles`): a notification the app shows names
    /// none either. Only `true` says so; a node that leaves it out does not hide them.
    pub hides_titles: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MeWire {
    account: Account,
    orgs: Vec<Org>,
    root_changes: Option<Vec<RootChange>>,
}

impl Me {
    pub(crate) fn read(bytes: &[u8]) -> Result<Self> {
        let value: Value =
            made_printable(serde_json::from_slice(bytes).map_err(|_| Error::InvalidResponse)?);
        let object = value.as_object().ok_or(Error::InvalidResponse)?;
        let is_guest = object.contains_key("guest");
        let hides_titles = object.get("hidesTitles") == Some(&Value::Bool(true));
        // Any guest field, including null or an unknown shape, removes owner-only data.
        let readable: serde_json::Map<_, _> = object
            .iter()
            .filter(|(key, _)| !is_guest || key.as_str() != "rootChanges")
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        let wire: MeWire =
            serde_json::from_value(Value::Object(readable)).map_err(|_| Error::InvalidResponse)?;
        unique(wire.orgs.iter().map(|org| org.id.as_str()))?;
        for org in &wire.orgs {
            path_id(&org.id).map_err(|_| Error::InvalidResponse)?;
            unique(org.teams.iter().map(|team| team.id.as_str()))?;
            for team in &org.teams {
                path_id(&team.id).map_err(|_| Error::InvalidResponse)?;
            }
        }
        Ok(Self {
            account: wire.account,
            orgs: wire.orgs,
            root_changes: wire.root_changes.unwrap_or_default(),
            is_guest,
            hides_titles,
        })
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamSnapshot {
    pub view: TeamView,
    pub viewer: Option<String>,
    pub mine: Vec<String>,
    pub waiting_on_viewer: Vec<String>,
    pub source: SnapshotSource,
}

impl TeamSnapshot {
    /// The same answer with no request's explanation, for a node that does not list `richRequests`.
    pub(crate) fn without_explanations(self) -> Self {
        Self {
            view: TeamView {
                requests: self
                    .view
                    .requests
                    .into_iter()
                    .map(|request| Request {
                        explanation: None,
                        ..request
                    })
                    .collect(),
                ..self.view
            },
            ..self
        }
    }

    pub(crate) fn check(&self, route: &ReadRoute) -> Result<()> {
        if route
            != &(ReadRoute::TeamView {
                org: self.view.org.clone(),
                team: self.view.team.clone(),
            })
        {
            return Err(Error::InvalidResponse);
        }
        unique(self.view.requests.iter().map(|request| request.id.as_str()))?;
        unique(self.mine.iter().map(String::as_str))?;
        unique(self.waiting_on_viewer.iter().map(String::as_str))?;
        if !self
            .mine
            .iter()
            .all(|id| self.view.requests.iter().any(|request| &request.id == id))
        {
            return Err(Error::InvalidResponse);
        }
        if self.source.kind == "replica" && self.source.tried_at.is_none() {
            return Err(Error::InvalidResponse);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct RequestKey {
    pub org: String,
    pub team: String,
    pub request: String,
}

pub struct InboxRequest<'a> {
    pub key: RequestKey,
    pub org_label: &'a str,
    pub team_label: &'a str,
    pub request: &'a Request,
}

/// A team of /api/me whose read failed, by the ids /api/me gave, with the kind of failure. It has no rows and no
/// counts: it is never read as a team with nothing in it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FailedTeam {
    pub org: String,
    pub team: String,
    pub error: Error,
}

/// A read of /api/me and of every team it lists: each team either read or failed, never both, never left out.
/// Refresh failures must leave the app's last good read intact.
#[derive(Clone, Debug)]
pub struct InboxSnapshot {
    me: Me,
    teams: Vec<TeamSnapshot>,
    failed: Vec<FailedTeam>,
    decisions: Result<DecisionLog>,
}

impl InboxSnapshot {
    pub(crate) fn new(me: Me, teams: Vec<TeamSnapshot>, failed: Vec<FailedTeam>) -> Result<Self> {
        let expected: BTreeSet<_> = me
            .orgs
            .iter()
            .flat_map(|org| {
                org.teams
                    .iter()
                    .map(move |team| (org.id.as_str(), team.id.as_str()))
            })
            .collect();
        let actual: Vec<_> = teams
            .iter()
            .map(|team| (team.view.org.as_str(), team.view.team.as_str()))
            .chain(
                failed
                    .iter()
                    .map(|team| (team.org.as_str(), team.team.as_str())),
            )
            .collect();
        if actual.iter().copied().collect::<BTreeSet<_>>() != expected
            || actual.len() != expected.len()
        {
            return Err(Error::InvalidResponse);
        }
        Ok(Self {
            me,
            teams,
            failed,
            decisions: Ok(DecisionLog::default()),
        })
    }

    /// The same snapshot with what was read of the decision log, or why it could not be.
    pub fn with_decisions(self, decisions: Result<DecisionLog>) -> Self {
        Self { decisions, ..self }
    }

    pub fn decisions(&self) -> &Result<DecisionLog> {
        &self.decisions
    }

    /// The teams whose read failed, in the order /api/me lists them.
    pub fn failed_teams(&self) -> &[FailedTeam] {
        &self.failed
    }

    /// Whether every team was read: only then do the inbox's numbers count everything.
    pub fn is_complete(&self) -> bool {
        self.failed.is_empty()
    }

    pub fn me(&self) -> &Me {
        &self.me
    }

    pub fn teams(&self) -> &[TeamSnapshot] {
        &self.teams
    }

    pub fn requests(&self) -> impl Iterator<Item = InboxRequest<'_>> {
        self.teams.iter().flat_map(move |team| {
            let org = self
                .me
                .orgs
                .iter()
                .find(|org| org.id == team.view.org)
                .expect("snapshot membership was checked");
            team.view
                .requests
                .iter()
                .filter(move |request| team.mine.contains(&request.id) && request.waits_for_owner())
                .map(move |request| InboxRequest {
                    key: RequestKey {
                        org: org.id.clone(),
                        team: team.view.team.clone(),
                        request: request.id.clone(),
                    },
                    org_label: &org.label,
                    team_label: &team.view.label,
                    request,
                })
        })
    }

    pub fn waiting_people(&self) -> usize {
        self.teams
            .iter()
            .map(|team| team.waiting_on_viewer.len())
            .sum()
    }
}

fn unique<'a>(values: impl Iterator<Item = &'a str>) -> Result<()> {
    let items: Vec<_> = values.collect();
    if items.iter().collect::<BTreeSet<_>>().len() != items.len() {
        return Err(Error::InvalidResponse);
    }
    Ok(())
}
