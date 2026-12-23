//! What the box decides on, taken from an open request (`desktop_decide::Decidable`). A request that cannot be
//! decided from the inbox, or whose node-given names this app cannot read, gives none, and is read only.
use crate::RequestDetail;
use agency_proto::{EnvelopeKind, Id, view::AnswerWith};
use desktop_client::decision_log::LoggedState;
use desktop_decide::{Decidable, ExplanationKey};

impl RequestDetail<'_> {
    /// The request as the decide box takes it, or `None` when the viewer does not decide it here: the node already
    /// holds a decision of the account for it, or it is answered with an envelope the inbox never sends (a priority, a
    /// new ticket). The list holds only the requests that wait
    /// for the viewer, and the read refuses an id that is not in the protocol's form, so neither is told again here.
    pub fn decidable(&self) -> Option<Decidable> {
        if self.row.decision == Some(LoggedState::Queued) {
            return None;
        }
        let request = self.request;
        let kind = match request.answer_with.kind.as_str() {
            "answer" => EnvelopeKind::Answer,
            "judge" => EnvelopeKind::Judge,
            _ => return None,
        };
        let team = match &self.row.key {
            crate::ItemKey::Request { team, .. } => team,
            crate::ItemKey::RootChange { .. } => return None,
        };
        Some(Decidable {
            org: Id::parse(&team.org.org).ok()?,
            team: Id::parse(&team.team).ok()?,
            answer_with: AnswerWith {
                kind,
                target: request.answer_with.target.clone(),
            },
            option_keys: request
                .options
                .iter()
                .map(|option| option.key.clone())
                .collect(),
            explanation: ExplanationKey::new(
                // A value is always text: the explanation as the node gave it, or `null` for none, as the web's
                // `explanationKey` is its JSON.
                serde_json::to_string(&request.explanation).ok()?,
            ),
        })
    }
}
