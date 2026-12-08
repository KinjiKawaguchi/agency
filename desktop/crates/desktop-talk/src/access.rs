use desktop_client::{
    Error, Result,
    talk::{Agent, ConversationList, TalkWith},
};
use desktop_inbox::{AccountKey, Failure, ReadStatus};
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

/// Which read of which `Talk` the list shown is: a count that a read mark answered says what the node held when the mark
/// was sent, and a list read after that is newer than it. Each `Talk` has an identity of its own that no other has in this
/// process (a switch of account starts one), so a count that was sent for one account's list is never put into another's.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ListVersion {
    talk: u64,
    read: u64,
}

/// The identity of the next `Talk`.
static NEXT_TALK: AtomicU64 = AtomicU64::new(1);

/// An opaque completion handle. Keep it with the read of the captured account's transport.
#[derive(Clone, Debug)]
pub struct Refresh(Arc<()>);

/// Where a conversation is: an agent of a team, as the list names it.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Place {
    pub org: String,
    pub team: String,
    pub talk_with: TalkWith,
}

impl Place {
    pub fn of(agent: &Agent) -> Self {
        Self {
            org: agent.org.clone(),
            team: agent.team.clone(),
            talk_with: agent.talk_with.clone(),
        }
    }

    fn is_of(&self, agent: &Agent) -> bool {
        self.org == agent.org && self.team == agent.team && self.talk_with == agent.talk_with
    }
}

/// Whether the account has conversations with agents to show. A guest is never asked: the shell starts no read for one.
#[derive(Clone, Copy, Debug)]
pub enum Access<'a> {
    /// Not read yet: not known, which is not "no".
    Loading,
    /// The node does not list `agentMessages`, answers 404, or refuses the account (403): nothing is shown, not even
    /// that talk exists, and an earlier list is not kept. Talk is the owner's alone, so a refusal says the account has
    /// none, and no sign-in mends it. A sign-in the node does not take (401) is not this: it is `Unknown` while there
    /// is no list (the app starts the sign-in again, and talk is asked again after it), and the earlier list is kept.
    None,
    /// The read failed and there is no earlier answer: a node that is down does not take the page from the owner.
    Unknown(Failure),
    /// The list that was read: a screen draws the agents from it and from nothing else.
    Available(&'a ConversationList),
}

/// The failures that say the account has no talk: 404, and a refusal of the account. A sign-in the node did not take
/// (401) is not one.
fn is_none_for_the_account(error: Error) -> bool {
    matches!(error, Error::Rejected(404) | Error::NotAdmitted)
}

/// What a complete read said: the node has talk or it has none.
#[derive(Clone, Debug)]
enum Answer {
    NotOffered,
    Offered(ConversationList),
}

#[derive(Clone, Debug)]
pub struct Talk {
    account: AccountKey,
    answer: Option<Arc<Answer>>,
    status: ReadStatus,
    pending: Option<Refresh>,
    id: u64,
    list_version: u64,
}

impl Talk {
    pub fn new(account: AccountKey) -> Self {
        Self {
            account,
            answer: None,
            status: ReadStatus::NotStarted,
            pending: None,
            id: NEXT_TALK.fetch_add(1, Ordering::Relaxed),
            list_version: 0,
        }
    }

    /// Also call this when admission changes, even if the account key is unchanged.
    pub fn switch_account(&self, account: AccountKey) -> Self {
        Self::new(account)
    }

    pub fn account(&self) -> &AccountKey {
        &self.account
    }

    pub fn status(&self) -> ReadStatus {
        self.status
    }

    /// A refresh keeps the last complete answer and supersedes every earlier attempt.
    pub fn begin_refresh(&self) -> (Self, Refresh) {
        let refresh = Refresh(Arc::new(()));
        (
            Self {
                status: ReadStatus::Loading,
                pending: Some(refresh.clone()),
                ..self.clone()
            },
            refresh,
        )
    }

    /// `None` from the client is a node that has no talk. Only the current attempt completes, and only once.
    pub fn finish_refresh(
        &self,
        refresh: &Refresh,
        result: Result<Option<ConversationList>>,
    ) -> Self {
        let is_current = self
            .pending
            .as_ref()
            .is_some_and(|pending| Arc::ptr_eq(&pending.0, &refresh.0));
        if !is_current {
            return self.clone();
        }
        match result {
            Ok(read) => Self {
                answer: Some(Arc::new(match read {
                    Some(list) => Answer::Offered(list),
                    None => Answer::NotOffered,
                })),
                status: ReadStatus::Ready,
                pending: None,
                list_version: self.list_version + 1,
                ..self.clone()
            },
            Err(error) => Self {
                // A refusal of the account (403) or a node without the route (404) says there is no talk for it: the
                // list read before is gone, not hidden, so that a later read that fails otherwise cannot bring it back.
                answer: if is_none_for_the_account(error) {
                    Some(Arc::new(Answer::NotOffered))
                } else {
                    self.answer.clone()
                },
                status: ReadStatus::Failed(error),
                pending: None,
                ..self.clone()
            },
        }
    }

    /// What the account has to show. A node that answers 404, refuses the account (403) or does not list the capability
    /// has no talk for the account (talk is the owner's alone: a guest is refused). A read that failed any other way
    /// after an earlier answer keeps that answer, with the status saying so; that includes a sign-in the node did not
    /// take (401), which the page that read it tells the app to mend.
    pub fn access(&self) -> Access<'_> {
        if matches!(self.status, ReadStatus::Failed(error) if is_none_for_the_account(error)) {
            return Access::None;
        }
        match (self.answer.as_deref(), self.status) {
            (Some(Answer::NotOffered), _) => Access::None,
            (Some(Answer::Offered(list)), _) => Access::Available(list),
            (None, ReadStatus::Failed(error)) => Access::Unknown(Failure::from(error)),
            (None, _) => Access::Loading,
        }
    }

    /// The read of the list that the screen shows now. Keep it with a read mark that is sent, for `with_unread`.
    pub fn list_version(&self) -> ListVersion {
        ListVersion {
            talk: self.id,
            read: self.list_version,
        }
    }

    /// The list with the node's count put in the row of one agent, and every other row as it was: the count a read
    /// mark answered, never a count of the app's own. `since` is the list's version when the mark was sent: if a list
    /// has been read since, the count is older than the list's own and is not put over it.
    pub fn with_unread(&self, place: &Place, unread: u32, since: ListVersion) -> Self {
        let Some(Answer::Offered(list)) = self.answer.as_deref() else {
            return self.clone();
        };
        if since != self.list_version() {
            return self.clone();
        }
        let agents = list
            .agents
            .iter()
            .map(|agent| {
                if place.is_of(agent) {
                    Agent {
                        unread: Some(unread),
                        ..agent.clone()
                    }
                } else {
                    agent.clone()
                }
            })
            .collect();
        Self {
            answer: Some(Arc::new(Answer::Offered(ConversationList {
                agents,
                ..list.clone()
            }))),
            ..self.clone()
        }
    }
}
