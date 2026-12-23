use crate::{CLIENT_API, ClientIdentity, Error, Result, talk::TalkWith};
use reqwest::{
    blocking::{Client, RequestBuilder},
    redirect::Policy,
};
use std::{io::Read, time::Duration};
use url::Url;

#[cfg(test)]
#[path = "../tests/support/server.rs"]
mod server;

pub const MAX_RESPONSE_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ReadRoute {
    About,
    Me,
    TeamView {
        org: String,
        team: String,
    },
    /// The agents the account may talk to.
    Conversations,
    /// The account's conversation with one agent.
    Conversation {
        org: String,
        team: String,
        target: TalkWith,
    },
    /// The account's devices.
    Devices,
    /// The account's recent decisions.
    Decisions,
}

impl ReadRoute {
    pub fn path(&self) -> Result<String> {
        match self {
            Self::About => Ok("/api/about".into()),
            Self::Me => Ok("/api/me".into()),
            Self::TeamView { org, team } => {
                path_id(org)?;
                path_id(team)?;
                Ok(format!("/api/orgs/{org}/teams/{team}/view"))
            }
            Self::Conversations => Ok("/api/conversations".into()),
            Self::Devices => Ok("/api/devices".into()),
            // The most the node gives: a decision that is still queued may not be among the newest few.
            Self::Decisions => Ok("/api/decisions?limit=200".into()),
            Self::Conversation { org, team, target } => {
                path_id(org)?;
                path_id(team)?;
                Ok(format!(
                    "/api/orgs/{org}/teams/{team}/conversations/{}",
                    target.as_str()
                ))
            }
        }
    }
}

pub(crate) fn path_id(value: &str) -> Result<()> {
    if !(1..=40).contains(&value.len())
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
        || value.starts_with('-')
    {
        return Err(Error::InvalidPath);
    }
    Ok(())
}

pub struct ReadResponse {
    pub status: u16,
    pub body: Vec<u8>,
}

/// The writes: a signed decision, a signed message to an agent, the read mark of a conversation, and a request to add a device.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WriteRoute {
    /// Where a team takes the signed decisions of its people.
    Decision { org: String, team: String },
    /// Where a team takes the signed messages to its agents.
    Message { org: String, team: String },
    /// The newest entry of a conversation that has been on the screen.
    ReadMark {
        org: String,
        team: String,
        target: TalkWith,
    },
    /// A request that this device be added to the account.
    DeviceRequest,
}

impl WriteRoute {
    pub fn path(&self) -> Result<String> {
        match self {
            Self::Decision { org, team } => {
                path_id(org)?;
                path_id(team)?;
                Ok(format!("/api/orgs/{org}/teams/{team}/envelopes"))
            }
            Self::Message { org, team } => {
                path_id(org)?;
                path_id(team)?;
                Ok(format!("/api/orgs/{org}/teams/{team}/messages"))
            }
            Self::ReadMark { org, team, target } => {
                path_id(org)?;
                path_id(team)?;
                Ok(format!(
                    "/api/orgs/{org}/teams/{team}/conversations/{}/read",
                    target.as_str()
                ))
            }
            Self::DeviceRequest => Ok("/api/devices/requests".into()),
        }
    }
}

/// What the node answered to a write: its status and body, and the `Retry-After` it gave as it was written.
pub struct WriteResponse {
    pub status: u16,
    pub body: Vec<u8>,
    pub retry_after: Option<String>,
}

/// Posts a JSON body to the node a read transport reads, with the same admission. A body is sent as it is given,
/// byte for byte: the node takes a copy of a signed message as the same one only when it is the same bytes.
pub trait WriteTransport: Send + Sync {
    fn post(
        &self,
        route: &WriteRoute,
        body: &[u8],
        identity: &ClientIdentity,
    ) -> Result<WriteResponse>;
}

/// A signed-in adapter can replace development admission without changing inbox reads.
pub trait ReadTransport: Send + Sync {
    fn get(&self, route: &ReadRoute, identity: &ClientIdentity) -> Result<ReadResponse>;
}

/// For disposable local nodes only. It never reads credentials or starts sign-in.
pub struct DevelopmentTransport {
    origin: Url,
    client: Client,
    timeout: Duration,
}

impl DevelopmentTransport {
    pub fn new(address: &str) -> Result<Self> {
        Self::with_timeout(address, Duration::from_secs(10))
    }

    fn with_timeout(address: &str, timeout: Duration) -> Result<Self> {
        let origin = development_origin(address)?;
        let client = Client::builder()
            .redirect(Policy::none())
            .no_proxy()
            .timeout(timeout)
            .connect_timeout(timeout)
            .build()
            .map_err(|_| Error::Transport)?;
        Ok(Self {
            origin,
            client,
            timeout,
        })
    }
}

fn development_origin(input: &str) -> Result<Url> {
    let authority = input.strip_prefix("http://").ok_or(Error::InvalidAddress)?;
    let authority = authority.strip_suffix('/').unwrap_or(authority);
    let port = authority
        .strip_prefix("127.0.0.1:")
        .or_else(|| authority.strip_prefix("[::1]:"))
        .ok_or(Error::InvalidAddress)?;
    if port.len() != 4
        || !port.bytes().all(|byte| byte.is_ascii_digit())
        || !port
            .parse::<u16>()
            .is_ok_and(|port| (4700..=4799).contains(&port))
    {
        return Err(Error::InvalidAddress);
    }
    Url::parse(input).map_err(|_| Error::InvalidAddress)
}

#[cfg(feature = "capture-fixtures")]
impl DevelopmentTransport {
    /// Posts one signed decision to the team's envelopes, for the capture build only: the disposable node answers
    /// it, and what it answers is the status and body, as for a read.
    pub fn post_envelope(
        &self,
        org: &str,
        team: &str,
        body: Vec<u8>,
        identity: &ClientIdentity,
    ) -> Result<ReadResponse> {
        path_id(org)?;
        path_id(team)?;
        let url = self
            .origin
            .join(&format!("/api/orgs/{org}/teams/{team}/envelopes"))
            .map_err(|_| Error::InvalidPath)?;
        let request = self
            .client
            .post(url)
            .header("Content-Type", "application/json")
            .body(body);
        read(request, self.timeout, identity)
    }
}

impl WriteTransport for DevelopmentTransport {
    fn post(
        &self,
        route: &WriteRoute,
        body: &[u8],
        identity: &ClientIdentity,
    ) -> Result<WriteResponse> {
        let url = self
            .origin
            .join(&route.path()?)
            .map_err(|_| Error::InvalidPath)?;
        write(self.client.post(url), body, self.timeout, identity)
    }
}

impl ReadTransport for DevelopmentTransport {
    fn get(&self, route: &ReadRoute, identity: &ClientIdentity) -> Result<ReadResponse> {
        let url = self
            .origin
            .join(&route.path()?)
            .map_err(|_| Error::InvalidPath)?;
        read(self.client.get(url), self.timeout, identity)
    }
}

/// Sends one Client API read with both identity headers and a whole-response deadline. A redirect is an error,
/// never followed, and an answer over `MAX_RESPONSE_BYTES` is refused.
pub(crate) fn read(
    request: RequestBuilder,
    deadline: Duration,
    identity: &ClientIdentity,
) -> Result<ReadResponse> {
    let (response, _) = exchange(request, deadline, identity)?;
    Ok(response)
}

/// Sends one Client API write: a JSON body, as it is given, with the identity headers, under the same deadline, the
/// same refusal of a redirect and the same limit on the answer as a read.
pub(crate) fn write(
    request: RequestBuilder,
    body: &[u8],
    deadline: Duration,
    identity: &ClientIdentity,
) -> Result<WriteResponse> {
    let request = request
        .header("Content-Type", "application/json")
        .body(body.to_vec());
    let (response, retry_after) = exchange(request, deadline, identity)?;
    Ok(WriteResponse {
        status: response.status,
        body: response.body,
        retry_after,
    })
}

fn exchange(
    request: RequestBuilder,
    deadline: Duration,
    identity: &ClientIdentity,
) -> Result<(ReadResponse, Option<String>)> {
    let response = request
        .timeout(deadline)
        .header("Accept", "application/json")
        .header("x-agency-client", identity.header())
        .header("x-agency-client-api", CLIENT_API.to_string())
        .send()
        .map_err(|_| Error::Transport)?;
    if response.status().is_redirection() {
        return Err(Error::Redirect);
    }
    let status = response.status().as_u16();
    let retry_after = response
        .headers()
        .get("retry-after")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let mut body = Vec::new();
    response
        .take(MAX_RESPONSE_BYTES as u64 + 1)
        .read_to_end(&mut body)
        .map_err(|_| Error::Transport)?;
    if body.len() > MAX_RESPONSE_BYTES {
        return Err(Error::ResponseTooLarge);
    }
    Ok((ReadResponse { status, body }, retry_after))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn development_addresses_are_literal_loopback_and_only_the_test_ports() {
        for good in ["http://127.0.0.1:4700", "http://[::1]:4799/"] {
            assert!(development_origin(good).is_ok());
        }
        for bad in [
            "http://127.0.0.1:4400",
            "http://127.0.0.1:4800",
            "http://127.0.0.1:04711",
            "http://127.0.0.1",
            "http://localhost:4711",
            "http://127.1:4711",
            "http://2130706433:4711",
            "http://127.0.0.1.example:4711",
            "http://user@127.0.0.1:4711",
            "http://127.0.0.1:4711/api",
            "http://127.0.0.1:4711/a/..",
            "http://127.0.0.1:4711?q=1",
            "http://127.0.0.1:4711#token",
            "http://127.0.0.1:4711\n",
            "https://127.0.0.1:4711",
            "http://node.example:4711",
            "http://127.0.0.1:4711\\@example",
        ] {
            assert_eq!(development_origin(bad), Err(Error::InvalidAddress), "{bad}");
        }
    }

    #[test]
    fn route_ids_cannot_change_the_origin_or_path() {
        for bad in ["", "..", "a/b", "%2f", "A", "a_b", "-acme", &"a".repeat(41)] {
            assert_eq!(
                ReadRoute::TeamView {
                    org: bad.into(),
                    team: "app".into()
                }
                .path(),
                Err(Error::InvalidPath)
            );
        }
        assert_eq!(
            ReadRoute::TeamView {
                org: "acme-1".into(),
                team: "app".into()
            }
            .path()
            .unwrap(),
            "/api/orgs/acme-1/teams/app/view"
        );
    }

    #[cfg(feature = "capture-fixtures")]
    #[test]
    fn a_decision_is_posted_to_the_teams_envelopes_with_the_identity_and_its_answer_comes_back() {
        let node = server::Server::start(|_| server::response(403, b"{\"error\":\"refused\"}"));
        let transport = DevelopmentTransport::new(&node.address).unwrap();
        let identity = ClientIdentity::current("0.1.0", None).unwrap();
        let answer = transport
            .post_envelope("acme", "app", b"{\"envelope\":{}}".to_vec(), &identity)
            .unwrap();
        assert_eq!(answer.status, 403);
        let requests = node.finish();
        let [request] = requests.as_slice() else {
            panic!("one request");
        };
        assert!(request.starts_with("POST /api/orgs/acme/teams/app/envelopes HTTP/1.1"));
        let lower = request.to_ascii_lowercase();
        assert!(lower.contains("content-type: application/json"));
        assert!(lower.contains("x-agency-client:") && lower.contains("x-agency-client-api:"));
        for bad in ["..", "a/b", "A"] {
            assert_eq!(
                transport
                    .post_envelope(bad, "app", Vec::new(), &identity)
                    .err(),
                Some(Error::InvalidPath)
            );
        }
    }

    #[test]
    fn an_established_connection_still_has_a_response_deadline() {
        let node = server::Server::start(|_| {
            std::thread::sleep(Duration::from_millis(250));
            server::response(200, b"{}")
        });
        let transport =
            DevelopmentTransport::with_timeout(&node.address, Duration::from_millis(50)).unwrap();
        let result = transport.get(
            &ReadRoute::About,
            &ClientIdentity::current("0.1.0", None).unwrap(),
        );
        assert!(matches!(result, Err(Error::Transport)));
        node.finish();
    }

    #[test]
    fn a_trickling_body_cannot_extend_the_whole_response_deadline() {
        use std::io::Write;

        let node = server::Server::start_io(|_, stream| {
            let head = b"HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\n";
            if stream.write_all(head).is_err() {
                return;
            }
            for _ in 0..4 {
                std::thread::sleep(Duration::from_millis(250));
                if stream.write_all(b" ").is_err() {
                    return;
                }
            }
        });
        let transport =
            DevelopmentTransport::with_timeout(&node.address, Duration::from_millis(600)).unwrap();
        let result = transport.get(
            &ReadRoute::About,
            &ClientIdentity::current("0.1.0", None).unwrap(),
        );
        assert!(matches!(result, Err(Error::Transport)));
        node.finish();
    }
}
