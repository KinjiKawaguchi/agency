//! The ops through which an agent writes (agency#1167): `ask`, `reply`, `close` and `talkReply`. A runtime that does not
//! list the op is not run. The team's kept view is dropped afterwards, as after `decide`, so the request or the reply
//! shows at once.
//!
//! When the machine the runtime runs on stalls, the run is not answered in time (agency#1502), and that run may have
//! taken the write all the same, so a second `ask` could file the request twice. A write that was not answered is
//! therefore never run again blind: after a short wait the node looks at what the runtime has (the team's view for a
//! request, a reply in its thread or a close; the conversation for a reply to a message), and only when the write is
//! not there does it run it once more. What it finds is the answer when the write was taken after all. When the second
//! run is not answered either, the agent is told plainly that the machine is busy and whether the write was taken, or
//! that the node could not tell.
use super::{call_within, request, stalled, view_run, CommandRuntime, StallPolicy};
use agency_core::config::HostedTeam;
use agency_core::ports::not_offered;
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::conversation::{ConversationEntryKind, ConversationFeed, MAX_FEED_LIMIT};
use agency_proto::runtime::RuntimeError;
use agency_proto::{EnvelopeId, RuntimeCall};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};
use std::time::{Duration, Instant};

/// How many pages of the conversation are read to find a reply.
const MOST_FEED_PAGES: usize = 20;

/// A request or a reply may be stamped a moment before the node's own clock says the write began.
const SKEW: clock::Duration = clock::Duration::seconds(2);

/// What a write is, for finding it again in what the runtime has.
pub(super) enum Written {
    Ask {
        from: String,
        title: String,
        context: String,
    },
    Reply {
        request: String,
        from: String,
        text: String,
    },
    Close {
        request: String,
    },
    TalkReply {
        in_reply_to: EnvelopeId,
        text: String,
    },
}

impl Written {
    /// What the agent calls it, in the words of the message that says whether it was taken.
    fn noun(&self) -> &'static str {
        match self {
            Self::Ask { .. } => "request",
            Self::Reply { .. } | Self::TalkReply { .. } => "reply",
            Self::Close { .. } => "close",
        }
    }
}

/// What the runtime has of a write that was not answered.
enum Look {
    /// It was taken: what its answer would have been.
    Taken(Value),
    NotTaken,
    /// The runtime could not be asked, or does not say.
    Unknown,
}

fn seconds(duration: Duration) -> String {
    let seconds = duration.as_secs_f64();
    if seconds.fract() == 0.0 {
        format!("{seconds:.0}")
    } else {
        format!("{seconds}")
    }
}

impl CommandRuntime {
    pub(super) async fn agent_write<T: DeserializeOwned>(
        &self,
        team: &HostedTeam,
        op: &str,
        call_with: RuntimeCall,
        written: Option<Written>,
    ) -> Result<T, RuntimeError> {
        let started = Instant::now();
        let result = async {
            if !self.inner.described(team).await?.supports(op) {
                return Err(not_offered(op));
            }
            let began = OffsetDateTime::now_utc();
            let policy = self.inner.stall;
            let first = call_within::<T>(
                &team.runtime,
                &request(team, call_with.clone()),
                policy.first,
            )
            .await;
            match (first, written) {
                (Err(error), Some(written)) if error.is_stall() => {
                    self.after_stall(team, call_with, &written, began, policy)
                        .await
                }
                (other, _) => other,
            }
        }
        .await;
        self.inner
            .views
            .invalidate_and_refresh(team, view_run(&self.inner, team));
        self.inner.observe(team, &result);
        self.inner
            .record_call(&format!("runtime {op}"), started, &result);
        result
    }

    /// The first run was not answered: wait, look at what the runtime has, and run once more only when the write is not
    /// there.
    async fn after_stall<T: DeserializeOwned>(
        &self,
        team: &HostedTeam,
        call_with: RuntimeCall,
        written: &Written,
        began: OffsetDateTime,
        policy: StallPolicy,
    ) -> Result<T, RuntimeError> {
        tokio::time::sleep(policy.wait).await;
        match self.look(team, written, began, policy.look).await {
            Look::Taken(value) => return taken(value),
            Look::Unknown => return Err(unknown(written, &policy)),
            Look::NotTaken => {}
        }
        let again = call_within::<T>(&team.runtime, &request(team, call_with), policy.again).await;
        match again {
            Err(error) if error.is_stall() => {
                // It may have been taken after all, late.
                match self.look(team, written, began, policy.look).await {
                    Look::Taken(value) => taken(value),
                    Look::NotTaken => Err(not_taken(written, &policy)),
                    Look::Unknown => Err(unknown(written, &policy)),
                }
            }
            other => other,
        }
    }

    /// Whether the runtime has the write, read within `limit`.
    async fn look(
        &self,
        team: &HostedTeam,
        written: &Written,
        began: OffsetDateTime,
        limit: Duration,
    ) -> Look {
        let since = began - SKEW;
        let at_or_after = |at: &str| clock::parse(at).is_some_and(|at| at >= since);
        match written {
            Written::TalkReply { in_reply_to, text } => {
                self.look_in_conversation(team, in_reply_to, text, since, limit)
                    .await
            }
            _ => {
                let Ok(view) = self.inner.run_view_within(team, limit).await else {
                    return Look::Unknown;
                };
                match written {
                    Written::Ask {
                        from,
                        title,
                        context,
                    } => view
                        .requests
                        .iter()
                        .find(|one| {
                            &one.from == from
                                && &one.title == title
                                && &one.context == context
                                && at_or_after(one.created_at.as_str())
                        })
                        .map_or(Look::NotTaken, |one| Look::Taken(json!({ "id": one.id }))),
                    Written::Reply {
                        request,
                        from,
                        text,
                    } => {
                        let thread = view
                            .requests
                            .iter()
                            .find(|one| &one.id == request)
                            .and_then(|one| one.thread.as_ref());
                        let found = thread.is_some_and(|thread| {
                            thread.iter().any(|message| {
                                &message.from == from
                                    && &message.text == text
                                    && at_or_after(message.at.as_str())
                            })
                        });
                        if found {
                            Look::Taken(json!({}))
                        } else {
                            Look::NotTaken
                        }
                    }
                    Written::Close { request } => {
                        if view.requests.iter().any(|one| &one.id == request) {
                            Look::NotTaken
                        } else {
                            Look::Taken(json!({}))
                        }
                    }
                    Written::TalkReply { .. } => Look::Unknown,
                }
            }
        }
    }

    /// A reply to a message is in the conversation the runtime keeps: a `reply` of that text (or a `held` one) to it,
    /// written since the write began.
    async fn look_in_conversation(
        &self,
        team: &HostedTeam,
        in_reply_to: &EnvelopeId,
        text: &str,
        since: OffsetDateTime,
        limit: Duration,
    ) -> Look {
        if self.takes_messages(team).await.is_err() {
            return Look::Unknown;
        }
        let mut after: Option<String> = None;
        for _ in 0..MOST_FEED_PAGES {
            let asked = request(
                team,
                RuntimeCall::conversation(after.clone(), MAX_FEED_LIMIT, 0),
            );
            let Ok(feed) = call_within::<ConversationFeed>(&team.runtime, &asked, limit).await
            else {
                return Look::Unknown;
            };
            if feed.check(&team.org, &team.team, MAX_FEED_LIMIT).is_err() {
                return Look::Unknown;
            }
            for entry in &feed.entries {
                let is_late = clock::parse(entry.at.as_str()).is_some_and(|at| at >= since);
                if !is_late || !entry.in_reply_to.contains(in_reply_to) {
                    continue;
                }
                match entry.kind {
                    ConversationEntryKind::Reply if entry.text.as_deref() == Some(text) => {
                        return Look::Taken(json!({}));
                    }
                    ConversationEntryKind::Held => return Look::Taken(json!({ "held": true })),
                    _ => {}
                }
            }
            if !feed.truncated {
                return Look::NotTaken;
            }
            after = Some(feed.cursor);
        }
        Look::Unknown
    }
}

/// What the answer of a write is, made of what the runtime has.
fn taken<T: DeserializeOwned>(value: Value) -> Result<T, RuntimeError> {
    serde_json::from_value(value).map_err(|_| RuntimeError {
        status: 503,
        message: "the team runtime took the write, and the node could not read what it had".into(),
    })
}

/// Both runs were not answered, and the write is not in what the runtime has.
fn not_taken(written: &Written, policy: &StallPolicy) -> RuntimeError {
    let mut error = stalled(policy.first);
    error.message = format!(
        "{}, nor again within {} seconds after a wait of {} seconds: the machine the team runs on is busy, and the {} was not taken; ask again in a minute",
        error.message,
        seconds(policy.again),
        seconds(policy.wait),
        written.noun()
    );
    error
}

/// The runtime did not answer, and what it has could not be read: the write may have been taken.
fn unknown(written: &Written, policy: &StallPolicy) -> RuntimeError {
    let mut error = stalled(policy.first);
    error.message = format!(
        "{}, and then could not say whether it took the {}: the machine the team runs on is busy; look at what the team has before you do it again, so that it is not done twice",
        error.message,
        written.noun()
    );
    error
}
