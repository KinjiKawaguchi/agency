//! The steps of the record: each takes a record and gives the next, and changes nothing else.
use super::{
    stamp, time, Action, Breaking, FiledRequest, LastTaken, RequestCall, RuleBreakings, RuleOf,
    Step,
};
use agency_proto::clock::{Duration, OffsetDateTime};
use agency_proto::plugin::RuleState;
use agency_proto::Timestamp;

/// How long an action is held back for a rule after it was last taken, and how long a notice counts for the node.
pub const PER_RULE: Duration = Duration::hours(24);
/// How long a call that failed waits before it is made again.
pub const RETRY_AFTER: Duration = Duration::minutes(15);
/// How many closes of a request may fail before it no longer counts as its rule's waiting request.
pub const CLOSE_TRIES: u8 = 3;

/// How a claimed action came out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The notice was told.
    Told,
    /// The runtime filed the request, with this id.
    Filed(String),
    /// Nothing was filed and to try later (503, or the runtime could not be described), or no answer from a runtime that
    /// answers the same `writeId` once: the same call, with the same `writeId` and words, waits `RETRY_AFTER`.
    Retry,
    /// A 429: nothing was filed, and the runtime answers the same key with 429 again. The call waits `RETRY_AFTER` and is
    /// then the first under a new key, with the words of then.
    Refused429,
    /// Refused (400, 403, 404, 409); lost (no answer, or a restart before the answer was written, with a runtime that
    /// does not answer the same write once: it may have been filed, so it is never asked again); or its team can no
    /// longer take it (moved to another node): not taken again in this breaking.
    Ended,
}

/// An open breaking with the steps of the actions its attachment still names; a claimed request stays, named or not.
fn still_named(one: &Breaking, actions: &[Action]) -> Breaking {
    [Action::Notify, Action::Request]
        .into_iter()
        .fold(one.clone(), |one, action| {
            let step = one.step(action).cloned().filter(|step| {
                actions.contains(&action)
                    || (action == Action::Request && matches!(step, Step::Claimed { .. }))
            });
            one.with_step(action, step)
        })
}

impl RuleBreakings {
    /// What a read found of a rule whose attachment names `actions`: `broken` starts a breaking when none is open,
    /// `ok` and `off` end the open one, and `unknown` changes nothing (it is never `ok`).
    pub fn observed(
        self,
        rule: &RuleOf,
        state: RuleState,
        actions: &[Action],
        now: OffsetDateTime,
    ) -> Self {
        match state {
            RuleState::Broken if self.breaking(rule).is_none() && !actions.is_empty() => {
                let named = |action| actions.contains(&action).then_some(Step::Waiting);
                let started = Breaking {
                    rule: rule.clone(),
                    started: stamp(now),
                    notify: named(Action::Notify),
                    request: named(Action::Request),
                    is_ended: false,
                };
                Self {
                    open: self.open.into_iter().chain([started]).collect(),
                    ..self
                }
            }
            RuleState::Ok | RuleState::Off => self.ended(rule),
            RuleState::Broken | RuleState::Unknown => self,
        }
    }

    /// A waiting action that cannot be taken in this breaking (its team no longer passes the checks): done, without a
    /// claim, so that it neither counts for the bounds nor is tried again until the rule breaks again.
    pub fn given_up(self, rule: &RuleOf, action: Action) -> Self {
        match self.breaking(rule).and_then(|one| one.step(action)) {
            Some(Step::Waiting) => self.with_step(rule, action, Step::Done),
            Some(Step::Claimed { .. } | Step::Done) | None => self,
        }
    }

    /// Ends the open breaking of `rule`, if any: a request the node filed for it and that still waits is to be closed,
    /// and one it claimed and has not settled is kept to be settled (`isEnded`).
    pub fn ended(self, rule: &RuleOf) -> Self {
        if self.breaking(rule).is_none_or(|one| one.is_ended) {
            return self;
        }
        let requests = self
            .requests
            .into_iter()
            .map(|one| match &one.rule == rule {
                true => FiledRequest {
                    to_close: true,
                    ..one
                },
                false => one,
            })
            .collect();
        let open = self
            .open
            .into_iter()
            .filter_map(|one| match (&one.rule == rule, &one.request) {
                (false, _) => Some(one),
                (true, Some(Step::Claimed { .. })) => Some(Breaking {
                    notify: None,
                    is_ended: true,
                    ..one
                }),
                (true, _) => None,
            })
            .collect();
        Self {
            open,
            requests,
            ..self
        }
    }

    /// Follows the attachments as they are now: `named` gives the actions an attachment names for a rule, none when the
    /// attachment is taken away or its unit is gone. A breaking with no named action that has a step ends (`ended`
    /// keeps its claimed request to be settled). In one that stays open, an action no longer named loses its step, but
    /// a claimed request, which stays until it is settled, and a request the node filed for an action no longer named
    /// is to be closed. An action named again later starts nothing in this breaking: its step is gone.
    pub fn followed(self, named: impl Fn(&RuleOf) -> Option<Vec<Action>>) -> Self {
        let named_of = |one: &Breaking| named(&one.rule).unwrap_or_default();
        let ending: Vec<RuleOf> = self
            .open
            .iter()
            .filter(|one| !one.is_ended)
            .filter(|one| {
                let actions = named_of(one);
                !actions.iter().any(|action| one.step(*action).is_some())
            })
            .map(|one| one.rule.clone())
            .collect();
        let record = ending.iter().fold(self, |record, rule| record.ended(rule));
        let unnamed_requests: Vec<RuleOf> = record
            .open
            .iter()
            .filter(|one| !one.is_ended && !named_of(one).contains(&Action::Request))
            .map(|one| one.rule.clone())
            .collect();
        let still = |one: &Breaking| match one.is_ended {
            true => one.clone(),
            false => still_named(one, &named_of(one)),
        };
        Self {
            open: record.open.iter().map(still).collect(),
            requests: record
                .requests
                .into_iter()
                .map(|one| match unnamed_requests.contains(&one.rule) {
                    true => FiledRequest {
                        to_close: true,
                        ..one
                    },
                    false => one,
                })
                .collect(),
            ..record
        }
    }

    /// Claims an action of an open breaking: its attempt is written, with a request's `call` (its `writeId` and words),
    /// before the call is made, and it counts at once for the bounds, so that a second read of the same rule finds it
    /// claimed. A call that waits to be made again is the same claim and counts no more: it keeps the `writeId`, the
    /// time of the first call and the words, unless the next call is the first under a key (after a 429), which takes
    /// `call` and `now` as the first call did.
    pub fn claimed(
        self,
        rule: &RuleOf,
        action: Action,
        call: Option<RequestCall>,
        now: OffsetDateTime,
    ) -> Self {
        let Some(breaking) = self.breaking(rule) else {
            return self;
        };
        match breaking.step(action).cloned() {
            // An ended breaking keeps only its claimed request, so a waiting action is always of an open one.
            Some(Step::Waiting) => self.first_claim(rule, action, call, now),
            Some(Step::Claimed {
                at,
                write_id,
                first_call_at: Some(first_call_at),
                words,
                ..
            }) => {
                let step = Step::Claimed {
                    at,
                    write_id,
                    first_call_at: Some(first_call_at),
                    words,
                    retry_at: None,
                };
                self.with_step(rule, action, step)
            }
            Some(Step::Claimed { at, .. }) => {
                let step = first_call(at, call, now);
                self.with_step(rule, action, step)
            }
            Some(Step::Done) | None => self,
        }
    }

    fn first_claim(
        self,
        rule: &RuleOf,
        action: Action,
        call: Option<RequestCall>,
        now: OffsetDateTime,
    ) -> Self {
        let claim = first_call(stamp(now), call, now);
        let last = self
            .last
            .into_iter()
            .filter(|one| !(&one.rule == rule && one.action == action))
            .chain([LastTaken {
                rule: rule.clone(),
                action,
                at: stamp(now),
            }])
            .collect();
        let notices = match action {
            Action::Notify => self.notices.into_iter().chain([stamp(now)]).collect(),
            Action::Request => self.notices,
        };
        Self {
            last,
            notices,
            ..self
        }
        .with_step(rule, action, claim)
    }

    /// Settles a claimed action with how its call came out. A breaking that ended meanwhile goes once its claim is
    /// settled, and a request filed for it is to be closed. A request filed for a claim the record no longer holds (its
    /// action no longer named, or the record lost) is still the node's: it is kept, to be closed, never dropped.
    pub fn settled(
        self,
        rule: &RuleOf,
        action: Action,
        outcome: Outcome,
        now: OffsetDateTime,
    ) -> Self {
        let claim = self.breaking(rule).and_then(|one| match one.step(action) {
            Some(step @ Step::Claimed { .. }) => Some((one.is_ended, step.clone())),
            Some(Step::Waiting | Step::Done) | None => None,
        });
        let Some((
            is_ended,
            Step::Claimed {
                at,
                write_id,
                first_call_at,
                words,
                ..
            },
        )) = claim
        else {
            return match outcome {
                Outcome::Filed(id) => self.with_request(rule, id, true, now),
                Outcome::Told | Outcome::Retry | Outcome::Refused429 | Outcome::Ended => self,
            };
        };
        let retry_at = Some(stamp(now + RETRY_AFTER));
        let (record, step) = match outcome {
            Outcome::Retry => {
                let step = Step::Claimed {
                    at,
                    write_id,
                    first_call_at,
                    words,
                    retry_at,
                };
                (self, step)
            }
            Outcome::Refused429 => {
                let step = Step::Claimed {
                    at,
                    write_id: None,
                    first_call_at: None,
                    words: None,
                    retry_at,
                };
                (self, step)
            }
            Outcome::Filed(id) => (self.with_request(rule, id, is_ended, now), Step::Done),
            Outcome::Told | Outcome::Ended => (self, Step::Done),
        };
        match (is_ended, &step) {
            (true, Step::Done) => Self {
                open: record
                    .open
                    .into_iter()
                    .filter(|one| &one.rule != rule)
                    .collect(),
                ..record
            },
            _ => record.with_step(rule, action, step),
        }
    }

    /// With the node's request `id`, filed for `rule`; a request already kept is kept once.
    fn with_request(self, rule: &RuleOf, id: String, to_close: bool, now: OffsetDateTime) -> Self {
        if self.requests.iter().any(|one| one.id == id) {
            return self;
        }
        let filed = FiledRequest {
            rule: rule.clone(),
            id,
            filed_at: stamp(now),
            to_close,
            close_failures: 0,
        };
        Self {
            requests: self.requests.into_iter().chain([filed]).collect(),
            ..self
        }
    }

    /// The node's request `id` stopped waiting while its breaking is open, and the owner did not decide it through the
    /// node: it is no longer kept, and the time is counted.
    pub fn closed_by_team(self, id: &str, now: OffsetDateTime) -> Self {
        let next = self.without_request(id);
        Self {
            closed_by_team: next
                .closed_by_team
                .into_iter()
                .chain([stamp(now)])
                .collect(),
            ..next
        }
    }

    /// The node's request `id` no longer waits for the owner, or was closed: it is no longer kept.
    pub fn without_request(self, id: &str) -> Self {
        Self {
            requests: self
                .requests
                .into_iter()
                .filter(|one| one.id != id)
                .collect(),
            ..self
        }
    }

    /// A close of the node's request `id` failed; after `CLOSE_TRIES` it is no longer kept, so that a request the
    /// runtime will not close does not hold back its rule's next breaking for good.
    pub fn close_failed(self, id: &str) -> Self {
        let requests = self
            .requests
            .into_iter()
            .filter_map(|one| match one.id == id {
                true => {
                    let close_failures = one.close_failures.saturating_add(1);
                    (close_failures < CLOSE_TRIES).then_some(FiledRequest {
                        close_failures,
                        ..one
                    })
                }
                false => Some(one),
            })
            .collect();
        Self { requests, ..self }
    }

    /// Without the times that no longer count: an action last taken, and a notice told, 24 hours ago or more.
    pub fn pruned(self, now: OffsetDateTime) -> Self {
        let counts = |at: &Timestamp| time(at, now) + PER_RULE > now;
        Self {
            last: self
                .last
                .into_iter()
                .filter(|one| counts(&one.at))
                .collect(),
            notices: self.notices.into_iter().filter(|at| counts(at)).collect(),
            closed_by_team: self
                .closed_by_team
                .into_iter()
                .filter(|at| counts(at))
                .collect(),
            ..self
        }
    }

    pub(super) fn with_step(self, rule: &RuleOf, action: Action, step: Step) -> Self {
        let open = self
            .open
            .into_iter()
            .map(|one| match &one.rule == rule {
                true => one.with_step(action, Some(step.clone())),
                false => one,
            })
            .collect();
        Self { open, ..self }
    }
}

/// A claim whose call `now` is the first under its key: a request's `writeId` and words as `call` gives them.
fn first_call(at: Timestamp, call: Option<RequestCall>, now: OffsetDateTime) -> Step {
    let (write_id, first_call_at, words) = match call {
        Some(call) => (call.write_id, Some(stamp(now)), Some(call.words)),
        None => (None, None, None),
    };
    Step::Claimed {
        at,
        write_id,
        first_call_at,
        words,
        retry_at: None,
    }
}
