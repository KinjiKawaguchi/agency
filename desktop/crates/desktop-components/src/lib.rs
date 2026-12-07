//! Reusable GPUI compositions. Callers own read policy, words, themes and actions.
mod filter_bar;
pub mod line_break;
mod prose;
mod read_message;

pub use filter_bar::FilterBar;
pub use prose::{Drawn, Prose};
pub use read_message::{ReadMessage, skeleton_bar};

#[cfg(test)]
mod prose_tests;

#[cfg(test)]
mod tests;

#[cfg(test)]
mod filter_bar_tests;
