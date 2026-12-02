//! Reusable GPUI compositions. Callers own read policy, words, themes and actions.
mod filter_bar;
mod read_message;

pub use filter_bar::FilterBar;
pub use read_message::{ReadMessage, skeleton_bar};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod filter_bar_tests;
