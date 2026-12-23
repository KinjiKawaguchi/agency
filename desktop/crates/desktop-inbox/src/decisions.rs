//! The decisions in the making: one box for each request the person has opened, kept while the inbox is read again.
//! The steps of a decision are `desktop_decide::Deciding`'s; this keeps the boxes, and tells each one what a read of
//! the inbox found.
use crate::{Detail, InboxData, ItemKey};
use agency_proto::EnvelopeId;
use desktop_client::decision_log::LoggedState;
use desktop_decide::{Decidable, Deciding, Draft, SendFailure, Stage};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct Decisions {
    boxes: BTreeMap<ItemKey, Deciding>,
}

impl Decisions {
    pub fn get(&self, key: &ItemKey) -> Option<&Deciding> {
        self.boxes.get(key)
    }

    /// No request has a box.
    pub fn is_empty(&self) -> bool {
        self.boxes.is_empty()
    }

    /// The person opened the request. Its box shows the explanation as it is now, with what was written there kept; a
    /// box in the middle of a send is left as it is, so that opening the request again does not lose the send.
    pub fn opened(&self, key: &ItemKey, decidable: Decidable) -> Self {
        let kept = match self.boxes.get(key) {
            Some(existing) if is_in_flight(existing.stage()) => return self.clone(),
            Some(existing) => existing.draft().clone(),
            None => Draft::default(),
        };
        self.with(key, Deciding::new(decidable, kept))
    }

    /// One step of the box of `key`, taken as `step` says; nothing when the request has no box.
    pub fn step(&self, key: &ItemKey, step: impl FnOnce(Deciding) -> Deciding) -> Self {
        match self.boxes.get(key) {
            Some(deciding) => self.with(key, step(deciding.clone())),
            None => self.clone(),
        }
    }

    /// The box of `key` sent a decision that the log held has not heard of, while it still tells of a refusal: that
    /// refusal is older than the send, so the box stays sent when the request is opened again.
    pub fn is_ahead_of_log(&self, key: &ItemKey, data: &InboxData) -> bool {
        let Some(Stage::Sent(id)) = self.get(key).map(Deciding::stage) else {
            return false;
        };
        let is_refusal_told = matches!(
            data.detail(key),
            Some(Detail::Request(detail)) if matches!(detail.row.decision, Some(LoggedState::Refused { .. }))
        );
        is_refusal_told
            && data
                .log()
                .is_some_and(|log| log.state_of(&String::from(id.clone())).is_none())
    }

    /// Every box is told what a read of the inbox found of its request. A box that is over (sent, or its request
    /// gone) is dropped once its request is no longer listed. A sent one whose own envelope the log says the team
    /// refused is empty again: the request is still open.
    pub fn after_read(&self, data: &InboxData) -> Self {
        let boxes = self
            .boxes
            .iter()
            .filter_map(|(key, deciding)| {
                let detail = match data.detail(key) {
                    Some(Detail::Request(detail)) => Some(detail),
                    _ => None,
                };
                let is_refused = |id: &EnvelopeId| {
                    matches!(
                        data.log()
                            .and_then(|log| log.state_of(&String::from(id.clone()))),
                        Some(LoggedState::Refused { .. })
                    )
                };
                let now = detail.and_then(|detail| detail.decidable());
                let is_listed = now.is_some();
                let next = match (deciding.stage(), &now) {
                    (Stage::Sent(id), Some(now)) if is_refused(id) => {
                        Deciding::new(now.clone(), Draft::default())
                    }
                    _ => deciding.clone().read(now),
                };
                let is_over = matches!(next.stage(), Stage::Gone | Stage::Sent(_));
                (is_listed || !is_over).then(|| (key.clone(), next))
            })
            .collect();
        Self { boxes }
    }

    /// The boxes whose decision is signed and has no final answer, each as a kept one: what a new inbox of the same
    /// account begins with, so that a new sign-in signs no second decision. A post under way counts as not answered,
    /// since its answer comes to the inbox that is gone.
    pub fn unresolved(&self) -> Self {
        let boxes = self
            .boxes
            .iter()
            .filter(|(_, deciding)| {
                matches!(
                    deciding.stage(),
                    Stage::Signed(_) | Stage::Sending(_) | Stage::Kept(_)
                )
            })
            .map(|(key, deciding)| {
                let posted = deciding.clone().sending().0;
                (key.clone(), posted.sent(Err(SendFailure::Other)))
            })
            .collect();
        Self { boxes }
    }

    fn with(&self, key: &ItemKey, deciding: Deciding) -> Self {
        let mut boxes = self.boxes.clone();
        boxes.insert(key.clone(), deciding);
        Self { boxes }
    }
}

/// A send has begun and has not ended: a decision is shown, prepared, being signed, signed or being sent.
fn is_in_flight(stage: &Stage) -> bool {
    !matches!(
        stage,
        Stage::Reviewing { .. } | Stage::Held | Stage::Gone | Stage::Sent(_)
    )
}
