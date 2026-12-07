//! The push tokens, retries and subscriptions, and what the node has notified.
use super::{write_json, DataDir};
use crate::strict_read::read_one_strict;
use agency_core::ports::PushStore;
use agency_core::push_retries::Retry;
use agency_core::web_push::WebSubscription;
use agency_core::Result;
use agency_proto::client::PushToken;

impl PushStore for DataDir {
    fn push_tokens(&self) -> Result<Vec<PushToken>> {
        Ok(read_one_strict(&self.0.join("push-tokens.json"))?.unwrap_or_default())
    }

    fn save_push_tokens(&self, tokens: &[PushToken]) -> Result<()> {
        write_json(&self.0.join("push-tokens.json"), tokens)
    }

    fn push_retries(&self) -> Result<Vec<Retry>> {
        Ok(read_one_strict(&self.0.join("push-retries.json"))?.unwrap_or_default())
    }

    fn save_push_retries(&self, retries: &[Retry]) -> Result<()> {
        write_json(&self.0.join("push-retries.json"), retries)
    }

    fn web_subscriptions(&self) -> Result<Vec<WebSubscription>> {
        Ok(read_one_strict(&self.0.join("web-push-subscriptions.json"))?.unwrap_or_default())
    }

    fn save_web_subscriptions(&self, subscriptions: &[WebSubscription]) -> Result<()> {
        write_json(&self.0.join("web-push-subscriptions.json"), subscriptions)
    }

    fn notified(&self) -> Result<Option<Vec<String>>> {
        read_one_strict(&self.0.join("notified.json"))
    }

    fn save_notified(&self, keys: &[String]) -> Result<()> {
        write_json(&self.0.join("notified.json"), keys)
    }

    fn desk_refresh(&self) -> Result<Option<agency_core::push::DeskRefresh>> {
        read_one_strict(&self.0.join("desk-refresh.json"))
    }

    fn save_desk_refresh(&self, state: &agency_core::push::DeskRefresh) -> Result<()> {
        write_json(&self.0.join("desk-refresh.json"), state)
    }
}
