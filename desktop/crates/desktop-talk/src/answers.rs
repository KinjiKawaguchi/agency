use crate::{PostAnswer, Taken, Unposted};
use desktop_client::{
    Error,
    talk::{MessageAnswer, MessageTaken},
};

/// What the client's answer to the post of a signed message is to the send.
///
/// Any error that is not an answer of the node's (the response was too large, even on a success; the transport failed;
/// the client raised anything once the request could have gone out) is "may have been kept": the same message is
/// posted again, with the same bytes, never given up as dead nor sent under a new id. The hour ends it.
pub fn post_answer(answer: &Result<MessageAnswer, Error>) -> PostAnswer {
    match answer {
        Ok(MessageAnswer::Taken(MessageTaken::Queued)) => PostAnswer::Taken(Taken::Queued),
        Ok(MessageAnswer::Taken(MessageTaken::Delivered)) => PostAnswer::Taken(Taken::Delivered),
        Ok(MessageAnswer::SignInGone) => PostAnswer::Failed(Unposted::SignInGone),
        Ok(MessageAnswer::DeviceNotAccepted) => PostAnswer::Failed(Unposted::DeviceNotAccepted),
        Ok(MessageAnswer::NotAccount) => PostAnswer::Failed(Unposted::NotAccount),
        Ok(MessageAnswer::Refused(reason)) => PostAnswer::Failed(Unposted::Refused(reason.clone())),
        Ok(MessageAnswer::Busy {
            retry_after_seconds,
        }) => PostAnswer::Failed(Unposted::Busy {
            retry_after_seconds: *retry_after_seconds,
        }),
        Ok(MessageAnswer::NotAnswering) => PostAnswer::Failed(Unposted::NotAnswering),
        Err(_) => PostAnswer::Failed(Unposted::NotAnswering),
    }
}
