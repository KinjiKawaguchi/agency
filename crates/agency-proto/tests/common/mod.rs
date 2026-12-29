//! What the protocol's tests share: the sample org and envelope, and the builders of the values `testdata/vectors.json` pins.
#![allow(dead_code)]
use agency_proto::canonical::canonical_of;
use agency_proto::org::{
    root_node_after, verify_root_successor, verify_successor, Allocation, Department, PendingRoot,
    Root, SignedOrg, Succession, TeamPlace, TeamPlan,
};
use agency_proto::outcome::{Aim, Currency, GoodWhen, Kpi, KpiKind, KpiUnit};
use agency_proto::seat::{External, Seat};
use agency_proto::signed::{read_text, read_text_for};
use agency_proto::view::FederatedView;
use agency_proto::{
    AccountKey, Device, DeviceChange, DeviceOp, Envelope, EnvelopeId, EnvelopeKind, Id, Kind,
    OrgDefinition, Payload, Person, Signed, Timestamp,
};

pub mod agent_settings_vectors;
pub mod agent_unit_key_vectors;
pub mod device_vectors;
pub mod held_approval_vectors;
pub mod org_nodes_vectors;
pub mod org_vectors;
pub mod plugin_vectors;
pub mod read_vectors;
pub mod root_approval_vectors;
pub mod unit_key_vectors;
pub mod weak_key_vectors;
pub mod working_settings_vectors;

pub fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

pub const AT: &str = "2026-11-24T12:00:00Z";

pub fn genesis(root: &AccountKey) -> SignedOrg {
    let body = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), root.public()),
        AT.into(),
    )
    .with_departments(vec![Department {
        id: id("dev"),
        label: "開発".into(),
        parent: None,
        head: Some(id("owner")),
    }])
    .with_teams(vec![TeamPlace::new(
        id("app"),
        "app",
        "https://alice.example",
    )
    .with_department(Some(id("dev")))]);
    let owner = Person::new(id("owner"), "Alice", id("alice"), root.public());
    let owner = body.person_in(owner, Some(id("dev")));
    let body = body.with_people(vec![owner]);
    Signed::sign(Kind::Org, body, id("alice"), root).unwrap()
}

pub fn successor(
    current: &SignedOrg,
    signer: &AccountKey,
    edit: impl FnOnce(&mut OrgDefinition),
) -> SignedOrg {
    let mut body = OrgDefinition::successor_of(current, AT.into());
    edit(&mut body);
    Signed::sign(Kind::Org, body, id("alice"), signer).unwrap()
}

pub fn envelope(at: &str) -> Envelope {
    Envelope {
        id: EnvelopeId::from_bytes([1; 16]),
        kind: EnvelopeKind::Answer,
        org: id("acme"),
        team: id("app"),
        target: "r-20260101-000000-abcd".into(),
        payload: Payload {
            text: String::new(),
            choice: Some("ア".into()),
            seen: None,
        },
        account: id("alice"),
        at: at.into(),
    }
}

/// A decision that sets a ticket's priority: the ticket's target, the priority as the choice, and no text.
pub fn prioritize_envelope() -> Envelope {
    let mut body = envelope(AT);
    body.id = EnvelopeId::try_from("0f1e2d3c4b5a69788796a5b4c3d2e1f0".to_owned()).unwrap();
    body.kind = EnvelopeKind::Prioritize;
    body.target = "app#12".into();
    body.payload = Payload {
        text: String::new(),
        choice: Some("high".into()),
        seen: None,
    };
    body
}

/// The owner's request to make a ticket in epic `app#10` with a priority (docs/protocol.md, "Creating a ticket").
pub fn create_ticket_envelope() -> Envelope {
    let mut body = envelope(AT);
    body.id = EnvelopeId::try_from("1a2b3c4d5e6f708192a3b4c5d6e7f801".to_owned()).unwrap();
    body.kind = EnvelopeKind::CreateTicket;
    body.target = "app#10".into();
    body.payload = Payload {
        text: "Fix the sign-in link".into(),
        choice: Some("high".into()),
        seen: None,
    };
    body
}

/// The owner's decision to put a task that `dev` has in progress back to Next (docs/protocol.md, "Changing a
/// task's status and assignee").
pub fn set_status_envelope() -> Envelope {
    let mut body = envelope(AT);
    body.id = EnvelopeId::try_from("2b3c4d5e6f708192a3b4c5d6e7f80112".to_owned()).unwrap();
    body.kind = EnvelopeKind::SetStatus;
    body.target = "app#12".into();
    body.payload = Payload {
        text: String::new(),
        choice: Some("next".into()),
        seen: Some(agency_proto::ticket_change::Seen {
            status: agency_proto::view::WorkStatus::InProgress,
            assignee: Some("dev".into()),
        }),
    };
    body
}

/// The owner's decision to give the same task to `qa`.
pub fn assign_envelope() -> Envelope {
    let mut body = set_status_envelope();
    body.id = EnvelopeId::try_from("3c4d5e6f708192a3b4c5d6e7f8011223".to_owned()).unwrap();
    body.kind = EnvelopeKind::Assign;
    body.payload.choice = Some("qa".into());
    body
}

/// A member's message to an agent: text in two lines, Japanese, an emoji and quotes, as a phone sends it.
pub fn message() -> agency_proto::Message {
    agency_proto::Message {
        id: EnvelopeId::try_from("a0b1c2d3e4f5061728394a5b6c7d8e9f".to_owned()).unwrap(),
        org: id("acme"),
        team: id("app"),
        to: "lead".into(),
        text: "サインインの画面はどこまで進みましたか 🙏\n\"急ぎ\"ではありません".into(),
        in_reply_to: None,
        account: id("alice"),
        at: AT.into(),
    }
}

/// A message that answers one of the agent's replies.
pub fn message_with_reply() -> agency_proto::Message {
    agency_proto::Message {
        id: EnvelopeId::try_from("0123456789abcdef0123456789abcdef".to_owned()).unwrap(),
        text: "Yes, ship it after the review.".into(),
        in_reply_to: Some("r-7f3a".into()),
        ..message()
    }
}

/// A comment: text and no choice.
pub fn comment_envelope() -> Envelope {
    let mut body = envelope(AT);
    body.id = EnvelopeId::try_from("ffeeddccbbaa99887766554433221100".to_owned()).unwrap();
    body.payload = Payload {
        text: "来週にしてください 🙏\n\"理由\"は別途".into(),
        choice: None,
        seen: None,
    };
    body
}
