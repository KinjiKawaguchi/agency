//! The connections of a plugin built into the node ("The plugins built into the node" of "Plugins" in
//! docs/protocol.md). Every one is over https with the certificate checked, follows no redirect, uses no proxy (the
//! environment's included), asks for no compression, and goes to the origin its plugin's own section fixes: the url is
//! built from that origin by setting its path (the origin's base path, then the call's segments) and query, never by
//! joining texts, and its scheme, host and port, and the first segments of its path, are checked against the origin
//! before anything is sent. A key goes only in
//! the one header, never in a url. What the client says (an error's words, which carry the url) never leaves this
//! module: a failure is one of the node's own words.
use crate::public_address::{direct, is_public, public_addresses, Lookup};
use agency_core::ports::BuiltInKey;
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT_ENCODING, AUTHORIZATION, USER_AGENT};
use reqwest::Url;
use std::net::{IpAddr, SocketAddr};
use std::time::Duration;

/// The body read from an origin is read up to this many bytes, as the answer of a command is, and then no more.
pub const MAX_BODY: usize = 256 * 1024;

/// The one origin a plugin connects to: a scheme, a host and a port, with no user, query or fragment, and the base
/// path its calls go under (none, or segments such as `api`, `v3`). `fixed` is what a url is checked against, kept
/// apart from `base`, which the url is built from, so that the check says something of a url that was built wrong.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    base: Url,
    fixed: (String, String, Option<u16>),
    /// The segments every call's path starts with, in this order.
    base_path: Vec<String>,
    /// Whether this is the stand-in origin of a test, the one that may be plain http. A release build has no such field.
    #[cfg(any(test, feature = "test-origins"))]
    is_for_tests: bool,
}

fn fixed_of(url: &Url) -> (String, String, Option<u16>) {
    (
        url.scheme().to_owned(),
        url.host_str().unwrap_or_default().to_owned(),
        url.port_or_known_default(),
    )
}

impl Origin {
    /// `https://<host>`, on the port https has. None for a text that is not a host name.
    pub fn https(host: &str) -> Option<Self> {
        let base = Url::parse(&format!("https://{host}/")).ok()?;
        let is_the_host = base.host_str() == Some(host)
            && base.port().is_none()
            && base.username().is_empty()
            && base.password().is_none()
            && base.path() == "/"
            && base.query().is_none()
            && base.fragment().is_none();
        is_the_host.then(|| Self {
            fixed: fixed_of(&base),
            base,
            base_path: Vec::new(),
            #[cfg(any(test, feature = "test-origins"))]
            is_for_tests: false,
        })
    }

    /// The origin a text names: `https://<host>` with a port when it has one, and nothing after it but a closing `/`. None
    /// for any other text: another scheme, user information, a path, query or fragment, a space or a control
    /// character, or a host that is not a host name or address.
    pub fn parse_https(text: &str) -> Option<Self> {
        let rest = text.strip_prefix("https://")?;
        let authority = rest.strip_suffix('/').unwrap_or(rest);
        let is_bare = text.chars().all(|c| c.is_ascii_graphic())
            && !authority.ends_with(':')
            && !authority.contains(['/', '?', '#', '\\', '@', '%']);
        let base = Url::parse(text).ok().filter(|_| is_bare)?;
        let is_origin = base.scheme() == "https"
            && base.host_str().is_some_and(|host| !host.is_empty())
            && base.username().is_empty()
            && base.password().is_none()
            && base.path() == "/"
            && base.query().is_none()
            && base.fragment().is_none();
        is_origin.then(|| Self {
            fixed: fixed_of(&base),
            base,
            base_path: Vec::new(),
            #[cfg(any(test, feature = "test-origins"))]
            is_for_tests: false,
        })
    }

    /// The origin with every call made under `segments`: `["api", "v3"]` makes a call of `repos` go to `/api/v3/repos`.
    /// Each one is a segment as a call's own are, never a text joined to a path.
    pub fn under(self, segments: &[&str]) -> Self {
        Self {
            base_path: segments.iter().map(|&segment| segment.to_owned()).collect(),
            ..self
        }
    }

    /// The segments every call's path starts with.
    pub fn base_path(&self) -> Vec<&str> {
        self.base_path.iter().map(String::as_str).collect()
    }

    /// The host, as the origin has it: a name, or an address (IPv6 in brackets).
    pub fn host(&self) -> &str {
        &self.fixed.1
    }

    /// The address the origin names itself, when its host is one and not a name.
    fn literal_address(&self) -> Option<IpAddr> {
        self.host()
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse()
            .ok()
    }

    /// `http://127.0.0.1:<port>`: the stand-in of a test's fake host, the one way an origin is not https. It is built
    /// only in this crate's tests and with `test-origins`, which only the tests turn on (their dev-dependencies), so
    /// that release code cannot name it and a release build has no origin that is not https.
    #[cfg(any(test, feature = "test-origins"))]
    pub fn loopback_for_tests(port: u16) -> Self {
        let base = Url::parse(&format!("http://127.0.0.1:{port}/")).expect("a loopback origin");
        Self {
            fixed: fixed_of(&base),
            base,
            base_path: Vec::new(),
            is_for_tests: true,
        }
    }

    /// Whether the connection is over https only: always, but for a test's stand-in origin.
    fn requires_https(&self) -> bool {
        #[cfg(any(test, feature = "test-origins"))]
        return !self.is_for_tests;
        #[cfg(not(any(test, feature = "test-origins")))]
        true
    }

    /// Whether `url` is of this origin, as a client would connect: the same scheme, host and port, no user, and a path
    /// whose first segments are the base path's, segment by segment (`/api/v3x` is not under `/api/v3`).
    pub(crate) fn holds(&self, url: &Url) -> bool {
        fixed_of(url) == self.fixed
            && url.username().is_empty()
            && url.password().is_none()
            && self.is_under_base_path(url)
    }

    fn is_under_base_path(&self, url: &Url) -> bool {
        let Some(mut path) = url.path_segments() else {
            return false;
        };
        self.base_path
            .iter()
            .all(|segment| path.next() == Some(segment.as_str()))
    }
}

/// Why nothing was read, in the node's own words: never what the client or the host said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    TimedOut,
    /// The body passed the client's limit (`Https::with_max_body`, `MAX_BODY` by default).
    TooLarge,
    Failed,
}

/// What a host answered: the status, the headers a plugin reads, and the body (at most `MAX_BODY` bytes).
#[derive(Debug)]
pub struct Reply {
    pub status: u16,
    headers: HeaderMap,
    pub body: Vec<u8>,
}

impl Reply {
    /// A header's value, when it is text.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name)?.to_str().ok()
    }
}

pub struct Https {
    origin: Origin,
    client: reqwest::Client,
    /// The most bytes of a body read, `MAX_BODY` unless `with_max_body` says otherwise.
    max_body: usize,
}

impl Https {
    /// A client of `origin`, every call of which is limited to `within`.
    pub fn new(origin: Origin, within: Duration) -> Option<Self> {
        Self::built(origin, reqwest::Client::builder(), within)
    }

    /// A client of `origin` that connects only to addresses on the public internet: the name is resolved once with
    /// `lookup`, every address it got must be public, and the client connects to those, never to a second resolution
    /// (a name that answers differently the second time is the way round the check). None when the name does not
    /// resolve or an address is not public. The stand-in origin of a test is connected to as it is.
    pub async fn to_public(origin: Origin, lookup: &Lookup, within: Duration) -> Option<Self> {
        Self::to_public_connecting_within(origin, lookup, within, within).await
    }

    /// `to_public`, with the connection itself limited to `connect` and every call to `within`.
    pub async fn to_public_connecting_within(
        origin: Origin,
        lookup: &Lookup,
        connect: Duration,
        within: Duration,
    ) -> Option<Self> {
        let builder = reqwest::Client::builder().connect_timeout(connect);
        if !origin.requires_https() {
            return Self::built(origin, builder, within);
        }
        let port = origin.fixed.2.unwrap_or(443);
        let addresses = match origin.literal_address() {
            Some(address) if is_public(address) => vec![SocketAddr::new(address, port)],
            Some(_) => return None,
            None => public_addresses(lookup, origin.host().to_owned(), port)
                .await
                .ok()?,
        };
        Self::connecting_to(origin, builder, &addresses, within)
    }

    /// A client of `origin` that connects to `addresses` and resolves the origin's name to nothing else.
    fn connecting_to(
        origin: Origin,
        builder: reqwest::ClientBuilder,
        addresses: &[SocketAddr],
        within: Duration,
    ) -> Option<Self> {
        let builder = builder.resolve_to_addrs(origin.host(), addresses);
        Self::built(origin, builder, within)
    }

    /// The same client, reading a body of at most `max_body` bytes: a longer one is `Unread::TooLarge`.
    #[must_use]
    pub fn with_max_body(self, max_body: usize) -> Self {
        Self { max_body, ..self }
    }

    fn built(origin: Origin, builder: reqwest::ClientBuilder, within: Duration) -> Option<Self> {
        let client = direct(builder)
            .https_only(origin.requires_https())
            .timeout(within)
            .build()
            .ok()?;
        Some(Self {
            origin,
            client,
            max_body: MAX_BODY,
        })
    }

    /// `GET` of the path made of the origin's base path and `segments` (each one a segment, so that a `/` or `..` in a
    /// value stays inside it)
    /// and `query`, with `key` as the one bearer header when there is one. A redirect is a reply the plugin sees as
    /// it is, never followed.
    pub async fn get(
        &self,
        segments: &[&str],
        query: &[(&str, &str)],
        key: Option<&BuiltInKey>,
        accept: &'static str,
    ) -> Result<Reply, Unread> {
        let url = self.url(segments, query)?;
        let mut headers = HeaderMap::new();
        headers.insert(ACCEPT_ENCODING, HeaderValue::from_static("identity"));
        headers.insert(reqwest::header::ACCEPT, HeaderValue::from_static(accept));
        headers.insert(USER_AGENT, HeaderValue::from_static("agency-node"));
        if let Some(key) = key {
            let mut bearer = HeaderValue::from_str(&format!("Bearer {}", key.expose()))
                .map_err(|_| Unread::Failed)?;
            bearer.set_sensitive(true);
            headers.insert(AUTHORIZATION, bearer);
        }
        let response = self
            .client
            .get(url)
            .headers(headers)
            .send()
            .await
            .map_err(unread)?;
        read_reply(response, self.max_body).await
    }

    /// The url of the origin with its path and query set, checked against the origin before it is used.
    fn url(&self, segments: &[&str], query: &[(&str, &str)]) -> Result<Url, Unread> {
        let mut url = self.origin.base.clone();
        url.path_segments_mut()
            .map_err(|()| Unread::Failed)?
            .clear()
            .extend(&self.origin.base_path)
            .extend(segments);
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        if self.origin.holds(&url) {
            Ok(url)
        } else {
            Err(Unread::Failed)
        }
    }
}

fn unread(error: reqwest::Error) -> Unread {
    if error.is_timeout() {
        Unread::TimedOut
    } else {
        Unread::Failed
    }
}

/// The reply, its body counted as it arrives: one over `max_body` is too large, and one that is encoded (no encoding was
/// asked for, and a body that is compressed would count as its bytes before it is decoded) is a failure.
async fn read_reply(mut response: reqwest::Response, max_body: usize) -> Result<Reply, Unread> {
    let is_encoded = response
        .headers()
        .get(reqwest::header::CONTENT_ENCODING)
        .is_some_and(|value| value != "identity");
    if is_encoded {
        return Err(Unread::Failed);
    }
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(unread)? {
        if body.len() + chunk.len() > max_body {
            return Err(Unread::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Reply {
        status,
        headers,
        body,
    })
}

#[cfg(test)]
mod tests;
