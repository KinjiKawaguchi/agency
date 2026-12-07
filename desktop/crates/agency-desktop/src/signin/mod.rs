//! The desktop app's sign-in: the bridge to the platform's secret store and browser, one sign-in run on a thread
//! of its own, and the screen that shows it.
mod bridge;
#[cfg(test)]
pub(crate) mod fake;
mod run;
mod view;

pub use bridge::{Bridge, System};
pub use view::{SignInView, SignedIn};
