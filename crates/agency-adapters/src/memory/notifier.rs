//! A journal that keeps nothing, and notifiers (`Notifier`) that send nothing or record what they were asked to send.
use agency_core::ports::{Journal, Notifier};
use agency_core::push::{Notice, PushError};
use agency_core::web_push::WebSubscription;
use agency_proto::client::{PushToken, VapidKey};
use async_trait::async_trait;
use std::sync::{Arc, Mutex};

/// Writes nothing: the log of a node that is not kept.
pub struct NoJournal;

impl Journal for NoJournal {
    fn info(&self, _event: &str, _line: &str) {}
}

/// Sends nothing: the notifier of a node without an APNs key.
pub struct NoNotifier;

#[async_trait]
impl Notifier for NoNotifier {
    async fn send(&self, _token: &PushToken, _notice: &Notice) -> Result<(), PushError> {
        Ok(())
    }
}

/// A notifier that records what it was asked to send. Tokens in `gone` answer like an unregistered
/// device; with `failing`, every send fails.
#[derive(Default, Debug)]
pub struct MemoryNotifierState {
    pub sent: Vec<(String, Notice)>,
    /// The tokens that were asked to read the desk (a push with no alert).
    pub desk_changed: Vec<String>,
    /// How many times a wake was tried, those that failed included.
    pub desk_attempts: usize,
    pub gone: Vec<String>,
    pub failing: bool,
    /// Tokens and subscription ids whose sends fail (not gone: a push service having a bad minute); the others are taken.
    pub refusing: Vec<String>,
    /// The VAPID key of a node with Web Push; none for a node without it.
    pub web_key: Option<VapidKey>,
    /// What was sent to browser subscriptions: the subscription's id and the notice.
    pub sent_web: Vec<(String, Notice)>,
}

#[derive(Clone, Default)]
pub struct MemoryNotifier(pub Arc<Mutex<MemoryNotifierState>>);

#[async_trait]
impl Notifier for MemoryNotifier {
    async fn send(&self, token: &PushToken, notice: &Notice) -> Result<(), PushError> {
        let mut state = self
            .0
            .lock()
            .map_err(|_| PushError::Failed("the memory notifier is poisoned".into()))?;
        if state.failing || state.refusing.contains(&token.token) {
            return Err(PushError::Failed("APNs did not answer".into()));
        }
        if state.gone.contains(&token.token) {
            return Err(PushError::Gone);
        }
        state.sent.push((token.token.clone(), notice.clone()));
        Ok(())
    }

    async fn send_desk_changed(&self, token: &PushToken) -> Result<(), PushError> {
        let mut state = self
            .0
            .lock()
            .map_err(|_| PushError::Failed("the memory notifier is poisoned".into()))?;
        state.desk_attempts += 1;
        if state.failing {
            return Err(PushError::Failed("APNs did not answer".into()));
        }
        if state.gone.contains(&token.token) {
            return Err(PushError::Gone);
        }
        state.desk_changed.push(token.token.clone());
        Ok(())
    }

    fn web_push_key(&self) -> Option<VapidKey> {
        self.0.lock().ok()?.web_key.clone()
    }

    fn web_push_check_keys(&self, p256dh: &str, auth: &str) -> Result<(), String> {
        crate::web_push::check_keys(p256dh, auth)
    }

    async fn send_web(
        &self,
        subscription: &WebSubscription,
        notice: &Notice,
    ) -> Result<(), PushError> {
        let mut state = self
            .0
            .lock()
            .map_err(|_| PushError::Failed("the memory notifier is poisoned".into()))?;
        if state.failing || state.refusing.contains(&subscription.id) {
            return Err(PushError::Failed("a push service did not answer".into()));
        }
        if state.gone.contains(&subscription.id) {
            return Err(PushError::Gone);
        }
        state
            .sent_web
            .push((subscription.id.clone(), notice.clone()));
        Ok(())
    }
}
