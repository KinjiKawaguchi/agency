//! What kind of client a device is, for the icon beside its label (docs/protocol.md, "What a device is, for the eye").
//! It is what the client said of itself and is not proven: no rule reads it.
use crate::client_version::Platform;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A word a client does not know is shown as a device of an unknown kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum DeviceClient {
    Browser,
    /// The app on an iPhone or iPad.
    Ios,
    Macos,
    Android,
    /// The desktop app.
    Windows,
    /// The desktop app.
    Linux,
}

impl From<Platform> for DeviceClient {
    fn from(platform: Platform) -> Self {
        match platform {
            Platform::Ios => Self::Ios,
            Platform::Macos => Self::Macos,
            Platform::Android => Self::Android,
            Platform::Windows => Self::Windows,
            Platform::Linux => Self::Linux,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_app_is_named_by_the_word_its_header_uses() {
        for platform in Platform::ALL {
            let word = serde_json::to_value(DeviceClient::from(platform)).unwrap();
            assert_eq!(word, platform.name());
        }
        assert_eq!(
            serde_json::to_value(DeviceClient::Browser).unwrap(),
            "browser"
        );
    }
}
