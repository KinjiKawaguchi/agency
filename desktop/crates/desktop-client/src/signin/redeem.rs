//! The code exchange: `POST /app/redeem` with exactly `code` and `verifier` (protocol, "App sign-in"). It is not
//! behind Access, so no token and no identity goes with it, and it is never redirected: a redirect means something
//! other than the node answered.
use super::{Code, Secret, SignInError};
use crate::{NodeOrigin, Token};
use reqwest::{blocking::Client, redirect::Policy};
use serde_json::{Value, json};
use std::{io::Read, time::Duration};

/// The most of an answer read: a token of up to `MAX_TOKEN_BYTES`, in a small object.
const MAX_ANSWER_BYTES: usize = 32 * 1024;
const DEADLINE: Duration = Duration::from_secs(10);

/// Exchanges a code and the verifier it was made for for the node's token. The code is tried once by the node,
/// whatever this gives.
pub(crate) fn redeem(
    origin: &NodeOrigin,
    code: &Code,
    verifier: &Secret,
) -> Result<Token, SignInError> {
    let url = origin
        .url()
        .join("/app/redeem")
        .map_err(|_| SignInError::BadAnswer)?;
    let body = json!({ "code": code.text(), "verifier": verifier.text() }).to_string();
    let response = client(origin)?
        .post(url)
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .body(body)
        .send()
        .map_err(|_| SignInError::Unreachable)?;
    let status = response.status();
    if status.is_redirection() {
        return Err(SignInError::Redirected);
    }
    match status.as_u16() {
        200 => token_of(&bounded(response)?),
        400 => Err(SignInError::Refused),
        404 => Err(SignInError::NotSetUp),
        429 => Err(SignInError::TooManyTries),
        _ => Err(SignInError::BadAnswer),
    }
}

/// A client that follows no redirect and, for a local node, uses no proxy.
pub(crate) fn client(origin: &NodeOrigin) -> Result<Client, SignInError> {
    let builder = Client::builder()
        .redirect(Policy::none())
        .timeout(DEADLINE)
        .connect_timeout(DEADLINE);
    let builder = if origin.is_loopback() {
        builder.no_proxy()
    } else {
        builder
    };
    builder.build().map_err(|_| SignInError::Unreachable)
}

fn bounded(response: reqwest::blocking::Response) -> Result<Vec<u8>, SignInError> {
    let mut body = Vec::new();
    response
        .take(MAX_ANSWER_BYTES as u64 + 1)
        .read_to_end(&mut body)
        .map_err(|_| SignInError::Unreachable)?;
    if body.len() > MAX_ANSWER_BYTES {
        return Err(SignInError::BadAnswer);
    }
    Ok(body)
}

/// `{ "token": <text> }`, and a token the client can send.
fn token_of(body: &[u8]) -> Result<Token, SignInError> {
    let value: Value = serde_json::from_slice(body).map_err(|_| SignInError::BadAnswer)?;
    let text = value
        .get("token")
        .and_then(Value::as_str)
        .ok_or(SignInError::BadAnswer)?;
    Token::new(text).map_err(|_| SignInError::BadAnswer)
}
