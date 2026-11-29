//! What a node says outside itself: its journal, and the notifications it sends (APNs and Web Push).
use crate::error::Result;
use crate::push::{Notice, PushError};
use crate::web_push::WebSubscription;
use agency_proto::client::{PushToken, VapidKey};
use async_trait::async_trait;

/// The node's log. A caller passes a finished sentence, never a token, an endpoint, a request body or a query.
pub trait Journal: Send + Sync {
    fn info(&self, event: &str, line: &str);
    /// A line for the owner to act on; a journal that has no levels writes it as `info`.
    fn warn(&self, event: &str, line: &str) {
        self.info(event, line);
    }
}

/// Sends a notification to one of the owner's devices: an iPhone through APNs, a browser through its push
/// service. Without a configured key, it sends nothing.
///
/// The decorator that times these sends (`TimedNotifier` in `agency-adapters`) must forward every method,
/// those with a default body too, or the node would run the default instead of the adapter.
#[async_trait]
pub trait Notifier: Send + Sync {
    async fn send(&self, token: &PushToken, notice: &Notice) -> Result<(), PushError>;

    /// The node's VAPID key when Web Push is set up; a node without it has no browser subscriptions.
    fn web_push_key(&self) -> Option<VapidKey> {
        None
    }

    /// Wakes the app on one device so that it reads the owner's desk: a push with no alert and nothing of the
    /// desk in it. A notifier that cannot (no key, or a browser's service) does nothing.
    async fn send_desk_changed(&self, _token: &PushToken) -> Result<(), PushError> {
        Ok(())
    }

    /// Whether the keys of a browser's subscription can be sent to; the reason when they cannot.
    fn web_push_check_keys(&self, _p256dh: &str, _auth: &str) -> Result<(), String> {
        Ok(())
    }

    /// Sends a notification to each of some browsers' subscriptions, the answers in the order of the subscriptions. The
    /// default sends one after another; an adapter that can send to several at once (a push service that is slow must
    /// not hold the others, nor the iPhone's notice) does.
    async fn send_web_many(
        &self,
        subscriptions: &[WebSubscription],
        notice: &Notice,
    ) -> Vec<Result<(), PushError>> {
        let mut answers = Vec::with_capacity(subscriptions.len());
        for subscription in subscriptions {
            answers.push(self.send_web(subscription, notice).await);
        }
        answers
    }

    /// Sends a notification to a browser's subscription.
    async fn send_web(
        &self,
        _subscription: &WebSubscription,
        _notice: &Notice,
    ) -> Result<(), PushError> {
        Err(PushError::Failed("Web Push is not set up".to_owned()))
    }
}
