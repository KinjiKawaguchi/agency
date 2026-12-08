//! What the client's answers to the post of a message are to the send: every error that is not an answer is "may have
//! been kept", and the node's own answers keep their meaning.
use desktop_client::{
    Error,
    talk::{MessageAnswer, MessageTaken},
};
use desktop_talk::{PostAnswer, Taken, Unposted, post_answer};

/// The answer is a failure, and this one.
fn assert_failed(answer: Result<MessageAnswer, Error>, why: Unposted) {
    assert_eq!(post_answer(&answer), PostAnswer::Failed(why));
}

#[test]
fn the_nodes_answers_keep_their_meaning() {
    assert_eq!(
        post_answer(&Ok(MessageAnswer::Taken(MessageTaken::Queued))),
        PostAnswer::Taken(Taken::Queued)
    );
    assert_eq!(
        post_answer(&Ok(MessageAnswer::Taken(MessageTaken::Delivered))),
        PostAnswer::Taken(Taken::Delivered)
    );
    assert_failed(Ok(MessageAnswer::SignInGone), Unposted::SignInGone);
    assert_failed(
        Ok(MessageAnswer::DeviceNotAccepted),
        Unposted::DeviceNotAccepted,
    );
    assert_failed(Ok(MessageAnswer::NotAccount), Unposted::NotAccount);
    assert_failed(Ok(MessageAnswer::NotAnswering), Unposted::NotAnswering);
    assert_failed(
        Ok(MessageAnswer::Refused(Some("a reason".into()))),
        Unposted::Refused(Some("a reason".into())),
    );
    assert_failed(
        Ok(MessageAnswer::Busy {
            retry_after_seconds: Some(7),
        }),
        Unposted::Busy {
            retry_after_seconds: Some(7),
        },
    );
    assert_failed(
        Ok(MessageAnswer::Busy {
            retry_after_seconds: None,
        }),
        Unposted::Busy {
            retry_after_seconds: None,
        },
    );
}

#[test]
fn any_error_that_is_not_an_answer_may_have_kept_the_message() {
    for error in [
        Error::ResponseTooLarge,
        Error::Transport,
        Error::Redirect,
        Error::NotAdmitted,
        Error::SignInNotTaken,
        Error::WrongAccount,
        Error::Rejected(404),
        Error::Rejected(409),
        Error::Rejected(500),
        Error::InvalidPath,
        Error::InvalidIdentity,
        Error::InvalidResponse,
    ] {
        assert_eq!(
            post_answer(&Err(error)),
            PostAnswer::Failed(Unposted::NotAnswering),
            "{error:?}"
        );
    }
}
