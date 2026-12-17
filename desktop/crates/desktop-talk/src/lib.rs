//! App-owned talk state: what the app keeps of the agents its account may talk to and of the conversations it has
//! read. No GPUI, credentials, signing or network scheduling. The home node works out what is last, what is unread
//! and where a message is; this crate decides only what the app does with those answers, and works none of them out.
mod access;
mod agents;
mod answers;
mod composer;
mod custody;
mod draft;
mod notices;
mod pages;
mod read_mark;
mod refusal;
mod rows;
mod send;
mod sent;
mod thread;

pub use access::{Access, ListVersion, Place, Refresh, Talk};
pub use agents::{
    AgentFilter, Counts, TeamChoice, counts, filter_agents, team_choices, total_unread,
};
pub use answers::post_answer;
pub use composer::Composer;
pub use custody::{CustodyNote, custody_note};
pub use draft::{Draft, DraftRefusal, MOST_CHARACTERS};
pub use notices::{
    NewReply, ReplyNotice, ReplyReadings, conversations_ended, conversations_to_read, reply_notice,
};
pub use pages::{Page, pages};
pub use read_mark::{Outcome, ReadMarks, mark_outcome};
pub use refusal::{Refusal, RuntimeReason, refusal_of, refusal_sentence};
pub use rows::{LastLine, Summary, last_line, state_words, summary, unread_badge};
pub use send::{Effect, Failure, PostAnswer, Sending, Taken, Unposted, Unsigned};
pub use sent::{SentMessage, SentMessages};
pub use thread::{
    AWAITING_INTERVAL, MessageLine, QUIET_INTERVAL, SHOWN_AT_FIRST, Shown, message_line,
    message_line_words, newest_entry_id, read_interval, shown,
};
