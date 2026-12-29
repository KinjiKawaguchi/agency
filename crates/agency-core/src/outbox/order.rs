//! The order of the answers to one request. The team's node refuses what reaches it once a request no longer waits, so
//! an answer or a judgement waits while one kept before it, to the same request on the same node, is still to be
//! delivered. A refused one has left the queue and holds nothing back. Nothing else waits here.
use super::{pending, Parcel, ParcelBody};
use crate::error::Result;
use crate::node::Node;
use agency_proto::{EnvelopeKind, Id};

/// The request a parcel answers, with the node it goes to; none for what is not an answer or a judgement.
fn request_of(parcel: &Parcel) -> Option<(&str, &Id, &Id, &str)> {
    match &parcel.body {
        ParcelBody::Envelope(signed)
            if matches!(signed.body.kind, EnvelopeKind::Answer | EnvelopeKind::Judge) =>
        {
            let envelope = &signed.body;
            Some((&parcel.to, &envelope.org, &envelope.team, &envelope.target))
        }
        _ => None,
    }
}

/// The parcel numbered after every parcel that waits, which is the order the node kept them in. The caller holds
/// `node.intake()` until the parcel is written, so that no other parcel takes the number.
pub(crate) fn numbered(node: &Node, parcel: Parcel) -> Result<Parcel> {
    let last = pending(node)?.iter().map(|waiting| waiting.order).max();
    Ok(Parcel {
        order: last.unwrap_or(0) + 1,
        ..parcel
    })
}

/// Whether an answer to the same request, kept before this one, is still to be delivered.
pub(crate) fn is_behind_an_answer(node: &Node, parcel: &Parcel) -> Result<bool> {
    let Some(request) = request_of(parcel) else {
        return Ok(false);
    };
    Ok(pending(node)?
        .iter()
        .any(|waiting| waiting.order < parcel.order && request_of(waiting) == Some(request)))
}

#[cfg(test)]
mod tests {
    use super::{request_of, Parcel, ParcelBody};
    use agency_proto::{Envelope, EnvelopeId, EnvelopeKind, Id, Payload, Signed};

    fn parcel(to: &str, kind: EnvelopeKind, team: &str, target: &str) -> Parcel {
        let id = |raw: &str| Id::parse(raw).unwrap();
        let envelope = Envelope {
            id: EnvelopeId::from_bytes([1; 16]),
            kind,
            org: id("acme"),
            team: id(team),
            target: target.into(),
            payload: Payload {
                text: "go".into(),
                choice: None,
                seen: None,
            },
            account: id("alice"),
            at: "2026-11-23T12:00:00Z".into(),
        };
        let signed = Signed {
            body: envelope,
            signer: id("device"),
            signature: "signature".into(),
            unit: None,
            sequence: None,
            note: None,
        };
        let body = ParcelBody::Envelope(Box::new(signed));
        Parcel::new(to.into(), body, "2026-11-23T12:00:00Z")
    }

    #[test]
    fn a_request_is_one_target_of_one_team_on_one_node_answered_or_judged() {
        use EnvelopeKind::{Answer, CreateTicket, Judge, Prioritize};
        let of = |to, kind, team, target| parcel(to, kind, team, target);
        let first = of("https://node.example", Answer, "app", "r-1");
        let same = of("https://node.example", Judge, "app", "r-1");
        assert!(request_of(&first).is_some());
        assert_eq!(request_of(&first), request_of(&same));
        for other in [
            of("https://other.example", Answer, "app", "r-1"),
            of("https://node.example", Answer, "web", "r-1"),
            of("https://node.example", Answer, "app", "r-2"),
        ] {
            assert_ne!(request_of(&first), request_of(&other));
        }
        for kind in [Prioritize, CreateTicket] {
            let other = of("https://node.example", kind, "app", "r-1");
            assert_eq!(request_of(&other), None);
        }
    }
}
