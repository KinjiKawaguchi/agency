//! The sign-in runs on a thread of its own and waits for the browser there, but the platform's secret store and
//! browser are reached through GPUI's `App`, which only the main thread holds. The bridge sends each call to a task
//! on the main thread and waits, on the calling thread, for its answer. It never holds a token longer than the call.
use desktop_client::signin::{Browser, Credentials, CredentialsError, SignInError};
use futures::{StreamExt, channel::mpsc};
use gpui::{App, AsyncApp, Task};
use std::{sync::mpsc as reply, time::Duration};
use url::Url;

/// How long a call waits for the main thread. A store that needs the person (a locked keyring asking for a
/// password) can take a while, and one that never answers must not hold the sign-in forever.
const ANSWER_WITHIN: Duration = Duration::from_secs(120);

pub(super) type Stored = anyhow::Result<Option<(String, Vec<u8>)>>;

#[cfg(test)]
#[path = "bridge_tests.rs"]
mod tests;

/// What the app reaches through `App`: the system's secret store and browser.
pub trait Platform: 'static {
    fn read(&self, cx: &mut App, name: &str) -> Task<Stored>;
    fn write(
        &self,
        cx: &mut App,
        name: &str,
        user: &str,
        secret: &[u8],
    ) -> Task<anyhow::Result<()>>;
    fn delete(&self, cx: &mut App, name: &str) -> Task<anyhow::Result<()>>;
    fn open(&self, cx: &mut App, url: &str);
}

/// The operating system's, through GPUI.
pub struct System;

impl Platform for System {
    fn read(&self, cx: &mut App, name: &str) -> Task<Stored> {
        cx.read_credentials(name)
    }

    fn write(
        &self,
        cx: &mut App,
        name: &str,
        user: &str,
        secret: &[u8],
    ) -> Task<anyhow::Result<()>> {
        cx.write_credentials(name, user, secret)
    }

    fn delete(&self, cx: &mut App, name: &str) -> Task<anyhow::Result<()>> {
        cx.delete_credentials(name)
    }

    fn open(&self, cx: &mut App, url: &str) {
        cx.open_url(url);
    }
}

/// What a read of the store answers: the user name and the secret kept under the name, if any.
type Kept = Result<Option<(String, Vec<u8>)>, CredentialsError>;

enum Call {
    Read(String, reply::SyncSender<Kept>),
    Write(
        String,
        String,
        Vec<u8>,
        reply::SyncSender<Result<(), CredentialsError>>,
    ),
    Delete(String, reply::SyncSender<Result<(), CredentialsError>>),
    Open(String, reply::SyncSender<()>),
}

/// The calling side: cheap to clone, usable from any thread.
#[derive(Clone)]
pub struct Bridge {
    calls: mpsc::UnboundedSender<Call>,
    answer_within: Duration,
}

impl Bridge {
    /// Starts the main-thread task that answers calls and returns the handle to send them to. The task ends when
    /// the last handle is dropped.
    pub fn serve(platform: impl Platform, cx: &mut App) -> Self {
        Self::serve_within(platform, cx, ANSWER_WITHIN)
    }

    /// The same, with a call that waits for the main thread this long at most.
    pub fn serve_within(platform: impl Platform, cx: &mut App, answer_within: Duration) -> Self {
        let (calls, mut incoming) = mpsc::unbounded();
        cx.spawn(async move |cx: &mut AsyncApp| {
            while let Some(call) = incoming.next().await {
                answer(&platform, call, cx).await;
            }
        })
        .detach();
        Self {
            calls,
            answer_within,
        }
    }

    fn ask<T>(&self, call: impl FnOnce(reply::SyncSender<T>) -> Call) -> Option<T> {
        let (sender, receiver) = reply::sync_channel(1);
        self.calls.unbounded_send(call(sender)).ok()?;
        receiver.recv_timeout(self.answer_within).ok()
    }
}

async fn answer(platform: &impl Platform, call: Call, cx: &mut AsyncApp) {
    match call {
        Call::Read(name, sender) => {
            let task = cx.update(|cx| platform.read(cx, &name));
            sender.send(settled(task).await).ok();
        }
        Call::Write(name, user, secret, sender) => {
            let task = cx.update(|cx| platform.write(cx, &name, &user, &secret));
            sender.send(settled(task).await).ok();
        }
        Call::Delete(name, sender) => {
            let task = cx.update(|cx| platform.delete(cx, &name));
            sender.send(settled(task).await).ok();
        }
        Call::Open(url, sender) => {
            cx.update(|cx| platform.open(cx, &url)).ok();
            sender.send(()).ok();
        }
    }
}

/// What the platform said, or a failure when the app was gone or the platform failed. No reason is carried on.
async fn settled<T>(task: anyhow::Result<Task<anyhow::Result<T>>>) -> Result<T, CredentialsError> {
    match task {
        Ok(task) => task.await.map_err(|_| CredentialsError),
        Err(_) => Err(CredentialsError),
    }
}

impl Credentials for Bridge {
    fn read(&self, name: &str) -> Result<Option<(String, Vec<u8>)>, CredentialsError> {
        self.ask(|sender| Call::Read(name.to_owned(), sender))
            .unwrap_or(Err(CredentialsError))
    }

    fn write(&self, name: &str, user: &str, secret: &[u8]) -> Result<(), CredentialsError> {
        self.ask(|sender| Call::Write(name.to_owned(), user.to_owned(), secret.to_vec(), sender))
            .unwrap_or(Err(CredentialsError))
    }

    fn delete(&self, name: &str) -> Result<(), CredentialsError> {
        self.ask(|sender| Call::Delete(name.to_owned(), sender))
            .unwrap_or(Err(CredentialsError))
    }
}

impl Browser for Bridge {
    /// The system gives no word of whether the browser opened, so an answered call is an opened browser.
    fn open(&self, url: &Url) -> Result<(), SignInError> {
        self.ask(|sender| Call::Open(url.to_string(), sender))
            .ok_or(SignInError::Browser)
    }
}
