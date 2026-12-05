//! Read-only desktop Client API boundary. No device keys, signing or sign-in flow.
mod about;
mod error;
mod identity;
pub mod inbox;
mod origin;
mod printable;
mod signed_in;
mod transport;

pub use about::{About, Compatibility};
pub use error::{Error, Result};
pub use identity::{CLIENT_API, ClientIdentity, Platform};
pub use origin::NodeOrigin;
pub use printable::{printable, printable_text};
pub use signed_in::{MAX_TOKEN_BYTES, SignedInTransport, TOKEN_HEADER, Token};
pub use transport::{
    DevelopmentTransport, MAX_RESPONSE_BYTES, ReadResponse, ReadRoute, ReadTransport,
};

use inbox::{InboxSnapshot, Me, TeamSnapshot};
use printable::made_printable;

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

    pub fn about(&self) -> Result<Option<About>> {
        let response = self.get(&ReadRoute::About)?;
        if response.status == 404 {
            return Ok(None);
        }
        About::read(&accepted(response)?).map(Some)
    }

    /// An update requirement stops before /api/me or any team read.
    pub fn inbox(&self) -> Result<InboxSnapshot> {
        if let Some(about) = self.about()? {
            about.check(&self.identity).require_compatible()?;
        }
        let me = Me::read(&accepted(self.get(&ReadRoute::Me)?)?)?;
        let teams = me
            .orgs
            .iter()
            .flat_map(|org| {
                org.teams.iter().map(move |team| ReadRoute::TeamView {
                    org: org.id.clone(),
                    team: team.id.clone(),
                })
            })
            .map(|route| {
                let bytes = accepted(self.get(&route)?)?;
                let team: TeamSnapshot = serde_json::from_value(made_printable(
                    serde_json::from_slice(&bytes).map_err(|_| Error::InvalidResponse)?,
                ))
                .map_err(|_| Error::InvalidResponse)?;
                team.check(&route)?;
                Ok(team)
            })
            .collect::<Result<Vec<_>>>()?;
        InboxSnapshot::new(me, teams)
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
        401 | 403 => Err(Error::NotAdmitted),
        status => Err(Error::Rejected(status)),
    }
}
