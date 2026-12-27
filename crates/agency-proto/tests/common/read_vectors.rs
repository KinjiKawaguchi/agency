//! Builders of the vectors of a signed read and of a view's tag.
#![allow(dead_code)]
use super::*;

pub const READ_PATH: &str = "/fed/v1/teams/acme/app/view";
pub const READ_DATE: &str = "2026-11-24T12:00:00.123Z";
pub const READ_AUDIENCE: &str = "02ae509c6b20999646d3c600687ee1bf";
pub const OTHER_AUDIENCE: &str = "0881dc11d90faa5bd241e84dd481c251";

/// A signed read as the account key (seed 7) makes it for a node, in the two texts a node reads: the one that
/// names no node (`agency/v1/read`) and the one bound to the node it is made for (`agency/v2/read`).
pub fn signed_read(key: &AccountKey) -> serde_json::Value {
    let alice = id("alice");
    let unbound = read_text("GET", READ_PATH, READ_DATE, &alice);
    let bound = read_text_for("GET", READ_PATH, READ_DATE, &alice, READ_AUDIENCE);
    serde_json::json!({
        "audience": READ_AUDIENCE,
        "unbound": { "text": unbound, "signature": key.sign(&Kind::Read.message(&unbound)) },
        "bound": { "text": bound, "signature": key.sign(&Kind::ReadFor.message(&bound)) },
    })
}

/// A browser's redeem of a claim link (`agency/v1/claim-redeem`), signed by the device key it sends (seed 9).
pub fn claim_redeem(key: &AccountKey) -> serde_json::Value {
    use agency_proto::claim::{redeem_text, ClaimInput};
    let code = "AAECAwQFBgcICQoLDA0ODw";
    let input = ClaimInput::signed(code, key, "Phone");
    serde_json::json!({
        "code": code,
        "publicKey": input.public_key,
        "text": String::from_utf8(redeem_text(code)).unwrap(),
        "signature": input.signature,
    })
}

/// An agent's call with its agent key (`agency/v1/agent-call`), as the key of seed 11 makes it: a write with a body,
/// and a read with a query, each with the canonical JSON the key signs.
pub fn agent_call() -> serde_json::Value {
    use agency_proto::agent_call::AgentCall;
    let key = AccountKey::from_seed([11; 32]);
    let target = "/fed/v1/teams/acme/app/agents/dev";
    let body = "{\"inReplyTo\":[\"a0b1c2d3e4f5061728394a5b6c7d8e9f\"],\"text\":\"Done: the sign-in page is up. 🚀\"}";
    let write = AgentCall::new(
        "POST",
        &format!("{target}/talk-reply"),
        body.as_bytes(),
        READ_DATE,
        READ_AUDIENCE,
    );
    let read = AgentCall::new(
        "GET",
        &format!("{target}/agent-messages?limit=5"),
        b"",
        READ_DATE,
        READ_AUDIENCE,
    );
    let vector = |call: &AgentCall, body: &str| {
        serde_json::json!({
            "body": body,
            "canonical": agency_proto::canonical::canonical_of(call).unwrap(),
            "signature": call.sign(&key),
        })
    };
    serde_json::json!({
        "seed": "0b".repeat(32),
        "publicKey": String::from(key.public()),
        "fingerprint": key.public().fingerprint(),
        "write": vector(&write, body),
        "read": vector(&read, ""),
    })
}

/// The sample view of `testdata/teamview.sample.json` as a reader named `owner` is answered it, without the parents and
/// priorities its work items show (`parents`, `priority`, `effectivePriority`): a vector is the bytes of one answer and
/// never changes, so the vectors made from this view are those of a view without the keys, and
/// `view_tag_with_parents_vector` adds them itself.
pub fn sample_answer() -> FederatedView {
    use agency_proto::view::WorkItem;
    let text = include_str!("../../../../testdata/teamview.sample.json");
    let sample: agency_proto::TeamView = serde_json::from_str(text).unwrap();
    let work = sample
        .work
        .into_iter()
        .map(|item| WorkItem {
            parents: vec![],
            priority: None,
            effective_priority: None,
            ..item
        })
        .collect();
    FederatedView {
        view: agency_proto::TeamView { work, ..sample },
        viewer: Some("owner".into()),
        answers_for: vec![],
        may_message: false,
        takes_custody: vec![],
        agent_parties: vec![],
        person_parties: vec![],
    }
}

/// The tag of a team's view answer: the SHA-256 of its canonical JSON without the view's `generatedAt`.
pub fn view_tag_vector() -> serde_json::Value {
    let answer = sample_answer();
    serde_json::json!({ "answer": answer, "tag": answer.tag() })
}

/// `view_tag_vector` with the sample's first request filed by an agent with an agent key (`via`, agency#1167), so that
/// the field is in a tag another implementation makes. The sample and `viewTag` stay as they were: `via` is skipped
/// when absent, so the old bytes are still the tag of a view without it.
pub fn view_tag_with_via_vector() -> serde_json::Value {
    let sample = sample_answer();
    let requests = sample
        .view
        .requests
        .iter()
        .cloned()
        .enumerate()
        .map(|(at, request)| match at {
            0 => agency_proto::view::Request {
                via: Some(agency_proto::view::VIA_AGENT_KEY.into()),
                ..request
            },
            _ => request,
        })
        .collect();
    let answer = FederatedView {
        view: agency_proto::TeamView {
            requests,
            ..sample.view
        },
        ..sample
    };
    serde_json::json!({ "answer": answer, "tag": answer.tag() })
}

/// `view_tag_vector` with the sample's first work item under a chain of two parents, with no priority of its own and
/// one inherited from its top-most parent (`parents`, `effectivePriority`, agency#3931), so that the fields are in a
/// tag another implementation makes. They are skipped when absent, so `viewTag` stays the tag of a view without them.
pub fn view_tag_with_parents_vector() -> serde_json::Value {
    use agency_proto::work_parents::ParentItem;
    let sample = sample_answer();
    let parent = |reference: &str, title: &str| ParentItem::new(reference, title);
    let work = sample
        .view
        .work
        .iter()
        .cloned()
        .enumerate()
        .map(|(at, item)| match at {
            0 => agency_proto::view::WorkItem {
                parents: vec![
                    parent("app#10", "Persistent sessions"),
                    parent("app#1", "Accounts"),
                ],
                effective_priority: Some(agency_proto::tickets::Priority::High),
                ..item
            },
            _ => item,
        })
        .collect();
    let answer = FederatedView {
        view: agency_proto::TeamView {
            work,
            ..sample.view
        },
        ..sample
    };
    serde_json::json!({ "answer": answer, "tag": answer.tag() })
}

/// `view_tag_with_parents_vector` with what the board says of the parents (`ParentItem`, agency#5606): a priority of
/// its own on the top-most only, which the nearer one and the item take as their effective priority. The vector before
/// it stays the tag of a view whose parents have none of the keys.
pub fn view_tag_with_parent_state_vector() -> serde_json::Value {
    use agency_proto::tickets::Priority;
    use agency_proto::view::WorkStatus;
    use agency_proto::work_parents::{ChildCount, ParentItem};
    let sample = sample_answer();
    let parents = vec![
        ParentItem {
            status: Some(WorkStatus::InProgress),
            assignee: Some("alice".into()),
            effective_priority: Some(Priority::High),
            children: Some(ChildCount { total: 3, done: 1 }),
            ..ParentItem::new("app#10", "Persistent sessions")
        },
        ParentItem {
            status: Some(WorkStatus::Backlog),
            priority: Some(Priority::High),
            effective_priority: Some(Priority::High),
            children: Some(ChildCount { total: 1, done: 0 }),
            ..ParentItem::new("app#1", "Accounts")
        },
    ];
    let work = sample
        .view
        .work
        .iter()
        .cloned()
        .enumerate()
        .map(|(at, item)| match at {
            0 => agency_proto::view::WorkItem {
                parents: parents.clone(),
                effective_priority: Some(Priority::High),
                ..item
            },
            _ => item,
        })
        .collect();
    let answer = FederatedView {
        view: agency_proto::TeamView {
            work,
            ..sample.view
        },
        ..sample
    };
    serde_json::json!({ "answer": answer, "tag": answer.tag() })
}

/// What a node keeps of a funding source's account (`funding::subscription_hash`) and what it tells one reader of it
/// (`funding::account_for`), for a fixed tool, id and reader key, so that another implementation makes the same values.
pub fn funding_account_vector() -> serde_json::Value {
    let (tool, id) = ("claude", "6f1c2d3e-4a5b-4c6d-8e7f-90a1b2c3d4e5");
    let reader = agency_proto::AccountKey::from_seed([0x21; 32]).public();
    let kept = agency_proto::funding::subscription_hash(tool, id);
    serde_json::json!({
        "tag": agency_proto::funding::FUNDING_ACCOUNT_TAG,
        "tool": tool,
        "id": id,
        "subscriptionHash": kept,
        "readerPublicKey": String::from(reader.clone()),
        "account": agency_proto::funding::account_for(&reader, &kept),
    })
}
