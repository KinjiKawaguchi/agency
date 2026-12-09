//! What the app reads of its account's devices and what the node answers to a request to add one (protocol, "Devices"):
//! `GET /api/devices` and `POST /api/devices/requests`.
//!
//! Only what pairing decides on is read: the public key of each listed device by org, and the key and device id of the
//! request the node kept. Every other field is left unread, so a field a newer node adds to a device or a request
//! changes nothing, and a device whose key cannot be read is one the app cannot be. A value the node does not give is
//! not stood in for.
use crate::refusal::{code, reason};
use crate::{Error, Result};
use serde::Deserialize;

/// The keys of the devices one org lists for the account, as the node wrote them.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListedOrg {
    pub org: String,
    pub keys: Vec<String>,
}

/// The account's devices by org.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeviceListing {
    pub orgs: Vec<ListedOrg>,
}

#[derive(Deserialize)]
struct WireList {
    orgs: Vec<WireOrg>,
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
}

impl DeviceListing {
    /// The listing in a 200 answer: an answer with no `orgs`, or an org with no name or no `devices`, is not a device
    /// list. A device that gives no key is left out.
    pub(crate) fn read(value: serde_json::Value) -> Result<Self> {
        let list: WireList = serde_json::from_value(value).map_err(|_| Error::InvalidResponse)?;
        let orgs = list
            .orgs
            .into_iter()
            .map(|org| ListedOrg {
                org: org.org,
                keys: org
                    .devices
                    .into_iter()
                    .filter_map(|device| device.public_key?.as_str().map(str::to_owned))
                    .collect(),
            })
            .collect();
        Ok(Self { orgs })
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
