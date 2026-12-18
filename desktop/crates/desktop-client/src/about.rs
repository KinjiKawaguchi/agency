use crate::{ClientIdentity, Error, Platform, Result, identity::CLIENT_API};
use serde_json::Value;
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Compatibility {
    Compatible,
    UpdateApp,
    UpdateNode,
}

impl Compatibility {
    pub(crate) fn require_compatible(self) -> Result<()> {
        match self {
            Self::Compatible => Ok(()),
            Self::UpdateApp => Err(Error::UpdateApp),
            Self::UpdateNode => Err(Error::UpdateNode),
        }
    }
}

/// The most capability names a node's discovery may list. A node lists one for each feature added since the first
/// release, so the bound is far above that count: it stops an answer of any size, never a node that grows.
pub const MAX_CAPABILITIES: usize = 512;

/// Only understood discovery fields decide compatibility, as in the Apple app.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct About {
    capabilities: BTreeSet<String>,
    client_api: Option<(u32, u32)>,
    oldest_app: BTreeMap<String, String>,
}

impl About {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let value: Value = serde_json::from_slice(bytes).map_err(|_| Error::InvalidResponse)?;
        if !value.is_object() {
            return Err(Error::InvalidResponse);
        }
        let capabilities: Vec<String> = serde_json::from_value(
            value
                .get("capabilities")
                .cloned()
                .ok_or(Error::InvalidResponse)?,
        )
        .map_err(|_| Error::InvalidResponse)?;
        if capabilities.len() > MAX_CAPABILITIES
            || capabilities.iter().any(|name| {
                name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control)
            })
        {
            return Err(Error::InvalidResponse);
        }
        let client_api = value.pointer("/contracts/clientApi").and_then(api_range);
        let oldest_app = value
            .get("oldestApp")
            .and_then(Value::as_object)
            .into_iter()
            .flatten()
            .filter_map(|(platform, value)| Some((platform.clone(), value.as_str()?.to_owned())))
            .collect();
        Ok(Self {
            capabilities: capabilities.into_iter().collect(),
            client_api,
            oldest_app,
        })
    }

    pub fn has_capability(&self, name: &str) -> bool {
        self.capabilities.contains(name)
    }

    pub fn check(&self, identity: &ClientIdentity) -> Compatibility {
        self.check_for(identity.platform(), identity.version())
    }

    pub fn check_for(&self, platform: Platform, version: &str) -> Compatibility {
        if let Some((oldest, current)) = self.client_api {
            if CLIENT_API < oldest {
                return Compatibility::UpdateApp;
            }
            if CLIENT_API > current {
                return Compatibility::UpdateNode;
            }
        }
        let floor = self.oldest_app.get(platform.name());
        if floor.is_some_and(|floor| is_older(version, floor)) {
            return Compatibility::UpdateApp;
        }
        Compatibility::Compatible
    }
}

fn api_range(value: &Value) -> Option<(u32, u32)> {
    let oldest = u32::try_from(value.get("oldest")?.as_u64()?).ok()?;
    let current = u32::try_from(value.get("current")?.as_u64()?).ok()?;
    Some((oldest, current))
}

fn version_numbers(value: &str) -> Option<Vec<u32>> {
    if value.len() > 64 {
        return None;
    }
    value
        .split('.')
        .map(|part| {
            if !(1..=9).contains(&part.len()) || !part.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            part.parse().ok()
        })
        .collect()
}

fn is_older(version: &str, floor: &str) -> bool {
    let (Some(own), Some(floor)) = (version_numbers(version), version_numbers(floor)) else {
        return false;
    };
    (0..own.len().max(floor.len()))
        .map(|index| {
            own.get(index)
                .unwrap_or(&0)
                .cmp(floor.get(index).unwrap_or(&0))
        })
        .find(|order| *order != Ordering::Equal)
        == Some(Ordering::Less)
}
