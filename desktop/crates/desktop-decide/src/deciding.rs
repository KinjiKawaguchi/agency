//! The steps of one decision, from the box to the node. Each step takes the state and gives the next one; a step that
//! does not apply to the current stage gives it back unchanged. The stages are the TLA+ model's
//! (`spec/desktop-deciding/Deciding.tla`): reviewing, confirming, prepared, awaiting presence, signed, sending, sent;
//! a cancel, a refusal and a failure go back to reviewing with what was written, and a notice of why. A decision whose
//! post ended with no final answer is kept: the node may have it, so the same document is what is sent next, and no
//! other one is signed for the request until the node has taken or refused it, or the person gives up one that the app
//! cannot send again.
use crate::complete::{NoDocument, complete};
use crate::prepare::{NotPrepared, Prepared, prepare};
use crate::provider::{Outcome, SignRequest};
use crate::request::{Confirmation, Decidable, Draft, ExplanationKey, SendKind, Signer};
use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Signed};

/// How a signed decision failed to reach the team's node, by kind: never with the node's text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendFailure {
    Unreachable,
    /// The node refused this decision, and refuses it again however often it is sent.
    Refused,
    /// The node refused it because the org it is for does not list the device that signed it: final too, and nothing this
    /// key signs for that org is taken until the app is added there. Other orgs of the account may list it.
    DeviceNotAccepted,
    /// The sign-in is gone: the decision is sent again after a new one.
    SignInGone,
    Other,
}

impl SendFailure {
    /// The node's answer is final: it does not have the decision and never takes this document.
    pub const fn is_final(self) -> bool {
        matches!(self, Self::Refused | Self::DeviceNotAccepted)
    }
}

/// Why the last send made nothing, shown in the box. A cancel is one too, and the screens draw no words for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    NotPrepared(NotPrepared),
    NoDocument(NoDocument),
    /// The node refused the decision.
    Refused,
    /// The node refused it because its org does not list this app: the box offers the page that adds it.
    DeviceNotAccepted,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stage {
    /// The box: the person reads and writes.
    Reviewing {
        notice: Option<Notice>,
    },
    /// The explanation is not the one the person read: nothing is prepared or sent until they read it.
    Held,
    /// The request is no longer open.
    Gone,
    /// The confirmation shows the prepared decision before it is signed.
    Confirming(Prepared),
    Prepared(Prepared),
    /// The provider was asked once and the person's check is awaited. `is_stale` is set when the explanation changed
    /// meanwhile: whatever the provider answers, nothing is sent and the person reads the new one.
    AwaitingPresence {
        prepared: Prepared,
        is_stale: bool,
    },
    Signed(Signed<Envelope>),
    Sending(Signed<Envelope>),
    /// Posted, with no final answer: the node may have it.
    Kept(Signed<Envelope>),
    /// The node took the envelope with this id: a decision, or a comment, which decides nothing and leaves the request
    /// open (protocol.md, "A comment").
    Sent {
        id: EnvelopeId,
        is_comment: bool,
    },
}

/// One decision in the making.
#[derive(Clone, Debug, PartialEq)]
pub struct Deciding {
    decidable: Decidable,
    read: ExplanationKey,
    is_confirmation_forced: bool,
    draft: Draft,
    /// What was written in the box before a decision kept from before took it: given back once that one is answered.
    aside: Draft,
    stage: Stage,
}

impl Deciding {
    /// The box of `decidable`, whose explanation the person is shown now.
    pub fn new(decidable: Decidable, draft: Draft) -> Self {
        Self {
            read: decidable.explanation.clone(),
            decidable,
            is_confirmation_forced: false,
            draft,
            aside: Draft::default(),
            stage: Stage::Reviewing { notice: None },
        }
    }

    /// The box of a request whose decision was kept from before this run: signed, with no final answer known. What was
    /// written is the envelope's, so a refusal gives it back.
    pub fn kept(decidable: Decidable, signed: Signed<Envelope>) -> Self {
        let payload = &signed.body.payload;
        let draft = Draft {
            choice: payload.choice.clone(),
            text: payload.text.clone(),
        };
        Self {
            stage: Stage::Kept(signed),
            ..Self::new(decidable, draft)
        }
    }

    /// The box with `written`, what the person had in it before a kept decision took it, set aside. Nothing of it is
    /// lost: a comment taken leaves it in the box, and a refusal puts it behind the words refused.
    pub fn with_aside(self, written: Draft) -> Self {
        // A box that already shows the signed words holds nothing of its own to give back.
        let aside = if written == self.draft {
            Draft::default()
        } else {
            written
        };
        Self { aside, ..self }
    }

    /// This kept decision in the place of the box `open`: what was written there is set aside, and what the person read
    /// there stays what they read, so that after a refusal a changed explanation still holds the box, and one read but
    /// not confirmed is still confirmed.
    pub fn in_place_of(self, open: &Self) -> Self {
        Self {
            read: open.read.clone(),
            is_confirmation_forced: open.is_confirmation_forced,
            ..self.with_aside(open.draft.clone())
        }
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    pub fn draft(&self) -> &Draft {
        &self.draft
    }

    /// Whether what is kept is a comment, which decides nothing.
    pub fn keeps_comment(&self) -> bool {
        matches!(&self.stage, Stage::Kept(document) if is_comment(&document.body, &self.decidable))
    }

    /// The person changed what they wrote: only while the box is open.
    pub fn edit(self, draft: Draft) -> Self {
        match self.stage {
            Stage::Reviewing { .. } | Stage::Held => Self { draft, ..self },
            _ => self,
        }
    }

    /// The person pressed a send button: the decision is prepared for `signer`'s key, then confirmed when the setting
    /// asks it or the person has read a changed explanation and not confirmed a send since.
    pub fn send(
        self,
        send: SendKind,
        confirmation: Confirmation,
        signer: &Signer,
        id_at: (EnvelopeId, String),
    ) -> Self {
        if !matches!(self.stage, Stage::Reviewing { .. }) {
            return self;
        }
        match prepare(&self.decidable, &self.draft, send, signer, id_at) {
            Err(why) => self.back_to_box(Some(Notice::NotPrepared(why))),
            Ok(prepared) if confirmation == Confirmation::Ask || self.is_confirmation_forced => {
                Self {
                    stage: Stage::Confirming(prepared),
                    ..self
                }
            }
            Ok(prepared) => Self {
                stage: Stage::Prepared(prepared),
                ..self
            },
        }
    }

    /// The person confirmed: only this spends a confirmation that reading a changed explanation asked for, so a
    /// cancel and a send again are confirmed again.
    pub fn confirm(self) -> Self {
        match self.stage {
            Stage::Confirming(prepared) => Self {
                stage: Stage::Prepared(prepared),
                is_confirmation_forced: false,
                ..self
            },
            stage => Self { stage, ..self },
        }
    }

    /// The person cancelled the confirmation, or the key it would be signed with is gone.
    pub fn cancel(self) -> Self {
        match self.stage {
            Stage::Confirming(_) => self.back_to_box(None),
            stage => Self { stage, ..self },
        }
    }

    /// The one request for the provider that a prepared decision gives; none in any other stage, so one send never
    /// asks twice.
    pub fn ask_presence(self) -> (Self, Option<SignRequest>) {
        match self.stage {
            Stage::Prepared(prepared) => {
                let request = SignRequest::of(&prepared);
                let stage = Stage::AwaitingPresence {
                    prepared,
                    is_stale: false,
                };
                (Self { stage, ..self }, Some(request))
            }
            stage => (Self { stage, ..self }, None),
        }
    }

    /// The provider answered. A signature over a stale explanation is dropped and the person reads the new one; any
    /// answer that is no document goes back to the box with what was written, and is not retried.
    pub fn answered(self, outcome: Outcome) -> Self {
        match self.stage {
            Stage::AwaitingPresence { is_stale: true, .. } => Self {
                stage: Stage::Held,
                ..self
            },
            Stage::AwaitingPresence { prepared, .. } => match complete(prepared, outcome) {
                Ok(document) => Self {
                    stage: Stage::Signed(document),
                    ..self
                },
                Err(why) => Self {
                    stage: reviewing(Some(Notice::NoDocument(why))),
                    ..self
                },
            },
            stage => Self { stage, ..self },
        }
    }

    /// A read of the request arrived: `None` when it is no longer open. A changed explanation holds the box and drops
    /// a decision not yet signed; once signed, the decision goes on as it was, a kept one included.
    pub fn read(self, now: Option<Decidable>) -> Self {
        let Some(now) = now else {
            return match self.stage {
                Stage::Signed(_) | Stage::Sending(_) | Stage::Kept(_) | Stage::Sent { .. } => self,
                _ => Self {
                    stage: Stage::Gone,
                    ..self
                },
            };
        };
        let is_changed = now.explanation != self.read;
        let stage = match self.stage {
            Stage::AwaitingPresence { prepared, is_stale } => Stage::AwaitingPresence {
                prepared,
                is_stale: is_stale || is_changed,
            },
            stage @ (Stage::Signed(_)
            | Stage::Sending(_)
            | Stage::Kept(_)
            | Stage::Sent { .. }
            | Stage::Gone) => stage,
            Stage::Held if !is_changed => Stage::Reviewing { notice: None },
            _ if is_changed => Stage::Held,
            stage => stage,
        };
        Self {
            decidable: now,
            stage,
            ..self
        }
    }

    /// The person read the changed explanation: it is the one decisions are made on, and the next send is confirmed.
    pub fn read_explanation(self) -> Self {
        match self.stage {
            Stage::Held => Self {
                read: self.decidable.explanation.clone(),
                is_confirmation_forced: true,
                ..self.back_to_box(None)
            },
            stage => Self { stage, ..self },
        }
    }

    /// The signed document to send to the home node: once when it is signed, and once more each time the person sends a
    /// kept one again, always the same document.
    pub fn sending(self) -> (Self, Option<Signed<Envelope>>) {
        match self.stage {
            Stage::Signed(document) | Stage::Kept(document) => (
                Self {
                    stage: Stage::Sending(document.clone()),
                    ..self
                },
                Some(document),
            ),
            stage => (Self { stage, ..self }, None),
        }
    }

    /// The person gives up a kept decision that the app cannot send again, to decide anew: back in the box as after a
    /// refusal, with what was written and no notice, held if the explanation was rewritten. The id is the envelope's that
    /// is given up, which nothing posts from now on; there is none in any other stage. The caller asks only where the org
    /// no longer lists the key that signed it: the node may have the envelope, and refuses a second decision then.
    pub fn decide_anew(self) -> (Self, Option<EnvelopeId>) {
        match self.stage {
            Stage::Kept(document) => {
                let given_up = document.body.id.clone();
                let sending = Self {
                    stage: Stage::Sending(document),
                    ..self
                };
                let opened = sending.sent(Err(SendFailure::Refused)).without_notice();
                (opened, Some(given_up))
            }
            stage => (Self { stage, ..self }, None),
        }
    }

    /// The home node answered the send. Only a sent decision empties the box, of all but what was set aside. A refused
    /// one goes back to the box, held if the explanation was rewritten while it was being sent, so the next send is made
    /// on the new one. Any other failure says nothing final of the document: it is kept.
    pub fn sent(self, result: Result<(), SendFailure>) -> Self {
        let is_read = self.decidable.explanation == self.read;
        match (self.stage, result) {
            (Stage::Sending(document), Ok(())) => {
                let envelope = document.body;
                let is_comment = is_comment(&envelope, &self.decidable);
                Self {
                    stage: Stage::Sent {
                        id: envelope.id,
                        is_comment,
                    },
                    draft: self.aside,
                    aside: Draft::default(),
                    ..self
                }
            }
            (Stage::Sending(_), Err(why)) if why.is_final() => Self {
                stage: if is_read {
                    reviewing(Some(if why == SendFailure::DeviceNotAccepted {
                        Notice::DeviceNotAccepted
                    } else {
                        Notice::Refused
                    }))
                } else {
                    Stage::Held
                },
                draft: self.draft.followed_by(&self.aside),
                aside: Draft::default(),
                ..self
            },
            (Stage::Sending(document), Err(_)) => Self {
                stage: Stage::Kept(document),
                ..self
            },
            (stage, _) => Self { stage, ..self },
        }
    }

    /// What stopped the last send is mended (the app was added again): the box no longer says why it made nothing.
    pub fn without_notice(self) -> Self {
        match self.stage {
            Stage::Reviewing { .. } => self.back_to_box(None),
            _ => self,
        }
    }

    fn back_to_box(self, notice: Option<Notice>) -> Self {
        Self {
            stage: reviewing(notice),
            ..self
        }
    }
}

/// Words sent with no option picked, on a request that has options (protocol.md, "A comment").
fn is_comment(envelope: &Envelope, decidable: &Decidable) -> bool {
    envelope.kind == EnvelopeKind::Answer
        && envelope.payload.choice.is_none()
        && !decidable.option_keys.is_empty()
}

/// Back to the box: what was written is kept, since only `sent` empties it.
fn reviewing(notice: Option<Notice>) -> Stage {
    Stage::Reviewing { notice }
}
