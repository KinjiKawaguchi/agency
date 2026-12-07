//! What the box's buttons offer for a request, from its kind and what the person has picked and written
//! (`actionsOf` in `web/src/desk/inbox/DecideBox.tsx`, which it follows rule for rule).
use crate::{Group, RequestDetail};
pub use agency_proto::envelope::MAX_TEXT;
use desktop_decide::Draft;

/// How many characters the trimmed text is past the limit, none within it: counted in Unicode scalar values, as the
/// node counts, so that the box and the node agree at the edge.
pub fn characters_over(text: &str) -> usize {
    text.trim().chars().count().saturating_sub(MAX_TEXT)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Primary {
    /// A request that asks for a decision.
    Decide,
    /// A question, which a pick or words answer.
    Reply,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Actions {
    pub primary: Primary,
    pub is_primary_ready: bool,
    /// A comment decides nothing: a second way to send the words, on a request that has options and asks for a
    /// decision.
    pub has_comment: bool,
    pub is_comment_ready: bool,
}

impl RequestDetail<'_> {
    pub fn actions(&self, draft: &Draft) -> Actions {
        let has_options = !self.request.options.is_empty();
        let is_question = self.row.group == Group::Question;
        let is_within_limit = characters_over(&draft.text) == 0;
        // What is written goes to the node as one text, with a decision or alone: past the limit it cannot be sent
        // either way.
        let has_text = !draft.text.trim().is_empty() && is_within_limit;
        let has_choice = draft.choice.is_some();
        Actions {
            primary: if is_question {
                Primary::Reply
            } else {
                Primary::Decide
            },
            // A decision on a request with options needs one picked; a reply is a pick or words; a request with no
            // options is answered with words.
            is_primary_ready: is_within_limit
                && if is_question {
                    has_choice || has_text
                } else if has_options {
                    has_choice
                } else {
                    has_text
                },
            has_comment: !is_question && has_options,
            is_comment_ready: has_text,
        }
    }
}
