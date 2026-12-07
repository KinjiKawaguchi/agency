use crate::{Error, Result};
use serde::Deserialize;

/// The most characters a conversation's target has.
const MOST_CHARACTERS: usize = 120;

/// What a conversation is keyed by (`talkWith`, the target a message names): one URL path segment that no parser
/// resolves. It starts with a letter or a digit and holds letters, digits, `_` and `-` (protocol, "Messages to
/// agents"). It is checked where an answer is read and before a route is built from it, so that a `.` or `..` never
/// reaches a request.
#[derive(Clone, Debug, Eq, Hash, PartialEq, Deserialize)]
#[serde(try_from = "String")]
pub struct TalkWith(String);

impl TalkWith {
    pub fn new(text: &str) -> Result<Self> {
        let mut characters = text.chars();
        let is_target = characters
            .next()
            .is_some_and(|first| first.is_ascii_alphanumeric())
            && text.len() <= MOST_CHARACTERS
            && characters.all(|next| next.is_ascii_alphanumeric() || next == '_' || next == '-');
        if is_target {
            Ok(Self(text.to_owned()))
        } else {
            Err(Error::InvalidPath)
        }
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for TalkWith {
    type Error = Error;

    fn try_from(text: String) -> Result<Self> {
        Self::new(&text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        /// Whatever text is given, a target that is taken is one segment of a path: nothing a path resolves or
        /// splits on, and not `.` or `..`.
        #[test]
        fn a_target_that_is_taken_is_never_more_than_one_plain_segment(text in "\\PC{0,130}") {
            if let Ok(target) = TalkWith::new(&text) {
                let plain = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
                prop_assert!(target.as_str().chars().all(plain));
                prop_assert!(!target.as_str().starts_with(['_', '-']));
                prop_assert_eq!(target.as_str(), text.as_str());
            }
        }
    }

    #[test]
    fn a_target_is_one_safe_path_segment() {
        for good in ["lead", "swe-1", "A_b-9", "9", &"a".repeat(120)] {
            assert!(TalkWith::new(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            ".",
            "..",
            "-a",
            "_a",
            "a b",
            "a/b",
            "a.b",
            "a?b",
            "a#b",
            "a%2e",
            "é",
            "a\n",
            &"a".repeat(121),
        ] {
            assert_eq!(TalkWith::new(bad), Err(Error::InvalidPath), "{bad:?}");
        }
    }
}
