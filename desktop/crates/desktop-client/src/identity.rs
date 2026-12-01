use crate::{Error, Result};

pub const CLIENT_API: u32 = 1;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Platform {
    Windows,
    Linux,
}

impl Platform {
    pub fn name(self) -> &'static str {
        match self {
            Self::Windows => "windows",
            Self::Linux => "linux",
        }
    }

    fn current() -> Result<Self> {
        if cfg!(target_os = "windows") {
            Ok(Self::Windows)
        } else if cfg!(target_os = "linux") {
            Ok(Self::Linux)
        } else {
            Err(Error::InvalidIdentity)
        }
    }
}

/// The caller supplies its own package version; the platform comes from the build.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClientIdentity {
    platform: Platform,
    version: String,
    build: Option<u64>,
}

impl ClientIdentity {
    pub fn current(version: &str, build: Option<u64>) -> Result<Self> {
        let parts: Vec<_> = version.split('.').collect();
        if parts.len() != 3
            || !parts.iter().all(|part| {
                (1..=6).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_digit())
            })
        {
            return Err(Error::InvalidIdentity);
        }
        Ok(Self {
            platform: Platform::current()?,
            version: version.to_owned(),
            build,
        })
    }

    pub fn platform(&self) -> Platform {
        self.platform
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    pub fn header(&self) -> String {
        let app = format!("{}/{}", self.platform.name(), self.version);
        match self.build {
            Some(build) => format!("{app} ({build})"),
            None => app,
        }
    }
}
