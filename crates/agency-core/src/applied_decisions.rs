//! The lasting record of the decisions a team's node applied (docs/protocol.md, "The decision record"). The node
//! keeps the ids of what it applied for a week only, to refuse a copy; this is the one place that says, for a team,
//! who decided what, from which device, and when. A line is appended when a decision is applied, never edited, and a
//! day's lines are dropped together when the day is older than `audit.keepDays`.
use crate::error::{Error, Result};
use crate::node::Node;
use agency_proto::applied_decisions::{AppliedDecision, AppliedDecisions};
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::view::Request;
use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Id, Signed};

/// What a read of the record asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordQuery {
    /// Only the lines applied at or after this time.
    pub since: Option<OffsetDateTime>,
    /// Only the lines after the one with this id.
    pub after: Option<EnvelopeId>,
    /// At most this many lines.
    pub limit: usize,
}

impl RecordQuery {
    /// Every kept line applied at or after `since`.
    pub fn all(since: Option<OffsetDateTime>) -> Self {
        Self {
            since,
            after: None,
            limit: usize::MAX,
        }
    }
}

/// Whether what was sent with `choice` on `request` is a comment: words sent back with no option picked, on a request
/// that has options and is answered with an `answer`. It decides nothing. A `judge` is a judgement, in words too.
fn is_comment(request: &Request, choice: Option<&str>) -> bool {
    let is_answered = request.answer_with.kind == EnvelopeKind::Answer;
    is_answered && choice.is_none() && !request.options.is_empty()
}

/// When the wait ended by a decision with `choice` on `request` began: when the request was raised, or, when its
/// thread holds an earlier decision, when the first message after the last one came, which brought it back. A
/// comment neither ends a wait nor starts one again, so its own line has none; and none when nothing follows the
/// last decision, so that no wait is made up.
pub(crate) fn asked_at(request: &Request, choice: Option<&str>) -> Option<String> {
    if is_comment(request, choice) {
        return None;
    }
    let thread = request.thread.as_deref().unwrap_or_default();
    let decided = thread.iter().rposition(|message| {
        message.by.is_some() && !is_comment(request, message.choice.as_deref())
    });
    let at = match decided {
        Some(decided) => &thread.get(decided + 1)?.at,
        None => &request.created_at,
    };
    Some(at.as_str().to_owned())
}

/// Adds the line of a decision just applied to a team this node runs. `member` and the device are the ones the node
/// verified; `answered_for` is the seat or external party the decision answered for. The decision stands whatever
/// happens here: it is applied and its id kept, so a failure to keep the line is said in the journal (with the
/// decision's id and team, never its text) and does not fail the decision.
pub(crate) fn note_applied(
    node: &Node,
    signed: &Signed<Envelope>,
    member: &Id,
    answered_for: Option<&Id>,
    asked_at: Option<String>,
) {
    let envelope = &signed.body;
    let config = node.config().audit;
    let line = AppliedDecision {
        id: envelope.id.clone(),
        applied_at: node.now_text(),
        asked_at,
        kind: envelope.kind,
        target: envelope.target.clone(),
        member: member.clone(),
        device: signed.signer.clone(),
        answered_for: answered_for.cloned(),
        text: (config.keep_text && !envelope.payload.text.is_empty())
            .then(|| envelope.payload.text.clone()),
        choice: config
            .keep_text
            .then(|| envelope.payload.choice.clone())
            .flatten(),
    };
    let kept = node.store().append_applied(
        &envelope.org,
        &envelope.team,
        &line,
        config.keep_days,
        &line.applied_at,
    );
    if kept.is_err() {
        node.journal().warn(
            "audit",
            &format!(
                "the line of decision {} of {}/{} could not be kept in the decision record; the decision stands",
                envelope.id.as_str(), envelope.org, envelope.team
            ),
        );
    }
}

/// Deletes, for every team that has a record on this node's disk (a team the node no longer runs included), the days
/// older than `audit.keepDays`. A day that is too old is never read, so this only frees the disk.
pub fn prune_applied_decisions(node: &Node) -> Result<()> {
    node.store()
        .prune_applied(node.config().audit.keep_days, &node.now_text())
}

/// The lines kept for `team` of `org`, oldest first, as `query` asks; `is_cut` says `limit` left some out. Not found
/// when this node does not run the team.
pub fn applied_decisions(
    node: &Node,
    org: &Id,
    team: &Id,
    query: &RecordQuery,
) -> Result<AppliedDecisions> {
    if node.hosted(org, team).is_none() {
        return Err(Error::not_found("not found"));
    }
    let mut lines = node
        .store()
        .applied_lines(org, team, node.config().audit.keep_days, &node.now_text())
        .into_iter();
    if let Some(after) = &query.after {
        let rest = lines.by_ref().any(|line| &line.id == after);
        if !rest {
            return Err(Error::bad_request(
                "after names a decision this node does not keep",
            ));
        }
    }
    let wanted = |line: &AppliedDecision| {
        query.since.is_none_or(|since| {
            clock::parse(&line.applied_at).is_none_or(|applied| applied >= since)
        })
    };
    let mut entries: Vec<AppliedDecision> = lines.filter(wanted).collect();
    let more = entries.len() > query.limit;
    entries.truncate(query.limit);
    Ok(AppliedDecisions { entries, more })
}

#[cfg(test)]
mod tests;
