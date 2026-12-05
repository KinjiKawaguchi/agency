//! Moving the open request with j and k, as the web's desk does, through the requests in the order the list shows
//! them.
use crate::{Group, Inbox, ItemKey};

/// Which way a step goes: j to the next request, k to the one before.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Step {
    Next,
    Previous,
}

impl Inbox {
    /// The requests a step goes through: the decisions, then the questions, as the list shows them after its
    /// conditions, a folded group left out. A change held for the root key is not stepped into.
    pub fn step_order(&self) -> Vec<ItemKey> {
        let rows = self.visible().unwrap_or_default();
        [Group::Decision, Group::Question]
            .into_iter()
            .filter(|group| self.expanded(*group))
            .flat_map(|group| {
                rows.iter()
                    .filter(move |row| row.group == group)
                    .map(|row| row.key.clone())
                    .collect::<Vec<_>>()
            })
            .collect()
    }

    /// The request a step opens. With no request of the order open, either step opens the first one. At either
    /// end a step goes nowhere: None, as it is when there is no request to step to.
    pub fn step(&self, step: Step) -> Option<ItemKey> {
        let order = self.step_order();
        let open = self
            .selected()
            .and_then(|row| order.iter().position(|key| *key == row.key));
        let next = match (open, step) {
            (None, _) => Some(0),
            (Some(at), Step::Next) => Some(at + 1),
            (Some(at), Step::Previous) => at.checked_sub(1),
        };
        next.and_then(|index| order.get(index)).cloned()
    }
}
