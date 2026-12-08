//! What was written in each conversation's box, kept above the talk page: a sign-in that ends builds the page again,
//! and the person who comes back from signing in finds their words in the box of the same conversation.
use desktop_talk::Place;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

/// The words in the boxes by conversation; a clone is the same store.
#[derive(Clone, Default)]
pub struct Drafts(Rc<RefCell<HashMap<Place, String>>>);

impl Drafts {
    /// What the box of `place` held when it was last changed, or nothing.
    pub fn of(&self, place: &Place) -> String {
        self.0.borrow().get(place).cloned().unwrap_or_default()
    }

    /// The box of `place` now holds `text`: what it held before is no longer kept.
    pub fn keep(&self, place: &Place, text: &str) {
        self.0.borrow_mut().insert(place.clone(), text.to_owned());
    }
}
