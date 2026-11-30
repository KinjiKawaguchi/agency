//! The oldest app release this node serves on each platform (`oldestApp` in `config.json`; docs/compatibility.md,
//! "Node and apps"; agency#1092). The owner sets it, reading which releases connect in `agency status`, when a
//! breaking Client API change needs one; until then it is empty, and discovery says nothing of it. It is read
//! strictly, as all of `config.json` is: a platform or a version that does not read stops the node at start.
use agency_proto::client_version::{is_older, is_version, Platform};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// For each platform (`ios`, `macos`, `android`), the oldest release served, as `MAJOR.MINOR.PATCH`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    try_from = "BTreeMap<String, String>",
    into = "BTreeMap<String, String>"
)]
pub struct AppFloor(BTreeMap<String, String>);

impl TryFrom<BTreeMap<String, String>> for AppFloor {
    type Error = String;

    fn try_from(floor: BTreeMap<String, String>) -> Result<Self, Self::Error> {
        for (platform, version) in &floor {
            if Platform::parse(platform).is_none() {
                return Err(format!(
                    "oldestApp names {platform}, which is no platform (ios, macos, android)"
                ));
            }
            if !is_version(version) {
                return Err(format!(
                    "oldestApp gives {platform} {version}, which is not MAJOR.MINOR.PATCH"
                ));
            }
        }
        Ok(Self(floor))
    }
}

impl From<AppFloor> for BTreeMap<String, String> {
    fn from(floor: AppFloor) -> Self {
        floor.0
    }
}

impl AppFloor {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The floor as discovery says it (`About::oldest_app`): `None` while it is empty.
    pub fn for_discovery(&self) -> Option<BTreeMap<String, String>> {
        (!self.0.is_empty()).then(|| self.0.clone())
    }

    /// The oldest release served on `platform`, if the floor names one.
    pub fn of(&self, platform: &str) -> Option<&str> {
        self.0.get(platform).map(String::as_str)
    }

    /// Whether `version` of `platform` is older than the floor, so this node no longer serves it.
    pub fn is_below(&self, platform: &str, version: &str) -> bool {
        self.of(platform)
            .is_some_and(|oldest| is_older(version, oldest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn floor(entries: &[(&str, &str)]) -> Result<AppFloor, String> {
        let map: BTreeMap<String, String> = entries
            .iter()
            .map(|(platform, version)| ((*platform).to_owned(), (*version).to_owned()))
            .collect();
        AppFloor::try_from(map)
    }

    #[test]
    fn a_floor_names_known_platforms_with_exact_versions() {
        assert!(floor(&[("ios", "0.4.0"), ("macos", "0.10.2")]).is_ok());
        assert!(floor(&[("windows", "1.0.0")])
            .unwrap_err()
            .contains("no platform"));
        for bad in ["0.4", "0.4.0.1", "v0.4.0", "0.4.x", "1234567.0.0"] {
            assert!(floor(&[("ios", bad)]).is_err(), "{bad}");
        }
        let read: Result<AppFloor, _> = serde_json::from_str(r#"{ "ios": "0.4" }"#);
        assert!(read.is_err(), "refused as config.json is read");
    }

    #[test]
    fn a_release_is_below_the_floor_by_number_not_by_text() {
        let floor = floor(&[("ios", "0.10.0")]).unwrap();
        assert!(floor.is_below("ios", "0.9.9"));
        assert!(!floor.is_below("ios", "0.10.0"));
        assert!(!floor.is_below("ios", "0.11.0"));
        assert!(!floor.is_below("macos", "0.1.0"), "no floor for macos");
        assert_eq!(AppFloor::default().for_discovery(), None);
        assert_eq!(floor.for_discovery().unwrap()["ios"], "0.10.0");
    }
}
