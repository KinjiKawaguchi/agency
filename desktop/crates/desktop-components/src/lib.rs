//! Reusable GPUI compositions. Callers own read policy, words, themes and actions.
mod read_message;

pub use read_message::{ReadMessage, skeleton_bar};

#[cfg(test)]
mod tests;
