//! The decisions in the making: one box for each request the person has opened, kept while the inbox is read again.
//! The steps of a decision are `desktop_decide::Deciding`'s; this keeps the boxes, and tells each one what a read of
//! the inbox found.
use crate::{Detail, InboxData, ItemKey};
use agency_proto::{Envelope, EnvelopeId, Signed};
use desktop_client::decision_log::LoggedState;
use desktop_decide::{Decidable, Deciding, Draft, SendFailure, Stage};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct Decisions {
    boxes: BTreeMap<ItemKey, Deciding>,
    /// The envelopes that the person gave up: one that is still kept somewhere takes no box again.
    given_up: Vec<EnvelopeId>,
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

    /// The person gives up the kept decision of `key` (`Deciding::decide_anew`), with the envelope that is given up; nothing where
    /// none is kept.
    pub fn giving_up(&self, key: &ItemKey) -> (Self, Option<EnvelopeId>) {
        let Some(deciding) = self.boxes.get(key) else {
            return (self.clone(), None);
        };
        let (deciding, id) = deciding.clone().decide_anew();
        let decisions = self.with(key, deciding);
        let given_up = [decisions.given_up.as_slice(), id.as_slice()].concat();
        (
            Self {
                given_up,
                ..decisions
            },
            id,
        )
    }

    /// The envelopes that the person gave up.
    pub fn given_up(&self) -> &[EnvelopeId] {
        &self.given_up
    }

    /// The same step of every box.
    pub fn each(&self, step: impl Fn(Deciding) -> Deciding) -> Self {
        self.each_where(|_| true, step)
    }

    /// The same step of each box whose request is one that `is_meant`; the others are as they were.
    pub fn each_where(
        &self,
        is_meant: impl Fn(&ItemKey) -> bool,
        step: impl Fn(Deciding) -> Deciding,
    ) -> Self {
        let boxes = self
            .boxes
            .iter()
            .map(|(key, deciding)| {
                let deciding = deciding.clone();
                let next = if is_meant(key) {
                    step(deciding)
                } else {
                    deciding
                };
                (key.clone(), next)
            })
            .collect();
        Self {
            boxes,
            given_up: self.given_up.clone(),
        }
    }

    /// Each request a read lists whose box holds nothing signed gets back the decision kept for it from before: a kept
    /// one, sent again only when the person says. What was written in the box is set aside, and not lost. One that the person
    /// gave up stays given up.
    pub fn restored(&self, kept: &[Signed<Envelope>], data: &InboxData) -> Self {
        kept.iter().fold(self.clone(), |decisions, document| {
            match data.answered_by(&document.body) {
                Some((key, decidable))
                    if decisions.gives_way(&key) && !self.given_up.contains(&document.body.id) =>
                {
                    let kept = Deciding::kept(decidable, document.clone());
                    let kept = match decisions.get(&key) {
                        Some(open) => kept.in_place_of(open),
                        None => kept,
                    };
                    decisions.with(&key, kept)
                }
                _ => decisions,
            }
        })
    }

    /// Nothing in the box of `key` is signed or under way, so that a kept decision takes its place: the request has no
    /// box, or one that another decision could still be signed in.
    fn gives_way(&self, key: &ItemKey) -> bool {
        self.get(key).is_none_or(|deciding| {
            let stage = deciding.stage();
            !is_in_flight(stage)
                && !matches!(
                    stage,
                    Stage::Sent {
                        is_comment: false,
                        ..
                    }
                )
        })
    }

    /// The box of `key` sent a decision that the log held does not know, or no read of the log has succeeded: nothing
    /// says yet what became of it, so the box stays sent when the request is opened again. A comment decides nothing,
    /// so its box is offered again whatever the log holds.
    pub fn is_ahead_of_log(&self, key: &ItemKey, data: &InboxData) -> bool {
        let Some(Stage::Sent {
            id,
            is_comment: false,
        }) = self.get(key).map(Deciding::stage)
        else {
            return false;
        };
        data.log()
            .and_then(|log| log.state_of(id.as_str()))
            .is_none()
    }

    /// Every box is told what a read of the inbox found of its request. A box that is over (sent, or its request
    /// gone) is dropped once its request is no longer listed. A sent one whose own envelope the log says the team
    /// refused is empty again: the request is still open. A kept one whose envelope the log knows has its answer.
    pub fn after_read(&self, data: &InboxData) -> Self {
        let boxes = self
            .boxes
            .iter()
            .filter_map(|(key, deciding)| {
                let detail = match data.detail(key) {
                    Some(Detail::Request(detail)) => Some(detail),
                    _ => None,
                };
                let logged = |id: &EnvelopeId| data.log().and_then(|log| log.state_of(id.as_str()));
                let is_refused =
                    |id: &EnvelopeId| matches!(logged(id), Some(LoggedState::Refused { .. }));
                let now = detail.and_then(|detail| detail.decidable());
                let is_listed = now.is_some();
                let next = match (deciding.stage(), &now) {
                    (Stage::Sent { id, .. }, Some(now)) if is_refused(id) => {
                        // What the person read stays what they read: a changed explanation holds the box.
                        Deciding::new(now.clone(), deciding.draft().clone())
                            .in_place_of(deciding)
                            .read(Some(now.clone()))
                    }
                    (Stage::Kept(document), _) if logged(&document.body.id).is_some() => {
                        let answer = if is_refused(&document.body.id) {
                            Err(SendFailure::Refused)
                        } else {
                            Ok(())
                        };
                        deciding.clone().sending().0.sent(answer).read(now)
                    }
                    _ => deciding.clone().read(now),
                };
                let is_over = matches!(next.stage(), Stage::Gone | Stage::Sent { .. });
                (is_listed || !is_over).then(|| (key.clone(), next))
            })
            .collect();
        Self {
            boxes,
            given_up: self.given_up.clone(),
        }
    }

    /// The boxes whose decision is signed and has no final answer, each as a kept one: what a new inbox of the same
    /// account begins with, so that a new sign-in signs no second decision. A post under way counts as not answered,
    /// since its answer comes to the inbox that is gone. What was given up stays so there.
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
        Self {
            boxes,
            given_up: self.given_up.clone(),
        }
    }

    fn with(&self, key: &ItemKey, deciding: Deciding) -> Self {
        let mut boxes = self.boxes.clone();
        boxes.insert(key.clone(), deciding);
        Self {
            boxes,
            given_up: self.given_up.clone(),
        }
    }
}

/// A send has begun and has not ended: a decision is shown, prepared, being signed, signed or being sent.
fn is_in_flight(stage: &Stage) -> bool {
    !matches!(
        stage,
        Stage::Reviewing { .. } | Stage::Held | Stage::Gone | Stage::Sent { .. }
    )
}
