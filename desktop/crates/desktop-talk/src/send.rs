use crate::{Draft, SentMessage};
use agency_proto::message::MAX_AGE_SECONDS;

/// What became of the signature the person was asked for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Unsigned {
    /// The app holds no key a provider qualified for talk: nothing can be signed here.
    NoQualifiedKey,
    /// The person did not give their presence to the provider.
    Declined,
    /// The provider failed for another reason.
    ProviderFailed,
}

/// Why the node did not take a signed message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Unposted {
    /// The sign-in is gone: the sign-in is mended first. The message was not taken and may be sent again after it.
    SignInGone,
    /// The node does not take the message as signed by one of the account's devices (a device that was removed from
    /// the account, or a key it does not list): a new sign-in does not mend it, and the same message is not sent again.
    DeviceNotAccepted,
    /// The node does not take this account's messages (403).
    NotAccount,
    /// The node refused the message, with its reason (409): the message is dead, whatever its id.
    Refused(Option<String>),
    /// The node is full, or asks to wait (503, 429): later, with the same message. `retry_after_seconds` is the wait the
    /// node asked for, when it gave one.
    Busy { retry_after_seconds: Option<u32> },
    /// The node did not answer, or answered with a server error: the same message may have been kept.
    NotAnswering,
    /// The message is over an hour old, so no node takes it.
    Expired,
}

/// What the node said of a message it took. Both are "taken", neither is "delivered to the agent": a team may still
/// refuse it later (its custody setting, its runtime), which shows in the conversation as the message's state.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Taken {
    Queued,
    Delivered,
}

/// What the node answered to the post of a message.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PostAnswer {
    Taken(Taken),
    Failed(Unposted),
}

/// Why a send ended without the node having taken it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Failure {
    Unsigned(Unsigned),
    Unposted(Unposted),
}

/// What the caller does next: the state never does it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Effect {
    Nothing,
    /// Ask the provider for one signature of this message: the id and the time were made for this send alone.
    Ask {
        id: String,
        at: String,
    },
    /// Post the signed message `body`: the very bytes that were signed, as before if it was posted before. A node
    /// takes a copy as the same message only when it is the same bytes; one signed again under the old id is a
    /// conflict.
    Post {
        id: String,
        body: Vec<u8>,
    },
}

/// One send, from the person's press to the node's answer. The provider is asked once, for the `Ask` that `begin`
/// gives; every later post of the same message is `Post` and asks nobody. A new send is a new id, a new time and a new
/// ask. Nothing here signs, posts or reads a clock: a caller does what each `Effect` says and tells the state what
/// came of it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Sending {
    /// Nothing under way. `spent` is the id of the send before: a caller that hands the same id twice in a row is
    /// refused. Ids are 16 random bytes made for each send, which is what keeps the older ones from coming back.
    Idle {
        spent: Option<String>,
    },
    Signing {
        id: String,
        at: String,
        draft: Draft,
    },
    Posting {
        id: String,
        at: String,
        draft: Draft,
        body: Vec<u8>,
    },
    Taken {
        id: String,
        how: Taken,
    },
    Failed {
        id: String,
        at: String,
        draft: Draft,
        /// The signed message, once there is one: kept for every post of it.
        body: Option<Vec<u8>>,
        why: Failure,
    },
}

impl Default for Sending {
    fn default() -> Self {
        Self::Idle { spent: None }
    }
}

impl Sending {
    pub fn new() -> Self {
        Self::default()
    }

    /// Why the send ended without the node having taken the message, while it stands so.
    pub fn failure(&self) -> Option<&Failure> {
        match self {
            Self::Failed { why, .. } => Some(why),
            _ => None,
        }
    }

    /// The provider is being asked for the signature.
    pub fn is_signing(&self) -> bool {
        matches!(self, Self::Signing { .. })
    }

    /// The signed message is on its way to the node, and its answer has not come.
    pub fn is_posting(&self) -> bool {
        matches!(self, Self::Posting { .. })
    }

    /// The message that is on its way to the node, as it will stand once the node takes it.
    pub fn on_its_way(&self) -> Option<SentMessage> {
        let Self::Posting { id, at, draft, .. } = self else {
            return None;
        };
        Some(SentMessage {
            id: id.clone(),
            at: at.clone(),
            text: draft.text().to_owned(),
        })
    }

    /// Starts a send of `draft` under a new `id` made for it and the time `at` it was written. Nothing starts while
    /// another send is under way, and an `id` the last send had is not a new one.
    pub fn begin(&self, draft: Draft, id: String, at: String) -> (Self, Effect) {
        let Self::Idle { spent } = self else {
            return (self.clone(), Effect::Nothing);
        };
        if spent.as_deref() == Some(id.as_str()) {
            return (self.clone(), Effect::Nothing);
        }
        let effect = Effect::Ask {
            id: id.clone(),
            at: at.clone(),
        };
        (Self::Signing { id, at, draft }, effect)
    }

    /// The provider gave a signature that verifies, and `body` is the signed message made from it: kept, and every
    /// post of this send is these bytes. `age_seconds` is how long ago `at` was: a signature that comes back past the
    /// hour is of a message no node takes, so nothing is posted and the person writes again.
    pub fn signed(&self, body: Vec<u8>, age_seconds: i64) -> (Self, Effect) {
        let Self::Signing { id, at, draft } = self else {
            return (self.clone(), Effect::Nothing);
        };
        if age_seconds > MAX_AGE_SECONDS {
            let next = Self::Failed {
                id: id.clone(),
                at: at.clone(),
                draft: draft.clone(),
                body: Some(body),
                why: Failure::Unposted(Unposted::Expired),
            };
            return (next, Effect::Nothing);
        }
        let effect = Effect::Post {
            id: id.clone(),
            body: body.clone(),
        };
        let next = Self::Posting {
            id: id.clone(),
            at: at.clone(),
            draft: draft.clone(),
            body,
        };
        (next, effect)
    }

    /// The provider gave no signature.
    pub fn unsigned(&self, why: Unsigned) -> Self {
        let Self::Signing { id, at, draft } = self else {
            return self.clone();
        };
        Self::Failed {
            id: id.clone(),
            at: at.clone(),
            draft: draft.clone(),
            body: None,
            why: Failure::Unsigned(why),
        }
    }

    /// The node answered the post.
    pub fn posted(&self, answer: PostAnswer) -> Self {
        let Self::Posting {
            id,
            at,
            draft,
            body,
        } = self
        else {
            return self.clone();
        };
        match answer {
            PostAnswer::Taken(how) => Self::Taken {
                id: id.clone(),
                how,
            },
            PostAnswer::Failed(why) => Self::Failed {
                id: id.clone(),
                at: at.clone(),
                draft: draft.clone(),
                body: Some(body.clone()),
                why: Failure::Unposted(why),
            },
        }
    }

    /// Whether the message may be posted again as it was signed: the node was busy or did not answer, so it may not have
    /// it. The one place that says so; a button offers a new post only when it is true.
    pub fn can_retry(&self) -> bool {
        matches!(
            self,
            Self::Failed {
                body: Some(_),
                why: Failure::Unposted(Unposted::Busy { .. } | Unposted::NotAnswering),
                ..
            }
        )
    }

    /// The person asks for the same message to be posted again: only after the node was busy or did not answer, with the
    /// same id and the same signed bytes, and not once it is over an hour old (`age_seconds` is how long ago `at` was).
    pub fn retry(&self, age_seconds: i64) -> (Self, Effect) {
        let Self::Failed {
            id,
            at,
            draft,
            body: Some(body),
            ..
        } = self
        else {
            return (self.clone(), Effect::Nothing);
        };
        if !self.can_retry() {
            return (self.clone(), Effect::Nothing);
        }
        if age_seconds > MAX_AGE_SECONDS {
            let next = Self::Failed {
                id: id.clone(),
                at: at.clone(),
                draft: draft.clone(),
                body: Some(body.clone()),
                why: Failure::Unposted(Unposted::Expired),
            };
            return (next, Effect::Nothing);
        }
        let next = Self::Posting {
            id: id.clone(),
            at: at.clone(),
            draft: draft.clone(),
            body: body.clone(),
        };
        let effect = Effect::Post {
            id: id.clone(),
            body: body.clone(),
        };
        (next, effect)
    }

    /// The person writes again: the words go back to the composer and the send is over, its id spent. Nothing is
    /// given back while a send is under way or was taken.
    pub fn write_again(&self) -> (Self, Option<Draft>) {
        let Self::Failed { id, draft, .. } = self else {
            return (self.clone(), None);
        };
        (
            Self::Idle {
                spent: Some(id.clone()),
            },
            Some(draft.clone()),
        )
    }

    /// A taken message is over for the composer: the next send starts from nothing, with its id spent.
    pub fn finished(&self) -> Self {
        let Self::Taken { id, .. } = self else {
            return self.clone();
        };
        Self::Idle {
            spent: Some(id.clone()),
        }
    }
}
