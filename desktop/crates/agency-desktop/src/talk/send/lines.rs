//! What the composer says, in the app's words and never the node's own: why a text cannot be sent, why a send did not
//! end in a message the node took, and what the team's setting means for this app's key.
use desktop_client::talk::Custody;
use desktop_talk::{
    CustodyNote, DraftRefusal, Failure, MOST_CHARACTERS, Unposted, Unsigned, refusal_of,
    refusal_sentence,
};
use desktop_words::{Words, integer};

/// What is wrong with the words in the field, said under it; nothing for a field that is only empty (the send button is
/// off, and there is nothing to say).
pub(super) fn draft_line(words: Words, refusal: DraftRefusal) -> Option<String> {
    match refusal {
        DraftRefusal::Empty => None,
        DraftRefusal::TooLong => Some(words.composer_too_long(&integer(MOST_CHARACTERS))),
        DraftRefusal::Hidden => Some(words.composer_hidden().to_owned()),
    }
}

/// Why a send ended without the node having taken the message. `org` is the one the device is not added in.
pub(super) fn failure_line(words: Words, failure: &Failure, org: &str) -> String {
    match failure {
        Failure::Unsigned(Unsigned::NoQualifiedKey) => words.composer_no_key().to_owned(),
        Failure::Unsigned(Unsigned::Declined | Unsigned::ProviderFailed) => {
            words.composer_not_signed().to_owned()
        }
        Failure::Unposted(unposted) => unposted_line(words, unposted, org),
    }
}

fn unposted_line(words: Words, unposted: &Unposted, org: &str) -> String {
    match unposted {
        // The sign-in is mended on the screen that follows; the words are still in the field.
        Unposted::SignInGone => words.composer_not_sent().to_owned(),
        Unposted::DeviceNotAccepted => words.composer_cannot_add_in(org),
        Unposted::NotAccount => {
            words.write_failure(words.composer_not_sent(), words.refusal_owner_only())
        }
        Unposted::Refused(reason) => words.write_failure(
            words.composer_not_sent(),
            &refusal_sentence(refusal_of(reason.as_deref()), words),
        ),
        Unposted::Busy {
            retry_after_seconds: Some(seconds),
        } => words.write_failure(
            words.composer_busy(),
            &words.composer_busy_wait(usize::try_from(*seconds).unwrap_or(usize::MAX)),
        ),
        Unposted::Busy {
            retry_after_seconds: None,
        } => words.composer_busy().to_owned(),
        Unposted::NotAnswering => words.composer_not_answering().to_owned(),
        Unposted::Expired => words.composer_expired().to_owned(),
    }
}

/// What the team's setting means for this app's key, said above the field before anything is written.
pub(super) fn custody_line(words: Words, note: &CustodyNote) -> String {
    match note {
        CustodyNote::Off => words.composer_custody_off().to_owned(),
        CustodyNote::Takes { takes, .. } => {
            let names: Vec<&str> = takes
                .iter()
                .map(|custody| custody_name(words, *custody))
                .collect();
            words.composer_custody_takes(&names)
        }
    }
}

fn custody_name(words: Words, custody: Custody) -> &'static str {
    match custody {
        Custody::Hardware => words.custody_hardware(),
        Custody::Browser => words.custody_browser(),
        Custody::File => words.custody_file(),
    }
}
