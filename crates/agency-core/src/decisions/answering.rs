//! An answer or a judgement on its way to the team's runtime. `decide` carries no id the runtime could catch a second call
//! by, so after a call that may have acted this node looks in the team's view for what the call would have left there:
//! right after it, before each later try, and when a later try is refused. One that is there took effect. Nothing is handed
//! over again before the view was seen without it. One that is not there is handed over again at the outbox's pace, and is
//! never told as refused, since the first call may have been carried out and its request be gone. After a stop of the node
//! in the middle it is looked for and not handed over again.
use super::{check_addressee, cut_short, is_refusal, note_unsettled, recorded_first, Answered};
use crate::config::HostedTeam;
use crate::decisions::runtime_refusal;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::ports::TakenEnvelope;
use crate::views;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::view::{Request, ThreadMessage};
use agency_proto::{Custody, Envelope, Id, OrgDefinition, RuntimeDecision, Signed, TeamView};

/// The longest a look waits for the view: the decisions behind this one wait for it too.
const LOOK: std::time::Duration = std::time::Duration::from_secs(10);

/// The runtime may stamp a reply a moment before this node's clock said that it was handed over.
const SKEW: Duration = Duration::seconds(2);

/// An answer or a judgement this node has verified, and who gave it.
pub(super) struct Answer<'a> {
    pub(super) hosted: &'a HostedTeam,
    pub(super) definition: &'a OrgDefinition,
    pub(super) signed: &'a Signed<Envelope>,
    pub(super) person: &'a Id,
}

/// What a look in the team's view found.
enum Look {
    /// The decision took effect: what it answered.
    There(Box<Answered>),
    NotThere,
    /// The runtime did not show its view in time.
    NotShown,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    /// From a read that begins now.
    Anew,
    /// From the view as the last call of the runtime left it.
    AsKept,
}

/// Applies the answer, of which `taken` says how far an earlier try came. The caller holds the write lock.
pub(super) async fn apply(
    node: &Node,
    answer: &Answer<'_>,
    custody: Custody,
    taken: Option<TakenEnvelope>,
) -> Result<Answered> {
    if let Some(TakenEnvelope::CutShort { since } | TakenEnvelope::Unanswered { since }) = &taken {
        match look(node, answer, since, Reading::Anew).await {
            Look::There(answered) => return Ok(took_effect(node, answer, *answered)),
            Look::NotShown => return Err(not_shown()),
            Look::NotThere if matches!(taken, Some(TakenEnvelope::CutShort { .. })) => {
                return Err(cut_short())
            }
            Look::NotThere => {}
        }
    }
    match hand_over(node, answer, custody).await {
        Ok(answered) => Ok(noted(node, answer, answered)),
        Err(error) => after_a_failure(node, answer, error).await,
    }
}

/// What an answer or a judgement that was handed over before, at `since` first, answered, when it shows in the view of its
/// team's runtime here: for a document that a check refuses by now. The caller holds the write lock.
pub(super) async fn found(
    node: &Node,
    signed: &Signed<Envelope>,
    since: &str,
) -> Result<Option<Answered>> {
    let envelope = &signed.body;
    let hosted = node.hosted(&envelope.org, &envelope.team);
    let doc = node.store().load_org_shared(&envelope.org)?;
    let (true, Some(hosted), Some(doc)) = (envelope.kind.answers_a_request(), hosted, doc) else {
        return Ok(None);
    };
    let answer = Answer {
        hosted: &hosted,
        definition: &doc.body,
        signed,
        person: &envelope.account,
    };
    match look(node, &answer, since, Reading::Anew).await {
        Look::There(answered) => Ok(Some(took_effect(node, &answer, *answered))),
        Look::NotThere => Ok(None),
        Look::NotShown => Err(not_shown()),
    }
}

/// How a try ends that failed: as it says, unless this call or an earlier one may have acted.
async fn after_a_failure(node: &Node, answer: &Answer<'_>, error: Error) -> Result<Answered> {
    let id = &answer.signed.body.id;
    let since = match crate::strict_records::envelope_taken(node, id) {
        Ok(Some(TakenEnvelope::Unanswered { since } | TakenEnvelope::CutShort { since })) => since,
        _ => return Err(error),
    };
    if let Look::There(answered) = look(node, answer, &since, Reading::AsKept).await {
        return Ok(took_effect(node, answer, *answered));
    }
    if !is_refusal(&error) {
        return Err(error);
    }
    note_unsettled(node, node.store().cut_short(id));
    Err(cut_short())
}

/// Checks who decides, and hands the decision to the runtime.
async fn hand_over(node: &Node, answer: &Answer<'_>, custody: Custody) -> Result<Answered> {
    let (hosted, envelope, person) = (answer.hosted, &answer.signed.body, answer.person);
    crate::answer_custody::check(hosted, answer.definition, envelope, custody)?;
    let answered = check_addressee(node, hosted, answer.definition, envelope, person).await?;
    let party = answered.relayed_for.as_ref();
    let decision = RuntimeDecision {
        kind: envelope.kind,
        target: envelope.target.clone(),
        by: person.clone(),
        by_participant: views::viewer_name(hosted, person),
        on_behalf_of: party.map(|party| party.id.to_string()),
        payload: envelope.payload.clone(),
    };
    recorded_first(node, answer.signed, async {
        let decided = node.runtime().decide(hosted, decision).await;
        decided.map_err(runtime_refusal)
    })
    .await?;
    Ok(answered)
}

/// The decision was found in the team's view: it is recorded as applied.
fn took_effect(node: &Node, answer: &Answer<'_>, answered: Answered) -> Answered {
    note_unsettled(node, node.store().settle_applying(&answer.signed.body.id));
    noted(node, answer, answered)
}

/// Adds the line of the decision record.
fn noted(node: &Node, answer: &Answer<'_>, answered: Answered) -> Answered {
    let party = answered.relayed_for.as_ref().map(|party| &party.id);
    let choice = answer.signed.body.payload.choice.as_deref();
    let asked = answered.request.as_ref();
    let asked_at = asked.and_then(|one| crate::applied_decisions::asked_at(one, choice));
    crate::applied_decisions::note_applied(node, answer.signed, answer.person, party, asked_at);
    answered
}

fn not_shown() -> Error {
    Error::new(
        ErrorKind::Unavailable,
        "the team's runtime did not show in time whether it has this decision; send it again",
    )
}

/// Whether the team's view shows the decision, first handed over at `since`.
async fn look(node: &Node, answer: &Answer<'_>, since: &str, reading: Reading) -> Look {
    use futures_util::future::{select, Either};
    let Some(since) = clock::parse(since) else {
        return Look::NotThere;
    };
    let read = async {
        match reading {
            Reading::Anew => node.runtime().view_anew(answer.hosted).await,
            Reading::AsKept => node.runtime().view_with_team_turn(answer.hosted).await,
        }
    };
    let view = match select(Box::pin(read), node.sleep(LOOK)).await {
        Either::Left((Ok(view), _)) => view,
        Either::Left((Err(_), _)) | Either::Right(_) => return Look::NotShown,
    };
    let Some(request) = request_before(&view, &answer.signed.body, answer.person, since) else {
        return Look::NotThere;
    };
    let to = request.to.as_deref();
    Look::There(Box::new(Answered {
        relayed_for: super::relayed_for(answer.definition, answer.hosted, to),
        request: Some(request),
    }))
}

/// The request that `envelope` answered, as it was before the answer, when its thread holds the same words and the same
/// choice from the same member, written since the runtime was first handed them. White space around the words does not
/// count: a runtime may trim them.
fn request_before(
    view: &TeamView,
    envelope: &Envelope,
    person: &Id,
    since: OffsetDateTime,
) -> Option<Request> {
    let is_it = |message: &ThreadMessage| {
        message.by.as_ref() == Some(person)
            && message.text.trim() == envelope.payload.text.trim()
            && message.choice == envelope.payload.choice
            && clock::parse(message.at.as_str()).is_some_and(|at| at >= since - SKEW)
    };
    view.requests
        .iter()
        .filter(|request| {
            request.answer_with.kind == envelope.kind
                && request.answer_with.target == envelope.target
        })
        .find_map(|request| {
            let thread = request.thread.as_ref()?;
            let before = &thread[..thread.iter().position(is_it)?];
            Some(Request {
                thread: (!before.is_empty()).then(|| before.to_vec()),
                waiting: None,
                ..request.clone()
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::{EnvelopeId, EnvelopeKind, Payload};
    use serde_json::{json, Value};

    const SINCE: &str = "2026-12-01T12:00:00Z";

    fn message(by: Option<&str>, text: &str, choice: Option<&str>, at: &str) -> Value {
        let whole = json!({ "from": "owner", "text": text, "at": at, "by": by, "choice": choice });
        let given = whole.as_object().unwrap().clone().into_iter();
        Value::Object(given.filter(|(_, value)| !value.is_null()).collect())
    }

    /// The request as the look finds it in a view whose `r-1` has this thread.
    fn found(kind: EnvelopeKind, target: &str, thread: Value) -> Option<Request> {
        let request = json!({
            "id": "r-1", "kind": "question", "title": "Which key?", "context": "", "from": "dev", "blocks": [],
            "createdAt": "2026-12-01T09:00:00Z", "options": [], "answerWith": { "kind": "answer", "target": "r-1" },
            "waiting": "team", "thread": thread,
        });
        let view = json!({
            "org": "acme", "team": "app", "label": "App", "generatedAt": SINCE, "people": [], "work": [], "epics": [],
            "requests": [request],
        });
        let person = Id::parse("alice").unwrap();
        let envelope = Envelope {
            id: EnvelopeId::from_bytes([1; 16]),
            kind,
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            target: target.into(),
            payload: Payload {
                text: "The new one ".into(),
                choice: Some("a".into()),
                seen: None,
            },
            account: person.clone(),
            at: SINCE.into(),
        };
        let view = serde_json::from_value(view).unwrap();
        request_before(&view, &envelope, &person, clock::parse(SINCE).unwrap())
    }

    #[test]
    fn only_the_same_decision_of_the_same_member_since_the_first_call_is_found() {
        let text = "The new one";
        let (alice, a) = (Some("alice"), Some("a"));
        let at = "2026-12-01T12:00:05Z";
        for (one, is_found) in [
            (message(alice, text, a, at), true),
            (message(alice, text, a, "2026-12-01T11:59:58Z"), true),
            (message(alice, " The new one\n", a, at), true),
            (message(alice, "The  new one", a, at), false),
            (message(alice, text, a, "2026-12-01T11:59:57Z"), false),
            (message(Some("bob"), text, a, at), false),
            (message(None, text, a, at), false),
            (message(alice, "The old one", a, at), false),
            (message(alice, text, Some("b"), at), false),
            (message(alice, text, None, at), false),
        ] {
            let thread = json!([one]);
            let is_there = found(EnvelopeKind::Answer, "r-1", thread.clone()).is_some();
            assert_eq!(is_there, is_found, "{thread}");
        }
        let thread = json!([message(alice, text, a, at)]);
        assert!(found(EnvelopeKind::Judge, "r-1", thread.clone()).is_none());
        assert!(found(EnvelopeKind::Answer, "r-2", thread).is_none());
    }

    /// The decision log and the decision record have the request as it was when it was answered.
    #[test]
    fn the_request_is_given_as_it_was_before_the_answer() {
        let earlier = message(None, "Please look", None, "2026-12-01T10:00:00Z");
        let mine = message(
            Some("alice"),
            "The new one",
            Some("a"),
            "2026-12-01T12:00:05Z",
        );
        let later = message(None, "Thanks", None, "2026-12-01T12:01:00Z");
        let request = found(
            EnvelopeKind::Answer,
            "r-1",
            json!([earlier, mine.clone(), later]),
        );
        let request = request.unwrap();
        let texts: Vec<_> = request
            .thread
            .iter()
            .flatten()
            .map(|one| &one.text)
            .collect();
        assert_eq!(texts, ["Please look"]);
        assert_eq!(request.waiting, None);
        let first = found(EnvelopeKind::Answer, "r-1", json!([mine])).unwrap();
        assert_eq!(first.thread, None);
    }
}
