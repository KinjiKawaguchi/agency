//! App-owned inbox state. No GPUI, credentials, signing or network scheduling.
mod actions;
mod adapter;
mod decidable;
mod decisions;
mod detail;
mod explanation;
mod filters;
mod identity;
mod kept;
pub mod links;
mod list;
mod signin;
mod start;
mod state;
mod steps;
mod time;

pub use actions::{Actions, MAX_TEXT, Primary, characters_over};
pub use adapter::{Content, Group, InboxData, Row};
pub use decisions::Decisions;
pub use detail::{ChangeDetail, Detail, PostLine, Poster, RequestDetail, SHOWN_POSTS};
pub use explanation::{
    Background, Bar, Check, DeltaRow, Effect, Explanation, MOCK_HTML_LIMIT, Part, Term,
    number_text, wide_flags,
};
pub use filters::{Excerpt, Filters, Scope, highlights};
pub use identity::{AccountKey, AuthorKey, ItemKey, OrgKey, TeamKey};
pub use kept::unsettled;
pub use list::{Failure, List, Nothing, Summary};
pub use signin::{Control, SignInFailure, SignInScreen};
pub use start::{
    Start, post_message as post_message_signed_in, read as read_signed_in,
    read_conversation as read_conversation_signed_in, read_me as read_me_signed_in,
    read_talk as read_talk_signed_in, start,
};
pub use state::{Inbox, ReadStatus, Refresh};
pub use steps::Step;
pub use time::{utc_millis, utc_text};
