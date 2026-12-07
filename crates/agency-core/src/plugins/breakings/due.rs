//! Which actions of the open breakings are due now, within the bounds of "When a rule breaks".
use super::steps::PER_RULE;
use super::{time, Action, FiledRequest, RuleBreakings, RuleOf, Step};
use agency_proto::clock::OffsetDateTime;

/// The node's bounds: requests it filed that wait for the owner, in one team and in all, and rule notices in 24 hours.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub per_team: usize,
    pub per_node: usize,
    pub notices: usize,
}

pub const BOUNDS: Bounds = Bounds {
    per_team: 20,
    per_node: 100,
    notices: 50,
};

/// An action to take now: claimed for the first time, or a call that failed made again with the same claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Due {
    pub rule: RuleOf,
    pub action: Action,
    pub is_retry: bool,
}

/// The actions due at `now`, oldest breaking first. `waits` says whether a request the node filed still waits for the
/// owner; the caller answers yes when it cannot tell (a team's view that cannot be read), so that a bound never takes
/// an unknown for room.
///
/// An action is due when its breaking is open, it was not taken in it, and it was not taken for the same rule in the
/// last 24 hours; a request when no request the node filed for the same rule waits, and when the node's requests that
/// wait, with those claimed and not settled, leave room in the team and in all; a notice when the notices of the last
/// 24 hours (a claimed one among them) leave room. A claimed call that failed is due again once its wait is over: it is
/// the same claim, already counted.
pub fn due(
    record: &RuleBreakings,
    now: OffsetDateTime,
    waits: impl Fn(&FiledRequest) -> bool,
    bounds: Bounds,
) -> Vec<Due> {
    let mut room = Room::of(record, now, waits);
    let mut found = Vec::new();
    for breaking in &record.open {
        for action in [Action::Notify, Action::Request] {
            let is_due = match breaking.step(action) {
                Some(Step::Claimed {
                    retry_at: Some(retry_at),
                    ..
                }) => time(retry_at, now) <= now,
                Some(Step::Waiting) => {
                    is_past_rule_bound(record, &breaking.rule, action, now)
                        && room.take(action, &breaking.rule, bounds)
                }
                Some(Step::Claimed { retry_at: None, .. } | Step::Done) | None => false,
            };
            if is_due {
                let is_retry = matches!(breaking.step(action), Some(Step::Claimed { .. }));
                found.push(Due {
                    rule: breaking.rule.clone(),
                    action,
                    is_retry,
                });
            }
        }
    }
    found
}

/// What the bounds have left: the rules whose request waits, the node's requests that wait or are claimed (in all and
/// by team), and the notices of the last 24 hours.
struct Room {
    rules_waiting: Vec<RuleOf>,
    requests: Vec<RuleOf>,
    notices: usize,
}

impl Room {
    fn of(
        record: &RuleBreakings,
        now: OffsetDateTime,
        waits: impl Fn(&FiledRequest) -> bool,
    ) -> Self {
        let rules_waiting: Vec<RuleOf> = record
            .requests
            .iter()
            .filter(|one| waits(one))
            .map(|one| one.rule.clone())
            .collect();
        let requests = rules_waiting
            .iter()
            .chain(claimed(record, Action::Request))
            .cloned()
            .collect();
        Self {
            rules_waiting,
            requests,
            notices: told_within(record, now),
        }
    }

    /// Whether `action` of `rule` has room, and if so takes it.
    fn take(&mut self, action: Action, rule: &RuleOf, bounds: Bounds) -> bool {
        match action {
            Action::Notify => {
                let has_room = self.notices < bounds.notices;
                self.notices += usize::from(has_room);
                has_room
            }
            Action::Request => {
                let in_team = self
                    .requests
                    .iter()
                    .filter(|one| one.org == rule.org && one.unit == rule.unit)
                    .count();
                let has_room = !self.rules_waiting.contains(rule)
                    && in_team < bounds.per_team
                    && self.requests.len() < bounds.per_node;
                if has_room {
                    self.requests.push(rule.clone());
                }
                has_room
            }
        }
    }
}

/// The rules whose `action` is claimed and not settled.
fn claimed(record: &RuleBreakings, action: Action) -> impl Iterator<Item = &RuleOf> {
    record
        .open
        .iter()
        .filter(move |one| matches!(one.step(action), Some(Step::Claimed { .. })))
        .map(|one| &one.rule)
}

/// How many notices were told in the 24 hours before `now`.
fn told_within(record: &RuleBreakings, now: OffsetDateTime) -> usize {
    record
        .notices
        .iter()
        .filter(|at| time(at, now) + PER_RULE > now)
        .count()
}

/// Whether `action` was last taken for `rule` 24 hours before `now` or earlier, or never.
fn is_past_rule_bound(
    record: &RuleBreakings,
    rule: &RuleOf,
    action: Action,
    now: OffsetDateTime,
) -> bool {
    record
        .last
        .iter()
        .filter(|one| &one.rule == rule && one.action == action)
        .all(|one| time(&one.at, now) + PER_RULE <= now)
}
