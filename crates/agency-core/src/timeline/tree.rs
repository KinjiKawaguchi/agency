//! A step and the steps under it.
use super::state::{Millis, Node, Span};
use agency_proto::timeline::StepState;

impl Node {
    pub fn new(id: &str, at: Millis) -> Self {
        Self {
            id: id.into(),
            title: None,
            reference: None,
            is_named_withheld: false,
            state: StepState::Todo,
            was_begun: false,
            line: None,
            is_line_withheld: false,
            changed_at: at,
            spans: Vec::new(),
            steps: Vec::new(),
        }
    }

    pub fn is_begun(&self) -> bool {
        self.was_begun || self.steps.iter().any(Node::is_begun)
    }

    /// Whether the step still has a time that goes on, which a session that stopped it has not.
    pub fn is_going_on(&self) -> bool {
        self.spans.last().is_some_and(|span| span.to.is_none())
    }

    pub fn is_finished(&self) -> bool {
        matches!(self.state, StepState::Done | StepState::Dropped)
    }

    fn close(&mut self, at: Millis) {
        if let Some(span) = self.spans.last_mut() {
            span.to.get_or_insert(at.max(span.from));
        }
    }

    /// Whether the step counts for the step it is a part of.
    pub fn is_live(&self) -> bool {
        self.state != StepState::Dropped
    }

    /// Whether the step was not in `state` yet, and is now. One that its session stopped is paused without a time
    /// that goes on, so pausing it opens one.
    pub fn move_to(&mut self, state: StepState, at: Millis) -> bool {
        let has_times = !matches!(
            state,
            StepState::Todo | StepState::Done | StepState::Dropped
        );
        if self.state == state && (!has_times || self.is_going_on()) {
            return false;
        }
        self.close(at);
        if has_times {
            self.spans.push(Span {
                state,
                from: at,
                to: None,
            });
        }
        self.state = state;
        self.was_begun |= state != StepState::Todo;
        true
    }

    /// The session ends: an unfinished step stops where it is, paused when begun.
    pub fn stop(&mut self, at: Millis) {
        if self.is_finished() || self.state == StepState::Todo {
            return;
        }
        self.close(at);
        if self.state == StepState::Blocked {
            self.line = None;
            self.is_line_withheld = false;
        }
        if self.state != StepState::Paused {
            self.state = StepState::Paused;
            self.changed_at = at;
        }
    }

    /// The latest change of the step or of one under it.
    pub fn latest(&self) -> Millis {
        let under = self.steps.iter().map(Node::latest).max();
        under.map_or(self.changed_at, |under| under.max(self.changed_at))
    }
}

pub(super) fn find<'a>(steps: &'a mut [Node], id: &str) -> Option<&'a mut Node> {
    for step in steps.iter_mut() {
        if step.id == id {
            return Some(step);
        }
        if let Some(found) = find(&mut step.steps, id) {
            return Some(found);
        }
    }
    None
}

/// How deep the step `id` stands, a top step being 1 deep.
pub(super) fn depth(steps: &[Node], id: &str) -> Option<usize> {
    steps.iter().find_map(|step| {
        if step.id == id {
            return Some(1);
        }
        depth(&step.steps, id).map(|under| under + 1)
    })
}

/// Puts `node` after the step `after`, beside it, or gives it back when there is no such step.
pub(super) fn insert_after(steps: &mut Vec<Node>, after: &str, node: Node) -> Option<Node> {
    if let Some(index) = steps.iter().position(|step| step.id == after) {
        steps.insert(index + 1, node);
        return None;
    }
    steps.iter_mut().try_fold(node, |node, step| {
        insert_after(&mut step.steps, after, node)
    })
}

pub(super) fn each(steps: &mut [Node], change: &mut impl FnMut(&mut Node)) {
    for step in steps {
        change(step);
        each(&mut step.steps, change);
    }
}

pub(super) fn walk(steps: &[Node]) -> Vec<&Node> {
    steps
        .iter()
        .flat_map(|step| std::iter::once(step).chain(walk(&step.steps)))
        .collect()
}

/// Gives up `node` and the steps under it: what was never begun leaves, what was finished stays finished, and
/// the rest stays as dropped.
fn given_up(mut node: Node, at: Millis) -> Option<Node> {
    node.steps = std::mem::take(&mut node.steps)
        .into_iter()
        .filter_map(|step| given_up(step, at))
        .collect();
    if node.state == StepState::Done {
        return Some(node);
    }
    if !node.is_begun() {
        return None;
    }
    if node.move_to(StepState::Dropped, at) {
        node.line = None;
        node.is_line_withheld = false;
        node.changed_at = at;
    }
    Some(node)
}

/// Whether there is a step `id`, which is then given up.
pub(super) fn drop_step(steps: &mut Vec<Node>, id: &str, at: Millis) -> bool {
    if let Some(index) = steps.iter().position(|step| step.id == id) {
        if let Some(kept) = given_up(steps.remove(index), at) {
            steps.insert(index, kept);
        }
        return true;
    }
    steps
        .iter_mut()
        .any(|step| drop_step(&mut step.steps, id, at))
}
