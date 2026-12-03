//! App-owned inbox state. No GPUI, credentials, signing or network scheduling.
mod adapter;
mod filters;
mod identity;
mod list;
mod state;

pub use adapter::{Content, Group, InboxData, Row};
pub use filters::{Excerpt, Filters, Scope, highlights};
pub use identity::{AccountKey, AuthorKey, ItemKey, OrgKey, TeamKey};
pub use list::{Failure, List, Nothing, Summary};
pub use state::{Inbox, ReadStatus, Refresh};
