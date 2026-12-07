//! The listener the browser comes back to (RFC 8252, 7.3). It is bound to `127.0.0.1` on a port the system picks,
//! takes only this sign-in's callback, once, and is closed when the wait ends, whether a callback came or not.
use super::{Secret, secret::is_secret_text};
use std::{
    fmt,
    io::{ErrorKind, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;

/// The most of a request the listener reads: a callback's request line and headers.
const MAX_REQUEST_BYTES: usize = 8 * 1024;
/// How long one connection may take to send its request.
const READ_TIMEOUT: Duration = Duration::from_secs(2);
const POLL: Duration = Duration::from_millis(25);

/// A sign-in that did not end with a code. None of them carries a state, a verifier, a code or a port.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SignInError {
    /// The system gave no random bytes.
    Random,
    /// The listener could not be bound or stopped working.
    Listener,
    /// No callback came within the wait.
    TimedOut,
    /// The person cancelled the sign-in while it waited for the browser.
    Cancelled,
    /// The node could not be reached.
    Unreachable,
    /// The node does not sign the desktop app in (the loopback callback is off, or the node has no sign-in at all).
    NotSetUp,
    /// The node did not take the code: it is unknown, used, expired, or the verifier was not its own.
    Refused,
    /// The node limited the tries from this address.
    TooManyTries,
    /// The node answered with a redirect, which is never followed.
    Redirected,
    /// The node's answer was not the protocol's.
    BadAnswer,
    /// The system browser could not be opened.
    Browser,
    /// This computer has no secret store to keep the sign-in in, so there is no sign-in.
    NoSecretStore,
}

impl fmt::Display for SignInError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(match self {
            Self::Random => "The system gave no random bytes.",
            Self::Listener => "The sign-in listener could not be used.",
            Self::TimedOut => "The browser did not answer in time.",
            Self::Cancelled => "The sign-in was cancelled.",
            Self::Unreachable => "The node could not be reached.",
            Self::NotSetUp => "This node does not sign the desktop app in.",
            Self::Refused => "The node did not take the sign-in.",
            Self::TooManyTries => "The node limited the tries; wait a minute.",
            Self::Redirected => "The node redirected the sign-in.",
            Self::BadAnswer => "The node's answer could not be read.",
            Self::Browser => "The system browser could not be opened.",
            Self::NoSecretStore => "This computer cannot keep the sign-in.",
        })
    }
}

impl std::error::Error for SignInError {}

/// Asks a sign-in that waits for the browser to stop. It is cloned to whoever may ask; asking is final.
#[derive(Clone, Debug, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// The code the node handed over through the browser: worth nothing without the verifier, and never shown.
#[derive(Clone, Eq, PartialEq)]
pub struct Code(String);

impl Code {
    pub(crate) fn text(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Code {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str("Code(…)")
    }
}

pub struct Loopback {
    listener: TcpListener,
}

impl Loopback {
    /// Binds `127.0.0.1` only, never every address, on a port the system picks.
    pub fn bind() -> Result<Self, SignInError> {
        let listener =
            TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|_| SignInError::Listener)?;
        listener
            .set_nonblocking(true)
            .map_err(|_| SignInError::Listener)?;
        Ok(Self { listener })
    }

    pub fn local_addr(&self) -> Result<SocketAddr, SignInError> {
        self.listener
            .local_addr()
            .map_err(|_| SignInError::Listener)
    }

    /// Waits at most `wait`, or until `cancel` is asked, for `GET /callback?code=…&state=…` with this sign-in's state, answers it with `page`
    /// and gives its code. Another path, a wrong state or a malformed query is answered and the wait goes on. The
    /// listener is closed when this returns.
    pub fn wait(
        self,
        state: &Secret,
        wait: Duration,
        page: &str,
        cancel: &Cancel,
    ) -> Result<Code, SignInError> {
        let end = Instant::now() + wait;
        loop {
            if cancel.is_cancelled() {
                return Err(SignInError::Cancelled);
            }
            match self.listener.accept() {
                Ok((stream, _)) => {
                    if let Some(code) = answer(stream, state, page) {
                        return Ok(code);
                    }
                }
                Err(error) if error.kind() == ErrorKind::WouldBlock => {
                    if Instant::now() >= end {
                        return Err(SignInError::TimedOut);
                    }
                    thread::sleep(POLL);
                }
                Err(_) => return Err(SignInError::Listener),
            }
        }
    }
}

/// Reads one request and answers it: the code when it is this sign-in's callback, nothing otherwise.
fn answer(mut stream: TcpStream, state: &Secret, page: &str) -> Option<Code> {
    // An accepted socket can inherit the listener's non-blocking mode (Windows does).
    stream.set_nonblocking(false).ok()?;
    stream.set_read_timeout(Some(READ_TIMEOUT)).ok()?;
    let head = read_head(&mut stream)?;
    let code = callback_code(&head, state);
    let response = match code {
        Some(_) => respond(200, "OK", page),
        None => respond(404, "Not Found", ""),
    };
    stream.write_all(response.as_bytes()).ok()?;
    code
}

fn read_head(stream: &mut TcpStream) -> Option<String> {
    let mut head = Vec::new();
    let mut buffer = [0u8; 1024];
    while !head.windows(4).any(|window| window == b"\r\n\r\n") {
        let read = stream.read(&mut buffer).ok()?;
        if read == 0 || head.len() + read > MAX_REQUEST_BYTES {
            return None;
        }
        head.extend_from_slice(&buffer[..read]);
    }
    String::from_utf8(head).ok()
}

/// The code of `GET /callback?code=<code>&state=<state>` when the state is this sign-in's, compared in constant
/// time. The query must be exactly those two parameters, in that order, each a 43-character base64url text.
fn callback_code(head: &str, state: &Secret) -> Option<Code> {
    let line = head.lines().next()?;
    let mut parts = line.split(' ');
    let (method, target, version) = (parts.next()?, parts.next()?, parts.next()?);
    if method != "GET" || !version.starts_with("HTTP/1.") || parts.next().is_some() {
        return None;
    }
    let query = target.strip_prefix("/callback?")?;
    let (code, rest) = query.strip_prefix("code=")?.split_once('&')?;
    let given = rest.strip_prefix("state=")?;
    let state_matches: bool = given.as_bytes().ct_eq(state.text().as_bytes()).into();
    (is_secret_text(code) && is_secret_text(given) && state_matches).then(|| Code(code.to_owned()))
}

fn respond(status: u16, reason: &str, page: &str) -> String {
    let body = format!(
        "<!doctype html><meta charset=\"utf-8\"><title>Agency</title><p>{}</p>",
        escaped(page)
    );
    format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n\
         Cache-Control: no-store\r\nReferrer-Policy: no-referrer\r\nContent-Security-Policy: default-src 'none'\r\n\
         Connection: close\r\n\r\n{body}",
        body.len()
    )
}

fn escaped(text: &str) -> String {
    text.chars()
        .map(|character| match character {
            '&' => "&amp;".to_owned(),
            '<' => "&lt;".to_owned(),
            '>' => "&gt;".to_owned(),
            '"' => "&quot;".to_owned(),
            '\'' => "&#39;".to_owned(),
            other => other.to_string(),
        })
        .collect()
}
