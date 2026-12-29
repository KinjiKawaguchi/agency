//! Which step an agent was at when it raised a request (docs/protocol.md, "Timeline", "A request's step"). It is
//! read from the times of the steps as they are given, so that neither a hook nor the node keeps anything for it, and
//! it does not matter whether the request or the step's change reached the node first.
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::timeline::{is_line, Step, StepRequest, StepState, LINE, REQUESTS};
use agency_proto::view::Request;
use std::collections::HashSet;

/// The open requests of the agent `name` that one of `steps` was under way for. Past the count an answer holds, the
/// latest raised stay.
pub(super) fn step_requests(name: &str, steps: &[Step], requests: &[Request]) -> Vec<StepRequest> {
    let mut own: Vec<(OffsetDateTime, &Request)> = requests
        .iter()
        .filter(|request| request.from == name && is_line(&request.id, LINE))
        .filter_map(|request| Some((clock::parse(request.created_at.as_str())?, request)))
        .collect();
    own.sort_by(|a, b| (b.0, &b.1.id).cmp(&(a.0, &a.1.id)));
    let mut named = HashSet::new();
    own.into_iter()
        .filter(|(_, request)| named.insert(request.id.as_str()))
        .filter_map(|(at, request)| {
            Some(StepRequest {
                id: request.id.clone(),
                step: under_way(steps, at, 1)?.2.to_owned(),
            })
        })
        .take(REQUESTS)
        .collect()
}

/// The step under way at `at`: the deepest one, and of two as deep the one that began last. With it, how deep it is
/// and when the time that holds `at` began.
fn under_way(
    steps: &[Step],
    at: OffsetDateTime,
    deep: usize,
) -> Option<(usize, OffsetDateTime, &str)> {
    steps
        .iter()
        .filter_map(|step| {
            under_way(&step.steps, at, deep + 1)
                .or_else(|| Some((deep, begun(step, at)?, step.id.as_str())))
        })
        .max_by_key(|&(deep, from, id)| (deep, from, id))
}

/// When the time of `step` that holds `at` began, when it has one in which the agent was at it: being done, or
/// waiting or blocked on something, which raising a request may itself have made it.
fn begun(step: &Step, at: OffsetDateTime) -> Option<OffsetDateTime> {
    step.spans.iter().find_map(|span| {
        let is_at_it = matches!(
            span.state,
            StepState::Doing | StepState::Waiting | StepState::Blocked
        );
        let from = clock::parse(span.from.as_str())?;
        let is_before_end = match &span.to {
            Some(to) => at < clock::parse(to.as_str())?,
            None => true,
        };
        (is_at_it && from <= at && is_before_end).then_some(from)
    })
}

#[cfg(test)]
mod tests;
