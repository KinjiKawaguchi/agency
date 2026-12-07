//! A failure that goes on is said once and not at every pass: what was said last is remembered until a pass succeeds.
use std::sync::Mutex;

#[derive(Default)]
pub struct SaidOnce(Mutex<Option<String>>);

impl SaidOnce {
    /// Whether `failure` is to be said now: it is when it is not what was said last, which it then becomes.
    pub fn is_new(&self, failure: &str) -> bool {
        let mut said = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if said.as_deref() == Some(failure) {
            return false;
        }
        *said = Some(failure.to_owned());
        true
    }

    /// A pass succeeded: the next failure is said again.
    pub fn clear(&self) {
        *self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()) = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_that_goes_on_is_said_once_and_again_after_a_pass_that_succeeded() {
        let said = SaidOnce::default();
        assert!(said.is_new("the outbox could not be read"));
        assert!(!said.is_new("the outbox could not be read"));
        assert!(said.is_new("another failure"), "a different one is said");
        assert!(!said.is_new("another failure"));
        said.clear();
        assert!(
            said.is_new("another failure"),
            "after a success it is said again"
        );
    }
}
