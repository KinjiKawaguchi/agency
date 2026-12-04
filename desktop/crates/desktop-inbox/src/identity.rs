use desktop_client::{Error, NodeOrigin, Result};

/// The selected home node and account, independent of labels and credentials.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct AccountKey {
    origin: String,
    id: String,
}

impl AccountKey {
    pub fn new(origin: &str, id: &str) -> Result<Self> {
        let origin = NodeOrigin::new(origin)?;
        if !valid_account_id(id) {
            return Err(Error::InvalidIdentity);
        }
        Ok(Self {
            origin: origin.text(),
            id: id.to_owned(),
        })
    }

    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn origin(&self) -> &str {
        &self.origin
    }
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct OrgKey {
    pub account: AccountKey,
    pub org: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct TeamKey {
    pub org: OrgKey,
    pub team: String,
}

/// A participant's runtime name is meaningful only in its team.
#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct AuthorKey {
    pub team: TeamKey,
    pub participant: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum ItemKey {
    Request { team: TeamKey, request: String },
    RootChange { org: OrgKey, change: String },
}

impl ItemKey {
    pub fn org(&self) -> &OrgKey {
        match self {
            Self::Request { team, .. } => &team.org,
            Self::RootChange { org, .. } => org,
        }
    }

    pub fn team(&self) -> Option<&TeamKey> {
        match self {
            Self::Request { team, .. } => Some(team),
            Self::RootChange { .. } => None,
        }
    }
}

fn valid_account_id(id: &str) -> bool {
    (1..=40).contains(&id.len())
        && !id.starts_with('-')
        && id
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}
