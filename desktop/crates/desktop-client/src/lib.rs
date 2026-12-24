//! The desktop Client API boundary: reads, the two writes of talk (a signed message and a read mark), the post of a signed
//! decision, and the request to add this device. No device keys or signing.
mod about;
pub mod decision_log;
pub mod decisions;
pub mod devices;
mod error;
mod identity;
pub mod inbox;
mod origin;
mod printable;
mod refusal;
mod signed_in;
pub mod signin;
pub mod talk;
mod transport;

pub use about::{About, Compatibility, MAX_CAPABILITIES};
pub use error::{Error, Result};
pub use identity::{CLIENT_API, ClientIdentity, Platform};
pub use origin::NodeOrigin;
pub use printable::{printable, printable_text};
pub use signed_in::{MAX_TOKEN_BYTES, SignedInTransport, TOKEN_HEADER, Token};
pub use transport::{
    DevelopmentTransport, MAX_RESPONSE_BYTES, ReadResponse, ReadRoute, ReadTransport,
    WriteResponse, WriteRoute, WriteTransport,
};

use decision_log::DecisionLog;
use decisions::{DecisionAnswer, decision_answer};
use devices::{DeviceListing, RequestAnswer, request_answer};
use inbox::{FailedTeam, InboxSnapshot, Me, TeamSnapshot};
use printable::made_printable;
use talk::{
    Conversation, ConversationList, MessageAnswer, ReadMarkAnswer, TalkWith, message_answer,
    read_mark_answer, read_mark_body,
};

/// The capability under which a node gives requests their explanation (protocol.md, "Rich requests").
const RICH_REQUESTS: &str = "richRequests";

/// The capability under which a node takes messages to agents and tells the conversations the owner reads.
const AGENT_MESSAGES: &str = "agentMessages";

/// Admission belongs to the transport adapter; every inbox read checks discovery first.
pub struct ReadClient<T> {
    transport: T,
    identity: ClientIdentity,
}

impl<T: ReadTransport> ReadClient<T> {
    pub fn new(transport: T, identity: ClientIdentity) -> Self {
        Self {
            transport,
            identity,
        }
    }

    /// The transport the reads and writes go through.
    pub fn transport(&self) -> &T {
        &self.transport
    }

    /// The account the node answers `/api/me` for, with its orgs.
    pub fn me(&self) -> Result<Me> {
        Me::read(&accepted(self.get(&ReadRoute::Me)?)?)
    }

    pub fn about(&self) -> Result<Option<About>> {
        let response = self.get(&ReadRoute::About)?;
        if response.status == 404 {
            return Ok(None);
        }
        About::read(&accepted(response)?).map(Some)
    }

    /// An update requirement stops before /api/me or any team read, and discovery or /api/me failing fails the
    /// whole read. A team whose read fails is kept apart with its error, so the teams read are still shown. A request's
    /// explanation is kept only when the node lists `richRequests`, as the web draws it only then: a node that does not
    /// list it has none to give, and the request's `context` says what it says.
    pub fn inbox(&self) -> Result<InboxSnapshot> {
        let about = self.checked_about()?;
        let is_rich = about
            .as_ref()
            .is_some_and(|about| about.has_capability(RICH_REQUESTS));
        let me = Me::read(&accepted(self.get(&ReadRoute::Me)?)?)?;
        // Read before the teams: a decision the team takes in between is then queued here and gone from the view, and
        // never one that is neither, which would be offered to be made again.
        let decisions = self.decision_log();
        let reads: Vec<_> = me
            .orgs
            .iter()
            .flat_map(|org| {
                org.teams
                    .iter()
                    .map(move |team| (org.id.clone(), team.id.clone()))
            })
            .map(|(org, team)| {
                let read = self
                    .team(&ReadRoute::TeamView {
                        org: org.clone(),
                        team: team.clone(),
                    })
                    .map(|read| {
                        if is_rich {
                            read
                        } else {
                            read.without_explanations()
                        }
                    });
                (org, team, read)
            })
            .collect();
        let (read, failed): (Vec<_>, Vec<_>) =
            reads.into_iter().partition(|(_, _, read)| read.is_ok());
        let teams = read
            .into_iter()
            .filter_map(|(_, _, read)| read.ok())
            .collect();
        let failed_teams = failed
            .into_iter()
            .filter_map(|(org, team, read)| read.err().map(|error| FailedTeam { org, team, error }))
            .collect();
        InboxSnapshot::new(me, teams, failed_teams)
            .map(|snapshot| snapshot.with_decisions(decisions))
    }

    fn decision_log(&self) -> Result<DecisionLog> {
        serde_json::from_value(self.answer(&ReadRoute::Decisions)?)
            .map_err(|_| Error::InvalidResponse)
    }

    /// The agents the account may talk to, or `None` when the node does not list `agentMessages`: a node that has no
    /// talk is not a node with no agent to talk to.
    pub fn conversations(&self) -> Result<Option<ConversationList>> {
        if !self.offers_talk()? {
            return Ok(None);
        }
        let answer = self.answer(&ReadRoute::Conversations)?;
        ConversationList::read(answer).map(Some)
    }

    /// The account's conversation with one agent (`talk_with` is what the list gave), or `None` when the node does
    /// not list `agentMessages`. An answer for another conversation than the one asked for is refused.
    pub fn conversation(
        &self,
        org: &str,
        team: &str,
        talk_with: &TalkWith,
    ) -> Result<Option<Conversation>> {
        if !self.offers_talk()? {
            return Ok(None);
        }
        let route = ReadRoute::Conversation {
            org: org.to_owned(),
            team: team.to_owned(),
            target: talk_with.clone(),
        };
        let answer = self.answer(&route)?;
        Conversation::read(answer, org, team, talk_with).map(Some)
    }

    /// The account's devices by org: the keys the node lists, which is what pairing decides "added" on.
    pub fn devices(&self) -> Result<DeviceListing> {
        DeviceListing::read(self.answer(&ReadRoute::Devices)?)
    }

    fn offers_talk(&self) -> Result<bool> {
        Ok(self
            .checked_about()?
            .is_some_and(|about| about.has_capability(AGENT_MESSAGES)))
    }

    /// Discovery first, for every read that follows it: an app or node that needs an update stops here.
    fn checked_about(&self) -> Result<Option<About>> {
        let about = self.about()?;
        if let Some(about) = &about {
            about.check(&self.identity).require_compatible()?;
        }
        Ok(about)
    }

    /// An answer of the node as JSON with every string in it made printable.
    fn answer(&self, route: &ReadRoute) -> Result<serde_json::Value> {
        let bytes = accepted(self.get(route)?)?;
        let value = serde_json::from_slice(&bytes).map_err(|_| Error::InvalidResponse)?;
        Ok(made_printable(value))
    }

    fn team(&self, route: &ReadRoute) -> Result<TeamSnapshot> {
        let bytes = accepted(self.get(route)?)?;
        let team: TeamSnapshot = serde_json::from_value(made_printable(
            serde_json::from_slice(&bytes).map_err(|_| Error::InvalidResponse)?,
        ))
        .map_err(|_| Error::InvalidResponse)?;
        team.check(route)?;
        Ok(team)
    }

    fn get(&self, route: &ReadRoute) -> Result<ReadResponse> {
        route.path()?;
        let response = self.transport.get(route, &self.identity)?;
        if response.body.len() > MAX_RESPONSE_BYTES {
            return Err(Error::ResponseTooLarge);
        }
        Ok(response)
    }
}

fn accepted(response: ReadResponse) -> Result<Vec<u8>> {
    match response.status {
        200 => Ok(response.body),
        300..=399 => Err(Error::Redirect),
        401 => Err(Error::SignInNotTaken),
        403 => Err(Error::NotAdmitted),
        status => Err(Error::Rejected(status)),
    }
}

/// The two writes of talk. They go to the home node with the sign-in the reads carry, and each answer is one of the
/// cases of its type: what the app does next is chosen from them, never from a status.
impl<T: ReadTransport + WriteTransport> ReadClient<T> {
    /// Posts the signed message `body` (`SignedMessageInput` as JSON), byte for byte, to the team's messages. A 401 is
    /// told apart by the `code` the node gives it (`signInAgain`; `deviceNotListed` and `signatureDoesNotMatch` are
    /// the device), and when it has none by a read of `/api/me` with the same sign-in: it reads, so the node does not
    /// take the message as signed by a device of the account (`DeviceNotAccepted`); it does not, so the sign-in is
    /// gone. A transport that fails is an answer that did not come (`NotAnswering`), and so is a read that cannot say.
    pub fn post_message(&self, org: &str, team: &str, body: &[u8]) -> Result<MessageAnswer> {
        let route = WriteRoute::Message {
            org: org.to_owned(),
            team: team.to_owned(),
        };
        let response = match self.post(&route, body) {
            Ok(response) => response,
            Err(Error::Transport) => return Ok(MessageAnswer::NotAnswering),
            Err(Error::Redirect) => return Ok(MessageAnswer::SignInGone),
            Err(error) => return Err(error),
        };
        Ok(message_answer(
            response.status,
            &response.body,
            response.retry_after.as_deref(),
            || self.is_signed_in(),
        ))
    }

    /// Whether a read with the same sign-in is taken, or `None` when it cannot say: what tells a 401 with no code apart.
    fn is_signed_in(&self) -> Option<bool> {
        match self.me() {
            Ok(_) => Some(true),
            Err(Error::SignInNotTaken | Error::Redirect) => Some(false),
            Err(_) => None,
        }
    }

    /// Posts the signed decision `body` (`SignedDecisionInput` as JSON), byte for byte, to the team's envelopes. A transport
    /// that fails is an answer that did not come (`NotAnswering`): the node may have kept the decision.
    pub fn post_decision(&self, org: &str, team: &str, body: &[u8]) -> Result<DecisionAnswer> {
        let route = WriteRoute::Decision {
            org: org.to_owned(),
            team: team.to_owned(),
        };
        match self.post(&route, body) {
            Ok(response) => Ok(decision_answer(response.status, &response.body, || {
                self.is_signed_in()
            })),
            Err(Error::Transport) => Ok(DecisionAnswer::NotAnswering),
            Err(Error::Redirect) => Ok(DecisionAnswer::SignInGone),
            Err(error) => Err(error),
        }
    }

    /// Tells the node that the conversation was shown through the entry `through` (an entry of the conversation the
    /// screen drew). The node moves the mark forward only.
    pub fn mark_read(
        &self,
        org: &str,
        team: &str,
        talk_with: &TalkWith,
        through: &str,
    ) -> Result<ReadMarkAnswer> {
        let route = WriteRoute::ReadMark {
            org: org.to_owned(),
            team: team.to_owned(),
            target: talk_with.clone(),
        };
        let body = read_mark_body(through)?;
        match self.post(&route, &body) {
            Ok(response) => Ok(read_mark_answer(response.status, &response.body)),
            Err(Error::Transport) => Ok(ReadMarkAnswer::Failed),
            Err(Error::Redirect) => Ok(ReadMarkAnswer::SignInGone),
            Err(error) => Err(error),
        }
    }

    /// Posts the request `body` (`DeviceRequestInput` as JSON) to add this device. A transport that fails is an answer
    /// that did not come (`NotAnswering`); a redirect is the sign-in gone.
    pub fn post_device_request(&self, body: &[u8]) -> Result<RequestAnswer> {
        match self.post(&WriteRoute::DeviceRequest, body) {
            Ok(response) => Ok(request_answer(response.status, &response.body)),
            Err(Error::Transport) => Ok(RequestAnswer::NotAnswering),
            Err(Error::Redirect) => Ok(RequestAnswer::SignInGone),
            Err(error) => Err(error),
        }
    }

    fn post(&self, route: &WriteRoute, body: &[u8]) -> Result<WriteResponse> {
        route.path()?;
        let response = self.transport.post(route, body, &self.identity)?;
        if response.body.len() > MAX_RESPONSE_BYTES {
            return Err(Error::ResponseTooLarge);
        }
        Ok(response)
    }
}
