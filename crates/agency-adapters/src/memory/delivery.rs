//! A delivery source (`DeliverySource`) that answers what a test sets.
use agency_core::config::DeliverySite;
use agency_core::delivery::DeliveryFacts;
use agency_core::ports::{DeliveryError, DeliverySource};
use agency_proto::clock::OffsetDateTime;
use async_trait::async_trait;
use std::sync::{Arc, Mutex};

/// What a `MemoryDelivery` answers, and what it was asked.
#[derive(Default, Debug)]
pub struct MemoryDeliveryState {
    /// The facts it answers; the reason it fails with; `None` fails as GitHub being unavailable.
    pub facts: Option<Result<DeliveryFacts, String>>,
    /// The site (the host and the repositories) and the start of the period of each read.
    pub asked: Vec<(DeliverySite, OffsetDateTime)>,
    /// How long a read takes (GitHub is slow): it answers after this.
    pub delay: std::time::Duration,
    /// How old it says the facts it answers are, when set.
    pub age: Option<std::time::Duration>,
}

/// A source of delivery facts that answers from memory.
#[derive(Clone, Default)]
pub struct MemoryDelivery(pub Arc<Mutex<MemoryDeliveryState>>);

#[async_trait]
impl DeliverySource for MemoryDelivery {
    async fn facts(
        &self,
        site: &DeliverySite,
        since: OffsetDateTime,
    ) -> Result<DeliveryFacts, DeliveryError> {
        let delay = {
            let mut state = self
                .0
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            state.asked.push((site.clone(), since));
            state.delay
        };
        if !delay.is_zero() {
            tokio::time::sleep(delay).await;
        }
        let state = self
            .0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        match &state.facts {
            Some(Ok(facts)) => Ok(DeliveryFacts {
                age: state.age.or(facts.age),
                ..facts.clone()
            }),
            Some(Err(reason)) => Err(DeliveryError(reason.clone())),
            None => Err(DeliveryError("GitHub did not answer the request".into())),
        }
    }
}
