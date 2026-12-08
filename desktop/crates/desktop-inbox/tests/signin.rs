//! What the sign-in screen shows for each state and for each way a sign-in or a read can end.
use desktop_client::{
    Error,
    signin::{SignInError, StoreError},
};
use desktop_inbox::{Control, SignInFailure, SignInScreen};
use desktop_words::Words;
use std::collections::BTreeSet;

const ERRORS: [SignInError; 10] = [
    SignInError::Random,
    SignInError::Listener,
    SignInError::TimedOut,
    SignInError::Unreachable,
    SignInError::NotSetUp,
    SignInError::Refused,
    SignInError::TooManyTries,
    SignInError::Redirected,
    SignInError::BadAnswer,
    SignInError::Browser,
];

fn every_state() -> Vec<SignInScreen> {
    let mut states = vec![
        SignInScreen::Fresh,
        SignInScreen::Waiting { port: 49152 },
        SignInScreen::Expired,
        SignInScreen::NotSetUp,
        SignInScreen::NoSecretStore,
        SignInScreen::StoreUnreadable,
        SignInScreen::PortUnavailable,
    ];
    states.extend(
        [
            SignInFailure::TimedOut,
            SignInFailure::NotAccepted,
            SignInFailure::Busy,
            SignInFailure::Unreachable,
            SignInFailure::BadAnswer,
            SignInFailure::BrowserNotOpened,
        ]
        .map(SignInScreen::Failed),
    );
    states
}

#[test]
fn each_way_a_sign_in_ends_is_told_by_its_own_state() {
    let told = |error| SignInScreen::from(error);
    assert_eq!(told(SignInError::NotSetUp), SignInScreen::NotSetUp);
    assert_eq!(
        told(SignInError::NoSecretStore),
        SignInScreen::NoSecretStore
    );
    assert_eq!(told(SignInError::Random), SignInScreen::PortUnavailable);
    assert_eq!(
        told(SignInError::Cancelled),
        SignInScreen::Fresh,
        "a cancel is no error"
    );
    assert_eq!(told(SignInError::Listener), SignInScreen::PortUnavailable);
    assert_eq!(
        told(SignInError::TimedOut),
        SignInScreen::Failed(SignInFailure::TimedOut)
    );
    assert_eq!(
        told(SignInError::Refused),
        SignInScreen::Failed(SignInFailure::NotAccepted)
    );
    assert_eq!(
        told(SignInError::TooManyTries),
        SignInScreen::Failed(SignInFailure::Busy)
    );
    assert_eq!(
        told(SignInError::Unreachable),
        SignInScreen::Failed(SignInFailure::Unreachable)
    );
    assert_eq!(
        told(SignInError::Redirected),
        SignInScreen::Failed(SignInFailure::BadAnswer)
    );
    assert_eq!(
        told(SignInError::BadAnswer),
        SignInScreen::Failed(SignInFailure::BadAnswer)
    );
    assert_eq!(
        told(SignInError::Browser),
        SignInScreen::Failed(SignInFailure::BrowserNotOpened)
    );
    for error in ERRORS {
        assert_ne!(
            SignInScreen::from(error),
            SignInScreen::Fresh,
            "{error:?} is never the invitation"
        );
    }
}

#[test]
fn a_store_that_cannot_be_used_and_one_that_cannot_be_read_are_told_apart() {
    assert_eq!(
        SignInScreen::from(StoreError::Unavailable),
        SignInScreen::NoSecretStore
    );
    assert_eq!(
        SignInScreen::from(StoreError::Failed),
        SignInScreen::StoreUnreadable
    );
}

#[test]
fn only_a_gone_sign_in_sends_a_read_back_to_the_screen() {
    assert_eq!(
        SignInScreen::from_read(Error::Redirect),
        Some(SignInScreen::Expired)
    );
    assert_eq!(
        SignInScreen::from_read(Error::WrongAccount),
        Some(SignInScreen::Expired)
    );
    assert_eq!(
        SignInScreen::from_read(Error::SignInNotTaken),
        Some(SignInScreen::Expired)
    );
    for error in [
        Error::Transport,
        Error::NotAdmitted,
        Error::Rejected(503),
        Error::InvalidResponse,
        Error::UpdateApp,
        Error::UpdateNode,
    ] {
        assert_eq!(SignInScreen::from_read(error), None, "{error:?}");
    }
}

#[test]
fn every_state_says_a_sentence_of_its_own_in_each_language_and_has_one_stable_name() {
    for words in [Words::English, Words::Japanese] {
        let states = every_state();
        let sentences: BTreeSet<_> = states.iter().map(|state| state.message(words)).collect();
        assert_eq!(sentences.len(), states.len(), "{words:?}");
    }
    let names: BTreeSet<_> = every_state().iter().map(|state| state.name()).collect();
    assert_eq!(names.len(), every_state().len());
}

#[test]
fn waiting_offers_to_cancel_and_every_other_state_offers_to_sign_in() {
    for state in every_state() {
        let expected = if matches!(state, SignInScreen::Waiting { .. }) {
            (Control::Cancel, "Cancel", "キャンセル")
        } else {
            (Control::SignIn, "Sign in", "サインイン")
        };
        assert_eq!(state.control(), expected.0, "{state:?}");
        assert_eq!(state.control_label(Words::English), expected.1);
        assert_eq!(state.control_label(Words::Japanese), expected.2);
    }
}

#[test]
fn the_waiting_screen_shows_the_port_and_no_other_state_does() {
    for state in every_state() {
        let text = state.message(Words::English);
        assert_eq!(
            text.contains("49152"),
            matches!(state, SignInScreen::Waiting { .. }),
            "{text}"
        );
    }
}
