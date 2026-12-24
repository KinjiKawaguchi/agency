use crate::{AccountKey, AuthorKey, Detail, ItemKey, OrgKey, TeamKey};
use agency_proto::Envelope;
use desktop_client::{
    Error, Result,
    decision_log::{DecisionLog, LoggedState},
    inbox::{InboxRequest, InboxSnapshot, Request, RootChange},
};
use desktop_decide::Decidable;
use std::collections::BTreeSet;

/// What the inbox sorts its rows by: a request waits for the member's answer, whatever its kind (the owner does not
/// tell a question and a decision apart there), and a change waits for the root key's signature.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum Group {
    Request,
    Signature,
}

impl Group {
    pub const ALL: [Self; 2] = [Self::Request, Self::Signature];
}

#[derive(Clone, Debug)]
pub enum Content {
    Request(Request),
    RootChange(RootChange),
}

#[derive(Clone, Debug)]
pub struct Row {
    title: String,
    pub key: ItemKey,
    pub group: Group,
    pub org_label: String,
    pub team_label: Option<String>,
    pub author: Option<AuthorKey>,
    pub author_label: Option<String>,
    pub content: Content,
    /// How far the account's newest decision for this request got, as the node's log says it; none for a change to sign,
    /// for a request with no decision in the log, and while the log could not be read.
    pub decision: Option<LoggedState>,
}

impl Row {
    pub fn title(&self) -> &str {
        &self.title
    }

    pub fn post_count(&self) -> Option<usize> {
        match &self.content {
            Content::Request(request) => Some(1 + request.thread.as_ref().map_or(0, Vec::len)),
            Content::RootChange(_) => None,
        }
    }

    pub(crate) fn replies(&self) -> Vec<Reply> {
        match &self.content {
            Content::Request(request) => request
                .thread
                .iter()
                .flatten()
                .filter(|post| post.by.as_deref() != Some(self.key.org().account.id()))
                .map(|post| Reply {
                    from: post.from.clone(),
                    at: post.at.clone(),
                    text: post.text.clone(),
                    by: post.by.clone(),
                    choice: post.choice.clone(),
                })
                .collect(),
            Content::RootChange(_) => Vec::new(),
        }
    }
}

/// Content identity, rather than a timestamp or count: replies may be replaced.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Reply {
    from: String,
    at: String,
    text: String,
    by: Option<String>,
    choice: Option<String>,
}

#[derive(Clone, Debug)]
pub struct InboxData {
    snapshot: InboxSnapshot,
    rows: Vec<Row>,
    /// The decision log as last read: by this read, or else by an earlier one.
    log: Option<DecisionLog>,
}

impl InboxData {
    pub fn from_snapshot(
        account: &AccountKey,
        snapshot: InboxSnapshot,
        root_title: impl Fn(&RootChange) -> String,
    ) -> Result<Self> {
        if snapshot.me().account.id != account.id() {
            return Err(Error::InvalidResponse);
        }
        let rows: Vec<_> = snapshot
            .requests()
            .map(|item| request_row(account, &snapshot, item))
            .chain(
                snapshot
                    .me()
                    .root_changes
                    .iter()
                    .map(|change| change_row(account, &snapshot, change, &root_title)),
            )
            .collect::<Result<_>>()?;
        if rows
            .iter()
            .map(|row| &row.key)
            .collect::<BTreeSet<_>>()
            .len()
            != rows.len()
        {
            return Err(Error::InvalidResponse);
        }
        let log = snapshot.decisions().as_ref().ok().cloned();
        let data = Self {
            snapshot,
            rows,
            log: None,
        };
        Ok(match log {
            Some(log) => data.with_log(log, |_, logged| logged),
            None => data,
        })
    }

    /// The box of the request `envelope` answers, and what is decided there; none when no request listed takes a
    /// decision of its kind at its target.
    pub(crate) fn answered_by(&self, envelope: &Envelope) -> Option<(ItemKey, Decidable)> {
        self.rows.iter().find_map(|row| {
            let Some(Detail::Request(detail)) = self.detail(&row.key) else {
                return None;
            };
            let decidable = detail.decidable()?;
            let is_answered = decidable.org == envelope.org
                && decidable.team == envelope.team
                && decidable.answer_with.kind == envelope.kind
                && decidable.answer_with.target == envelope.target;
            is_answered.then(|| (row.key.clone(), decidable))
        })
    }

    /// The decision log the rows are told of; `None` when no read of it has succeeded.
    pub fn log(&self) -> Option<&DecisionLog> {
        self.log.as_ref()
    }

    /// This answer as the one after `before`: a log this read could not get is the last one that was read. The failure
    /// is still told (`part_failure`).
    pub(crate) fn after(self, before: Option<&Self>) -> Self {
        match before.and_then(Self::log) {
            Some(log) if self.log.is_none() => self.with_log(log.clone(), |_, logged| logged),
            _ => self,
        }
    }

    /// These rows, kept because a later read missed a team, told of the log that read got. The rows are older than
    /// that log, so a decision taken since they were read is still on its way: the team's answer is not in them.
    pub(crate) fn told_of(&self, log: &DecisionLog) -> Self {
        self.clone()
            .with_log(log.clone(), |held, logged| match logged {
                Some(LoggedState::Settled) if held != Some(&LoggedState::Settled) => {
                    Some(LoggedState::Queued)
                }
                logged => logged,
            })
    }

    fn with_log(
        self,
        log: DecisionLog,
        state: impl Fn(Option<&LoggedState>, Option<LoggedState>) -> Option<LoggedState>,
    ) -> Self {
        let rows = self
            .rows
            .into_iter()
            .map(|row| Row {
                decision: state(row.decision.as_ref(), logged_state(&log, &row)),
                ..row
            })
            .collect();
        Self {
            rows,
            log: Some(log),
            ..self
        }
    }

    pub fn snapshot(&self) -> &InboxSnapshot {
        &self.snapshot
    }
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }
    pub fn waiting_people(&self) -> usize {
        self.snapshot.waiting_people()
    }
    /// Whether every team was read, so that the numbers count every request.
    pub fn is_complete(&self) -> bool {
        self.snapshot.is_complete()
    }
    /// What of the read failed while the rest was read: a team, or else the decision log, without which a request the
    /// account has decided may be offered again.
    pub fn part_failure(&self) -> Option<Error> {
        self.team_failure()
            .or_else(|| self.snapshot.decisions().as_ref().err().copied())
    }
    /// The error of the first team whose read failed, in the order /api/me lists them.
    pub fn team_failure(&self) -> Option<Error> {
        self.snapshot.failed_teams().first().map(|team| team.error)
    }

    pub fn with_root_titles(&self, root_title: impl Fn(&RootChange) -> String) -> Self {
        Self {
            rows: self
                .rows
                .iter()
                .map(|row| match &row.content {
                    Content::RootChange(change) => Row {
                        title: root_title(change),
                        ..row.clone()
                    },
                    Content::Request(_) => row.clone(),
                })
                .collect(),
            ..self.clone()
        }
    }
}

fn request_row(
    account: &AccountKey,
    snapshot: &InboxSnapshot,
    item: InboxRequest<'_>,
) -> Result<Row> {
    let team = TeamKey {
        org: OrgKey {
            account: account.clone(),
            org: item.key.org.clone(),
        },
        team: item.key.team.clone(),
    };
    let source = snapshot
        .teams()
        .iter()
        .find(|source| source.view.org == item.key.org && source.view.team == item.key.team)
        .ok_or(Error::InvalidResponse)?;
    let author = AuthorKey {
        team: team.clone(),
        participant: item.request.from.clone(),
    };
    let label = source
        .view
        .people
        .iter()
        .find(|person| person.id == item.request.from)
        .map_or(item.request.from.as_str(), |person| person.label.as_str());
    Ok(Row {
        title: item.request.title.clone(),
        key: ItemKey::Request {
            team,
            request: item.key.request,
        },
        group: Group::Request,
        org_label: item.org_label.to_owned(),
        team_label: Some(item.team_label.to_owned()),
        author: Some(author),
        author_label: Some(label.to_owned()),
        content: Content::Request(item.request.clone()),
        decision: None,
    })
}

/// What `log` says of the decision that answers the row's request.
fn logged_state(log: &DecisionLog, row: &Row) -> Option<LoggedState> {
    let (ItemKey::Request { team, .. }, Content::Request(request)) = (&row.key, &row.content)
    else {
        return None;
    };
    let answer_with = &request.answer_with;
    log.latest(
        &team.org.org,
        &team.team,
        &answer_with.kind,
        &answer_with.target,
        !request.options.is_empty(),
    )
    .cloned()
}

fn change_row(
    account: &AccountKey,
    snapshot: &InboxSnapshot,
    change: &RootChange,
    root_title: &impl Fn(&RootChange) -> String,
) -> Result<Row> {
    let org = snapshot
        .me()
        .orgs
        .iter()
        .find(|org| org.id == change.org)
        .ok_or(Error::InvalidResponse)?;
    Ok(Row {
        title: root_title(change),
        key: ItemKey::RootChange {
            org: OrgKey {
                account: account.clone(),
                org: org.id.clone(),
            },
            change: change.id.clone(),
        },
        group: Group::Signature,
        org_label: org.label.clone(),
        team_label: None,
        author: None,
        author_label: None,
        content: Content::RootChange(change.clone()),
        decision: None,
    })
}
