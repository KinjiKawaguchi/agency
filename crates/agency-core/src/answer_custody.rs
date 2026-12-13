//! Who may send words to the team's runtime in a decision (agency#3526). The text of an answer or of a judgement reaches
//! the team's agents as a message's does, so one that carries text is taken only from a device whose key is kept as the
//! team takes messages (`talk.custody`), and is refused with a message's words. An answer or a judgement that only picks
//! an option, and every other kind of envelope, is taken from any device of the addressee as before.
use crate::config::HostedTeam;
use crate::conversations::accept::check_custody;
use crate::error::Result;
use agency_proto::{Custody, Envelope, EnvelopeKind, OrgDefinition};

/// Whether the team's custody decides who may send `envelope`: an answer or a judgement whose text has anything in it,
/// white space included, since whatever it holds is handed to the team's runtime.
pub fn needs_talk_custody(envelope: &Envelope) -> bool {
    matches!(envelope.kind, EnvelopeKind::Answer | EnvelopeKind::Judge)
        && !envelope.payload.text.is_empty()
}

/// Refuses an answer or a judgement with text signed by a device of a `custody` the team does not take, with the words a message from
/// it gets (`refusal::CUSTODY`, or `refusal::TAKES_NONE` while the team's setting is wrong).
pub fn check(
    hosted: &HostedTeam,
    definition: &OrgDefinition,
    envelope: &Envelope,
    custody: Custody,
) -> Result<()> {
    if !needs_talk_custody(envelope) {
        return Ok(());
    }
    check_custody(hosted, definition, custody)
}
