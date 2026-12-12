//! What the app reads of its account's devices and what the node answers to a request to add one (protocol, "Devices"):
//! `GET /api/devices` and `POST /api/devices/requests`.
//!
//! Only what pairing decides on, and what it tells the person to approve with, is read: the public key and the label of
//! each listed device by org, the command the node's owner is given to approve on the node's machine, and the key and
//! device id of the request the node kept. Every other field is left unread, so a field a newer node adds to a device
//! or a request changes nothing, and a device whose key cannot be read is one the app cannot be. A value the node does
//! not give is not stood in for.
use crate::refusal::{code, reason};
use crate::{Error, Result};
use serde::Deserialize;

/// The devices one org lists for the account: their keys as the node wrote them, and the labels of those devices, as a
/// person may read them (the client reads every answer with its hidden characters shown as `?`, labels included). A device with a key and no label adds a key and no label.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListedOrg {
    pub org: String,
    pub keys: Vec<String>,
    pub labels: Vec<String>,
}

/// The account's devices by org, and the command the node gave its owner to approve a device on its machine.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceListing {
    pub orgs: Vec<ListedOrg>,
    /// Only the node's owner is given it; any other account gives none, and none is made up.
    pub node_command: Option<String>,
    /// The public keys of the requests to add a device that the node holds open for the account, as the node wrote them.
    /// None when the answer does not say (an answer with no `requests`): that is not "no request is open".
    pub requests: Option<Vec<String>>,
}

#[derive(Deserialize)]
struct WireList {
    orgs: Vec<WireOrg>,
    #[serde(default)]
    node: Option<WireNode>,
    #[serde(default)]
    requests: Option<Vec<WireRequest>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireRequest {
    #[serde(default)]
    public_key: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct WireNode {
    #[serde(default)]
    command: Option<serde_json::Value>,
}

#[derive(Deserialize)]
struct WireOrg {
    org: String,
    devices: Vec<WireDevice>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireDevice {
    #[serde(default)]
    public_key: Option<serde_json::Value>,
    #[serde(default)]
    label: Option<serde_json::Value>,
}

/// A device's label as a person reads it: a string with something in it, its hidden characters shown.
fn label_text(label: &serde_json::Value) -> Option<String> {
    let text = label.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

impl DeviceListing {
    /// The listing in a 200 answer: an answer with no `orgs`, or an org with no name or no `devices`, is not a device
    /// list. A device that gives no key is left out, and so is its label.
    pub(crate) fn read(value: serde_json::Value) -> Result<Self> {
        let list: WireList = serde_json::from_value(value).map_err(|_| Error::InvalidResponse)?;
        let orgs = list
            .orgs
            .into_iter()
            .map(|org| {
                let with_keys: Vec<(String, Option<String>)> = org
                    .devices
                    .into_iter()
                    .filter_map(|device| {
                        let key = device.public_key?.as_str().map(str::to_owned)?;
                        Some((key, device.label.as_ref().and_then(label_text)))
                    })
                    .collect();
                ListedOrg {
                    org: org.org,
                    keys: with_keys.iter().map(|(key, _)| key.clone()).collect(),
                    labels: with_keys
                        .into_iter()
                        .filter_map(|(_, label)| label)
                        .collect(),
                }
            })
            .collect();
        let node_command = list
            .node
            .and_then(|node| node.command)
            .and_then(|command| command.as_str().map(str::trim).map(str::to_owned))
            .filter(|command| !command.is_empty());
        // A request that gives no readable key is left out; the list as a whole is still the node's.
        let requests = list.requests.map(|requests| {
            requests
                .into_iter()
                .filter_map(|request| request.public_key?.as_str().map(str::to_owned))
                .collect()
        });
        Ok(Self {
            orgs,
            node_command,
            requests,
        })
    }
}

/// What the node says it kept of a request: the key and the device id it would give the device.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RequestKept {
    pub public_key: String,
    pub device_id: String,
}

/// What came of the post of a request to add a device.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RequestAnswer {
    /// The node kept the request, as asked for this key.
    Kept(RequestKept),
    /// The sign-in is gone: the sign-in is mended first.
    SignInGone,
    /// An org of the account has removed a device with this key, and a removed device's key is never added again
    /// (409 `deviceKeyRevoked`): the device makes a new key.
    KeyRevoked,
    /// The node refused the request, with its reason (400, 403, any other 4xx).
    Refused(Option<String>),
    /// The node did not answer, answered with a server error, or answered a success in words that cannot be read.
    NotAnswering,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WireKept {
    public_key: String,
    device_id: String,
}

/// The answer to a post of a request, from its status and body.
pub(crate) fn request_answer(status: u16, body: &[u8]) -> RequestAnswer {
    match status {
        200 => match serde_json::from_slice::<WireKept>(body) {
            Ok(kept) => RequestAnswer::Kept(RequestKept {
                public_key: kept.public_key,
                device_id: kept.device_id,
            }),
            Err(_) => RequestAnswer::NotAnswering,
        },
        401 => RequestAnswer::SignInGone,
        409 if code(body).as_deref() == Some("deviceKeyRevoked") => RequestAnswer::KeyRevoked,
        400..=499 => RequestAnswer::Refused(reason(body)),
        _ => RequestAnswer::NotAnswering,
    }
}
