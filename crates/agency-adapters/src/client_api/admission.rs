//! Who a request is let in as (docs/protocol.md, "Who is let in"): the direct local request, the owner's
//! sign-in, a guest, or a claimant, and what each may write. `guard` runs before every route behind it.
use super::{api_version, claim_link_status};
use super::{
    claimants, guests, header_text, owners, refuse, Admitted, ClientApi, Shared, TOKEN_HEADER,
};
use crate::access::{Identity, Refusal};
use crate::handoff::HANDOFF_PATH;
use agency_core::clients_seen;
use agency_core::guests::Caller;
use agency_proto::client_version;
use agency_proto::clock::Duration;
use axum::extract::{ConnectInfo, MatchedPath, Request, State};
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use std::net::SocketAddr;
use std::sync::PoisonError;

/// The 401 for a sign-in signed by a key the provider does not publish. The web client reads it as a sign-in that
/// ran out, and with Access the answer also drops the browser's `CF_Authorization` cookie, so signing in again makes
/// a new one.
pub const SIGN_IN_AGAIN: &str =
    "sign in again: this sign-in was made with a key the provider does not publish";
/// The 401 for a request that carries no sign-in the node can verify. It asks for a sign-in, as `SIGN_IN_AGAIN` does,
/// and keeps the browser's cookie: a token that fails here would fail the same way after the cookie was dropped and the
/// edge gave it again.
const NOT_SIGNED_IN_ACCESS: &str =
    "sign in again: no Cloudflare Access sign-in the node can verify";
const NOT_SIGNED_IN_OIDC: &str =
    "sign in again: no sign-in of the node's OpenID Connect provider that the node can verify";
/// The refusal of a sign-in the provider vouched for that names nobody the node knows: no owner, guest or claimant.
/// What a sign-in is told while the node cannot read the records that say who may sign in.
const NOT_READABLE: &str = "this node could not read who may sign in just now; try again";
const NOBODY_KNOWN: &str = "this sign-in is not the node's owner or a guest of it";
/// The 503 while the provider's keys cannot be read, with `Retry-After` the seconds before the node tries again.
const NO_KEYS: &str = "the sign-in provider's keys cannot be read now; try again in a moment";

/// Whether the request came through Cloudflare (its tunnel or proxy adds these headers).
pub fn is_via_cloudflare(headers: &HeaderMap) -> bool {
    headers.contains_key("cf-ray") || headers.contains_key("cf-connecting-ip")
}

/// Whether a proxy says it forwarded the request (`Forwarded`, `X-Forwarded-*`, `Via`, `X-Real-IP`). A gateway on this machine that
/// passes another machine's request to loopback, and may rewrite its `Host`, says so; such a request is no local
/// client, whatever address it comes from.
fn is_forwarded(headers: &HeaderMap) -> bool {
    headers.keys().any(|name| {
        let name = name.as_str();
        matches!(name, "forwarded" | "via" | "x-real-ip") || name.starts_with("x-forwarded-")
    })
}

/// Whether `ip` is a loopback address, an IPv4 one that reaches a dual-stack listener (`::ffff:127.0.0.1`) included.
fn is_loopback(ip: std::net::IpAddr) -> bool {
    ip.to_canonical().is_loopback()
}

/// Set on a loopback write that the guard let in only as an agent's (`Route::for_local_agents`), on a node with a
/// sign-in: `confirm_local_agent` refuses it unless the route the router chose declares the flag.
#[derive(Clone, Copy, Debug)]
pub(super) struct LocalAgentWrite;

async fn admit(
    api: &ClientApi,
    peer: SocketAddr,
    headers: &HeaderMap,
    asks_status: bool,
) -> Result<Admitted, (StatusCode, &'static str)> {
    let host = header_text(headers, header::HOST).unwrap_or("");
    let is_public = api
        .access
        .as_ref()
        .is_some_and(|access| access.provider().public_host() == host);
    if !is_via_cloudflare(headers) && !is_public {
        let is_local_host =
            host == format!("127.0.0.1:{}", api.port) || host == format!("localhost:{}", api.port);
        if is_forwarded(headers) {
            return Err((
                StatusCode::FORBIDDEN,
                "a request a proxy forwarded is no local client: come through the node's public host name",
            ));
        }
        return match (is_loopback(peer.ip()), is_local_host) {
            // On a machine other accounts log in to, each of them reaches the loopback address too.
            (true, true) if !api.node.config().local_clients => {
                Err((StatusCode::FORBIDDEN, "this node admits no local clients"))
            }
            (true, true) if asks_status && api.node.config().has_sign_in() => {
                Err((StatusCode::NOT_FOUND, claim_link_status::MISSING))
            }
            (true, true) => Ok(Admitted::Local),
            (true, false) => Err((StatusCode::MISDIRECTED_REQUEST, "wrong host")),
            (false, _) => Err((StatusCode::FORBIDDEN, "the Client API is local only")),
        };
    }
    admit_sign_in(api, headers, asks_status).await
}

async fn admit_sign_in(
    api: &ClientApi,
    headers: &HeaderMap,
    asks_status: bool,
) -> Result<Admitted, (StatusCode, &'static str)> {
    let access = api
        .access
        .as_ref()
        .ok_or((StatusCode::FORBIDDEN, "this node has no sign-in setting"))?;
    match access.verify(access.provider().token(headers)).await {
        // Only a known identity is admitted: the owner's email, which always wins, or a current guest's.
        // Any other sign-in, one without an email included, is refused.
        Ok(identity) if is_owner(api, &identity) => Ok(Admitted::Access(identity)),
        // Do not disclose whether this sign-in is known, even when a guest or claim record is unreadable.
        Ok(_) if asks_status => Err((StatusCode::NOT_FOUND, claim_link_status::MISSING)),
        Ok(identity) => {
            let admitted = match identity.email.as_deref() {
                Some(email) => admitted_as_other(api, email).map_err(|error| {
                    (api.log)(&format!(
                        "refused a sign-in: this node could not read who may sign in ({error})"
                    ));
                    (StatusCode::SERVICE_UNAVAILABLE, NOT_READABLE)
                })?,
                None => None,
            };
            admitted.ok_or_else(|| {
                let why = if identity.has_unverified_email {
                    "whose email the provider did not say it verified, so it names no guest"
                } else {
                    "that is neither the owner, a guest, nor a claim link's address"
                };
                (api.log)(&format!(
                    "refused an {} sign-in {why}",
                    access.provider().name()
                ));
                (StatusCode::FORBIDDEN, NOBODY_KNOWN)
            })
        }
        Err(refusal) => Err(refused(api, access, refusal)),
    }
}

/// The answer to a sign-in token that was refused, and its line in the log: a key the provider does not publish asks
/// the browser to sign in again and is logged once for each key id; keys that cannot be read are a 503.
fn refused(
    api: &ClientApi,
    access: &crate::access::SignInVerifier,
    refusal: Refusal,
) -> (StatusCode, &'static str) {
    let name = access.provider().name();
    match refusal {
        Refusal::UnknownKey { key_id, is_new } => {
            if is_new {
                (api.log)(&format!(
                    "refused an {name} request (unknown signing key {key_id}, also after fetching the keys again); the browser is asked to sign in again"
                ));
            }
            (StatusCode::UNAUTHORIZED, SIGN_IN_AGAIN)
        }
        Refusal::NoKeys(reason) => {
            if let Some(reason) = reason {
                (api.log)(&format!("refused an {name} request ({reason})"));
            }
            (StatusCode::SERVICE_UNAVAILABLE, NO_KEYS)
        }
        // No sign-in the node can verify (none, unreadable, expired, another audience or issuer, a signature that does
        // not match): a sign-in to make again, never a refusal of who signed in, which only a verified sign-in gets.
        Refusal::Failed(reason) => {
            (api.log)(&format!("refused an {name} request ({reason})"));
            (
                StatusCode::UNAUTHORIZED,
                if access.provider().access_config().is_some() {
                    NOT_SIGNED_IN_ACCESS
                } else {
                    NOT_SIGNED_IN_OIDC
                },
            )
        }
    }
}

/// What an Access sign-in that is not the owner's is admitted as: a current guest, else a person whose address a
/// claim link was made for (and no more than that), else nothing.
/// An error when a record it reads cannot be read: nobody is admitted on a guess about it.
fn admitted_as_other(api: &ClientApi, email: &str) -> Result<Option<Admitted>, agency_core::Error> {
    if let Some(guest) = agency_core::guests::admit(&api.node, email)? {
        return Ok(Some(Admitted::Guest(guest)));
    }
    let is_claimant = agency_core::claims::is_claimant(&api.node, email)?;
    Ok(is_claimant.then(|| Admitted::Claimant(email.trim().to_lowercase())))
}

/// Constant-time comparison, so the token cannot be guessed byte by byte from response times.
pub(crate) fn is_same_secret(given: &str, expected: &str) -> bool {
    given.len() == expected.len()
        && given
            .bytes()
            .zip(expected.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0
}

/// The owner's confirmation of the desktop app's sign-in is a browser form, which can send neither the write token
/// nor JSON. In their place it must come from the node's own page (`loopback::is_from_the_page`: its origin, said
/// by the browser). Who may confirm (the owner, signed in through Access) is the handler's check, as for the
/// handoff itself.
fn check_sign_in_confirmation(
    api: &ClientApi,
    headers: &HeaderMap,
) -> Result<(), (StatusCode, &'static str)> {
    let is_from_the_page = api
        .access
        .as_ref()
        .and_then(|access| access.provider().access_config())
        .is_some_and(|config| crate::loopback::is_from_the_page(config, headers));
    if is_from_the_page {
        Ok(())
    } else {
        Err((
            StatusCode::FORBIDDEN,
            "the desktop app's sign-in is confirmed only on the node's own page",
        ))
    }
}

/// A write needs the page's token, a JSON body (a DELETE has none), and the owner: on a node with an
/// access setting, the owner signed in through Access, even on loopback.
fn check_write(
    api: &ClientApi,
    admitted: &Admitted,
    method: &Method,
    path: &str,
    headers: &HeaderMap,
) -> Result<(), (StatusCode, &'static str)> {
    if method == Method::POST && path == HANDOFF_PATH {
        return check_sign_in_confirmation(api, headers);
    }
    let has_token =
        header_text(headers, TOKEN_HEADER).is_some_and(|token| is_same_secret(token, &api.token));
    if !has_token {
        return Err((StatusCode::FORBIDDEN, "missing or wrong write token"));
    }
    let is_json = header_text(headers, header::CONTENT_TYPE)
        .and_then(|value| value.split(';').next())
        .is_some_and(|value| value.trim() == "application/json");
    if !is_json && method != Method::DELETE {
        return Err((
            StatusCode::UNSUPPORTED_MEDIA_TYPE,
            "the body must be application/json",
        ));
    }
    match admitted {
        // With a sign-in setting (`access` or `oidc`) the owner is who the provider says it is, so a process
        // of the same OS user on this machine cannot write as the owner. Checked against the setting itself,
        // so a malformed one (which disables the provider) does not make loopback the owner again. The one
        // exception is an agent's write through `agency mcp`, which acts as one agent of a team and never as the
        // owner (agency#1167): its routes are declared for local agents.
        Admitted::Local
            if api.node.config().has_sign_in() && !owners::is_for_local_agents(method, path) =>
        {
            Err((
                StatusCode::FORBIDDEN,
                if api.node.config().access.is_some() {
                    "this node is behind Access: writes come through its public host name, signed in as the owner"
                } else {
                    "this node is behind its OpenID Connect provider: writes come through its public host name, signed in as the owner"
                },
            ))
        }
        Admitted::Local => Ok(()),
        Admitted::Access(identity) if is_owner(api, identity) => Ok(()),
        Admitted::Access(_) => Err((StatusCode::FORBIDDEN, "only the node's owner may decide")),
        // A guest never writes as the owner: only the writes of its own table, scoped to its member there.
        Admitted::Guest(guest) if guests::may_write(guest, method, path) => Ok(()),
        Admitted::Guest(_) => Err((StatusCode::FORBIDDEN, "a guest may not do this")),
        // A claimant never writes as anyone: only the claim, in its own arm.
        Admitted::Claimant(_) if claimants::may_write(method, path) => Ok(()),
        Admitted::Claimant(_) => Err((StatusCode::FORBIDDEN, "a claimant may not do this")),
    }
}

/// The answer to a write the guard refused. A 403 for someone who is signed in as another than the owner carries the code
/// its route declares. The owner's own carries none, nor does one on loopback, where nobody is signed in: a new write
/// token, or the node's public host name, is the way there.
fn refuse_write(
    is_owner: bool,
    refusal: (StatusCode, &str),
    method: &Method,
    path: &str,
) -> Response {
    let (status, message) = refusal;
    let code = (!is_owner)
        .then(|| owners::write_refusal(method, path))
        .flatten();
    super::json_response(
        status,
        &agency_proto::refusal::Refusal::of(status.as_u16(), message, code),
    )
}

/// Whether the sign-in is the configured owner's.
pub(crate) fn is_owner(api: &ClientApi, identity: &Identity) -> bool {
    api.access
        .as_ref()
        .is_some_and(|access| access.provider().is_owner(identity))
}

/// The 401 that asks for a new sign-in. For a key the provider does not publish (`SIGN_IN_AGAIN`), with Access, it also
/// expires `CF_Authorization` for the public host, as a host-only cookie and as one set for the domain, so the
/// browser's next request goes to Access's sign-in instead of carrying the same token again.
fn sign_in_again(api: &ClientApi, message: &str) -> Response {
    let mut response = super::json_response(
        StatusCode::UNAUTHORIZED,
        &agency_proto::refusal::Refusal::of(
            StatusCode::UNAUTHORIZED.as_u16(),
            message,
            Some(agency_proto::refusal::RefusalCode::SignInAgain),
        ),
    );
    let Some(config) = api
        .access
        .as_ref()
        .and_then(|access| access.provider().access_config())
        .filter(|_| message == SIGN_IN_AGAIN)
    else {
        return response;
    };
    let expired = "CF_Authorization=; Path=/; Max-Age=0; Secure; HttpOnly; SameSite=Lax";
    let cookies = [
        expired.to_owned(),
        format!("{expired}; Domain={}", config.public_host),
    ];
    for cookie in cookies {
        if let Ok(value) = axum::http::HeaderValue::from_str(&cookie) {
            response.headers_mut().append(header::SET_COOKIE, value);
        }
    }
    response
}

pub(super) async fn guard(
    State(api): Shared,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    mut request: Request,
    next: Next,
) -> Response {
    let asks_status = claim_link_status::asks_status(&request);
    let admitted = match admit(&api, peer, request.headers(), asks_status).await {
        Ok(admitted) => admitted,
        Err((StatusCode::UNAUTHORIZED, message)) => return sign_in_again(&api, message),
        Err((StatusCode::SERVICE_UNAVAILABLE, NO_KEYS)) => {
            let mut response = refuse(StatusCode::SERVICE_UNAVAILABLE, NO_KEYS);
            response.headers_mut().insert(
                header::RETRY_AFTER,
                axum::http::HeaderValue::from(crate::access::RETRY_SECONDS),
            );
            return response;
        }
        // Of all the guard's refusals, only this one follows a sign-in the node verified: the claim routes may say
        // where to sign out after it, and never after a request that holds no sign-in (`claimants::with_sign_out`).
        Err((status, NOBODY_KNOWN)) => {
            let mut response = refuse(status, NOBODY_KNOWN);
            response.extensions_mut().insert(claimants::AfterSignIn);
            return response;
        }
        Err((status, message)) => return refuse(status, message),
    };
    let asked_api = match api_version::asked(request.headers()) {
        Ok(asked) => asked,
        Err(message) => return refuse(StatusCode::BAD_REQUEST, message),
    };
    request.extensions_mut().insert(asked_api);
    if let Some(response) = route_refusal(&api, &admitted, &mut request) {
        return response;
    }
    note_client(&api, request.headers());
    request.extensions_mut().insert(admitted);
    next.run(request).await
}

fn route_refusal(api: &ClientApi, admitted: &Admitted, request: &mut Request) -> Option<Response> {
    let is_write = !matches!(*request.method(), Method::GET | Method::HEAD);
    // A guest's reads are checked here against its table; its writes by its own arm of `check_write`.
    if let Admitted::Guest(guest) = admitted {
        if !is_write && !guests::may(guest, request.method(), request.uri().path()) {
            return Some(refuse(StatusCode::FORBIDDEN, "a guest may not do this"));
        }
    }
    if matches!(admitted, Admitted::Claimant(_))
        && !is_write
        && !claimants::may(request.method(), request.uri().path())
    {
        return Some(refuse(StatusCode::FORBIDDEN, "a claimant may not do this"));
    }
    let is_owner = is_owner_request(api, admitted);
    if is_write {
        let path = request.uri().path();
        if let Err(refusal) = check_write(api, admitted, request.method(), path, request.headers())
        {
            return Some(refuse_write(is_owner, refusal, request.method(), path));
        }
        // Behind a sign-in, a loopback write got here only as an agent's: the route chosen must declare it.
        if matches!(admitted, Admitted::Local) && api.node.config().has_sign_in() {
            request.extensions_mut().insert(LocalAgentWrite);
        }
    }
    // A route only the owner reaches refuses anyone else here, with its own words: one rule for every such route.
    owners::refused(is_owner, request.method(), request.uri().path())
        .map(|words| refuse(StatusCode::FORBIDDEN, words))
}

/// Runs after the router chose a route: a write the guard let in as a local agent's (`LocalAgentWrite`) is refused
/// unless that route declares `for_local_agents`, as the router names it (`MatchedPath`). The guard matched the raw
/// path against the templates; a route with a fixed segment where a template has `{name}` would fit one, and the
/// router picks it over the template.
pub(super) async fn confirm_local_agent(request: Request, next: Next) -> Response {
    if request.extensions().get::<LocalAgentWrite>().is_some() {
        let matched = request
            .extensions()
            .get::<MatchedPath>()
            .map(MatchedPath::as_str);
        let is_declared = matched
            .is_some_and(|template| owners::declares_local_agents(request.method(), template));
        if !is_declared {
            return refuse(
                StatusCode::FORBIDDEN,
                "only an agent's own tools write over loopback on a node with a sign-in",
            );
        }
    }
    next.run(request).await
}

/// Notes the app that made an admitted request, from its `x-agency-client` header: at most once an hour for
/// each version, so a client that calls often costs no write. A header that does not read is ignored; a
/// failure to note it never fails the request.
fn note_client(api: &ClientApi, headers: &HeaderMap) {
    let Some(seen) = header_text(headers, client_version::HEADER).and_then(client_version::parse)
    else {
        return;
    };
    let now = api.node.now();
    {
        let mut noted = api
            .client_notes
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let key = (seen.platform, seen.version.clone());
        if noted.get(&key).is_some_and(|at| now - *at < NOTE_EVERY) {
            return;
        }
        if noted.len() >= NOTED_KEPT {
            noted.clear();
        }
        noted.insert(key, now);
    }
    if let Err(error) = clients_seen::note(&api.node, &seen) {
        (api.log)(&format!("could not record an app version ({error})"));
    }
}

/// How long a version is left before it is noted again, and how many versions the throttle remembers.
const NOTE_EVERY: Duration = Duration::hours(1);
const NOTED_KEPT: usize = 256;

/// Who the request acts as: a guest as its hosted member, anyone else admitted as the node's own account.
pub(super) fn caller_of(admitted: &Admitted) -> Caller {
    match admitted {
        Admitted::Guest(guest) => Caller::Guest(guest.clone()),
        Admitted::Local | Admitted::Access(_) => Caller::Owner,
        // The guard lets a claimant reach only the claim routes, which do not ask who the caller is; one that got
        // here would otherwise be taken for the owner.
        Admitted::Claimant(_) => unreachable!("a claimant reaches only the claim routes"),
    }
}

/// Whether the request is the node's owner's: a direct local one (the machine's own user), or one
/// through Access signed in as the configured owner. Other Access sign-ins may read this node's data
/// but are not told about its machine.
pub(super) fn is_owner_request(api: &ClientApi, admitted: &Admitted) -> bool {
    match admitted {
        Admitted::Local => true,
        Admitted::Access(identity) => is_owner(api, identity),
        Admitted::Guest(_) | Admitted::Claimant(_) => false,
    }
}

#[cfg(test)]
mod address_tests {
    use super::*;
    use axum::http::HeaderValue;

    #[test]
    fn an_ipv4_loopback_client_of_a_dual_stack_listener_is_loopback() {
        let mapped: std::net::IpAddr = "::ffff:127.0.0.1".parse().unwrap();
        assert!(is_loopback(mapped));
        assert!(is_loopback("::1".parse().unwrap()));
        assert!(is_loopback("127.0.0.1".parse().unwrap()));
        assert!(!is_loopback("::ffff:192.0.2.1".parse().unwrap()));
        assert!(!is_loopback("192.0.2.1".parse().unwrap()));
    }

    #[test]
    fn a_token_is_the_write_token_only_when_it_is_the_same_whole_text() {
        assert!(is_same_secret("0123456789abcdef", "0123456789abcdef"));
        assert!(
            !is_same_secret("0123456789abcdef!", "0123456789abcdef"),
            "the token and more after it"
        );
        assert!(
            !is_same_secret("0123456789abcde", "0123456789abcdef"),
            "a part of the token"
        );
        assert!(!is_same_secret("", "0123456789abcdef"));
    }

    #[test]
    fn a_proxy_that_says_it_forwarded_a_request_is_seen() {
        let with = |name: &'static str| {
            let mut headers = HeaderMap::new();
            headers.insert(name, HeaderValue::from_static("x"));
            is_forwarded(&headers)
        };
        for name in [
            "forwarded",
            "x-forwarded-for",
            "x-forwarded-host",
            "x-forwarded-proto",
            "via",
            "x-real-ip",
        ] {
            assert!(with(name), "{name}");
        }
        assert!(!with("x-agency-token"));
        assert!(!is_forwarded(&HeaderMap::new()));
    }
}
