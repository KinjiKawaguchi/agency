//! App-owned talk state: what the app keeps of the agents its account may talk to and of the conversations it has
//! read. No GPUI, credentials, signing or network scheduling. The home node works out what is last, what is unread
//! and where a message is; this crate decides only what the app does with those answers, and works none of them out.
mod access;
mod agents;
mod custody;
mod pages;
mod read_mark;
mod rows;

pub use access::{Access, ListVersion, Place, Refresh, Talk};
pub use agents::{
    AgentFilter, Counts, TeamChoice, counts, filter_agents, team_choices, total_unread,
};
pub use custody::{CustodyNote, custody_note};
pub use pages::{Page, pages};
pub use read_mark::{Outcome, ReadMarks};
pub use rows::{LastLine, Summary, last_line, state_words, summary, unread_badge};
