use crate::Place;
use std::collections::HashMap;

/// What the person has written and not sent, for each conversation: kept while the app runs, so that leaving a
/// conversation, a failed send or an expired message loses no words. Keep one for each account; a switch of account
/// starts a new one, so that no account sees another's words.
#[derive(Clone, Debug, Default)]
pub struct Composer {
    drafts: HashMap<Place, String>,
}

impl Composer {
    pub fn new() -> Self {
        Self::default()
    }

    /// The words kept for `place`, if any.
    pub fn draft(&self, place: &Place) -> Option<&str> {
        self.drafts.get(place).map(String::as_str)
    }

    /// `text` is what the field holds now: nothing at all is not kept, so that an emptied field is the same as one never
    /// written in.
    pub fn with_draft(&self, place: &Place, text: &str) -> Self {
        let mut drafts = self.drafts.clone();
        if text.is_empty() {
            drafts.remove(place);
        } else {
            drafts.insert(place.clone(), text.to_owned());
        }
        Self { drafts }
    }

    /// The words of a send that was taken are no longer a draft.
    pub fn without(&self, place: &Place) -> Self {
        self.with_draft(place, "")
    }
}
