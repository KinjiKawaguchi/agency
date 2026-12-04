//! The prepared decision: the envelope made once from what the person reviewed, and its signed text. Nothing of it
//! changes after it is made, so the bytes the key is asked to sign are the reviewed ones.
use crate::request::{Decidable, Draft, ExplanationKey, SendKind, Signer};
use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Kind, Payload, Signed};

/// The kind line of a decision's signed text.
pub(crate) const KIND: Kind = Kind::Envelope;

/// Why no decision was prepared from the box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotPrepared {
    /// The request answers with an envelope a person never decides from the inbox (a priority, a new ticket).
    NotADecision,
    /// "Decide" on a request with options, with none picked.
    NeedOption,
    /// The picked option is not one of the request's.
    UnknownOption,
    /// The protocol refuses the envelope's shape (no words and no option, words too long, a bad target or time).
    Shape,
}

/// A decision ready for the key: the envelope, its signed text, and the explanation the person read before it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Prepared {
    envelope: Envelope,
    text: Vec<u8>,
    read: ExplanationKey,
}

impl Prepared {
    pub fn envelope(&self) -> &Envelope {
        &self.envelope
    }

    /// The bytes the key signs: `agency-proto`'s signed text of the envelope.
    pub fn signing_text(&self) -> &[u8] {
        &self.text
    }

    /// The explanation the person had read when this was prepared.
    pub fn read(&self) -> &ExplanationKey {
        &self.read
    }

    pub(crate) fn into_envelope(self) -> Envelope {
        self.envelope
    }
}

/// Prepares the decision the person sends from `draft` on `decidable`, having read `read`. `id` and `at` are the
/// envelope's, from the app's random source and clock. A comment never carries an option, so it never decides.
pub fn prepare(
    decidable: &Decidable,
    draft: &Draft,
    send: SendKind,
    signer: &Signer,
    read: &ExplanationKey,
    (id, at): (EnvelopeId, String),
) -> Result<Prepared, NotPrepared> {
    let kind = decidable.answer_with.kind;
    if !matches!(kind, EnvelopeKind::Answer | EnvelopeKind::Judge) {
        return Err(NotPrepared::NotADecision);
    }
    let choice = match send {
        SendKind::Comment => None,
        SendKind::Decide => draft.choice.clone(),
    };
    check_choice(decidable, send, choice.as_deref())?;
    let envelope = Envelope {
        id,
        kind,
        org: decidable.org.clone(),
        team: decidable.team.clone(),
        target: decidable.answer_with.target.clone(),
        payload: Payload {
            text: draft.text.clone(),
            choice,
        },
        account: signer.account.clone(),
        at,
    };
    envelope.validate().map_err(|_| NotPrepared::Shape)?;
    let text = Signed::<Envelope>::signing_text(KIND, &envelope).map_err(|_| NotPrepared::Shape)?;
    Ok(Prepared {
        envelope,
        text,
        read: read.clone(),
    })
}

fn check_choice(
    decidable: &Decidable,
    send: SendKind,
    choice: Option<&str>,
) -> Result<(), NotPrepared> {
    match choice {
        Some(key) if !decidable.option_keys.iter().any(|option| option == key) => {
            Err(NotPrepared::UnknownOption)
        }
        None if send == SendKind::Decide && !decidable.option_keys.is_empty() => {
            Err(NotPrepared::NeedOption)
        }
        _ => Ok(()),
    }
}
