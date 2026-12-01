//! The oldest app release this node serves on each platform (`oldestApp` in `config.json`; docs/compatibility.md,
//! "Node and apps"; agency#1092). The owner sets it, reading which releases connect in `agency status`, when a
//! breaking Client API change needs one; until then it is empty, and discovery says nothing of it. A platform or a
//! version that does not read stops the node at start (`check`), with what is wrong, as a setting out of range does.
use agency_proto::client_version::{is_older, is_version, Platform};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// For each platform (`Platform::ALL`), the oldest release served, as `MAJOR.MINOR.PATCH`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct AppFloor(BTreeMap<String, String>);

impl AppFloor {
    /// Whether every platform is one and every release is `MAJOR.MINOR.PATCH`; else what is wrong, naming the setting.
    pub fn check(&self) -> Result<(), String> {
        for (platform, version) in &self.0 {
            if Platform::parse(platform).is_none() {
                return Err(format!(
                    "oldestApp names {platform}, which is no platform ({})",
                    Platform::names()
                ));
            }
            if !is_version(version) {
                return Err(format!(
                    "oldestApp gives {platform} {version}, which is not MAJOR.MINOR.PATCH"
                ));
            }
        }
        Ok(())
    }
}

impl AppFloor {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The floor as discovery says it (`About::oldest_app`): `None` while it is empty, and while it does not pass
    /// `check`. A node checks it at start, but takes up a `config.json` edited by hand while it runs, and an app is
    /// never told a floor that does not read; `agency status` says what is wrong with it.
    pub fn for_discovery(&self) -> Option<BTreeMap<String, String>> {
        (!self.0.is_empty() && self.check().is_ok()).then(|| self.0.clone())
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
        let floor = AppFloor(map);
        floor.check().map(|()| floor)
    }

    #[test]
    fn a_floor_names_known_platforms_with_exact_versions() {
        assert!(floor(&[("ios", "0.4.0"), ("macos", "0.10.2")]).is_ok());
        assert!(floor(&[("windows", "1.0.0"), ("linux", "1.0.1")]).is_ok());
        let unknown = floor(&[("desktop", "1.0.0")]).unwrap_err();
        assert!(unknown.contains("no platform"), "{unknown}");
        assert!(
            unknown.contains("windows, linux"),
            "names them all: {unknown}"
        );
        for bad in ["0.4", "0.4.0.1", "v0.4.0", "0.4.x", "1234567.0.0"] {
            assert!(floor(&[("ios", bad)]).is_err(), "{bad}");
        }
        let read: AppFloor = serde_json::from_str(r#"{ "ios": "0.4" }"#).unwrap();
        let said = read.check().unwrap_err();
        assert!(
            said.contains("oldestApp"),
            "checked at start, naming the setting: {said}"
        );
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
