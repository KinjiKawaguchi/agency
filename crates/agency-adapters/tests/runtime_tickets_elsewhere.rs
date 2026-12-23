//! The tickets the live sessions of the org's other teams work on, handed to a team's runtime with `view` (docs/protocol.md,
//! "Tickets worked on elsewhere"): only to a runtime that lists `ticketsElsewhere`, only for the team they were offered for, the
//! latest offer alone, and nothing when the list is empty.
mod common;

use agency_adapters::runtime::CommandRuntime;
use agency_core::ports::TeamRuntime;
use agency_proto::elsewhere::HandedElsewhere;
use common::*;
use serde_json::{json, Value};

const DESCRIBE: &str = r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide"],"label":"App"}}"#;

const DESCRIBE_ELSEWHERE: &str = r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide"],"label":"App","features":["ticketsElsewhere"]}}"#;

fn answering(describe: &str) -> Fake {
    let fake = Fake::new();
    fake.answer("describe", describe, 0);
    fake.answer("view", &format!(r#"{{"result":{SAMPLE}}}"#), 0);
    fake
}

fn asked(fake: &Fake) -> Value {
    serde_json::from_str(&fake.read("last-view.json")).unwrap()
}

fn elsewhere(ticket: &str) -> HandedElsewhere {
    cut(ticket, 0)
}

fn cut(ticket: &str, left_out: u32) -> HandedElsewhere {
    let tickets = serde_json::from_value(json!([
        { "team": "web", "ticket": ticket, "asOf": "2026-12-22T09:00:00Z" }
    ]))
    .unwrap();
    HandedElsewhere { tickets, left_out }
}

#[tokio::test]
async fn a_view_carries_the_tickets_only_to_a_runtime_that_lists_the_feature() {
    let listing = answering(DESCRIBE_ELSEWHERE);
    let runtime = CommandRuntime::default();
    runtime.offer_tickets_elsewhere(&listing.team("app"), elsewhere("app#7"));
    runtime.view(&listing.team("app")).await.unwrap();
    assert_eq!(
        asked(&listing)["ticketsElsewhere"],
        json!([{ "team": "web", "ticket": "app#7", "asOf": "2026-12-22T09:00:00Z" }])
    );
    assert!(
        asked(&listing).get("ticketsElsewhereLeftOut").is_none(),
        "a whole list says nothing of what it left out"
    );

    // A runtime of its own: the one above answers from the view it kept, and would not call again.
    let longer = answering(DESCRIBE_ELSEWHERE);
    let runtime = CommandRuntime::default();
    runtime.offer_tickets_elsewhere(&longer.team("app"), cut("app#7", 3));
    runtime.view(&longer.team("app")).await.unwrap();
    assert_eq!(asked(&longer)["ticketsElsewhereLeftOut"], 3);

    let plain = answering(DESCRIBE);
    let runtime = CommandRuntime::default();
    runtime.offer_tickets_elsewhere(&plain.team("app"), elsewhere("app#7"));
    runtime.view(&plain.team("app")).await.unwrap();
    assert!(
        asked(&plain).get("ticketsElsewhere").is_none(),
        "{}",
        asked(&plain)
    );
}

#[tokio::test]
async fn a_view_carries_none_before_any_were_offered_and_none_for_an_empty_offer() {
    let fake = answering(DESCRIBE_ELSEWHERE);
    let runtime = CommandRuntime::default();
    runtime.view(&fake.team("app")).await.unwrap();
    assert!(
        asked(&fake).get("ticketsElsewhere").is_none(),
        "{}",
        asked(&fake)
    );

    runtime.offer_tickets_elsewhere(&fake.team("app"), elsewhere("app#7"));
    runtime.offer_tickets_elsewhere(&fake.team("app"), HandedElsewhere::default());
    runtime.view(&fake.team("app")).await.unwrap();
    assert!(
        asked(&fake).get("ticketsElsewhere").is_none(),
        "{}",
        asked(&fake)
    );
}

#[tokio::test]
async fn the_latest_offer_replaces_the_one_before() {
    let fake = answering(DESCRIBE_ELSEWHERE);
    let runtime = CommandRuntime::default();
    runtime.offer_tickets_elsewhere(&fake.team("app"), elsewhere("app#7"));
    runtime.offer_tickets_elsewhere(&fake.team("app"), elsewhere("app#8"));
    runtime.view(&fake.team("app")).await.unwrap();
    assert_eq!(asked(&fake)["ticketsElsewhere"][0]["ticket"], "app#8");
}

#[tokio::test]
async fn what_was_offered_for_one_team_is_never_handed_to_another() {
    let fake = answering(DESCRIBE_ELSEWHERE);
    let runtime = CommandRuntime::default();
    runtime.offer_tickets_elsewhere(&fake.team("app"), elsewhere("app#7"));
    // The sample view is the team `app`'s, so the read of `other` is refused after the call was made.
    let _ = runtime.view(&fake.team("other")).await;
    assert!(
        asked(&fake).get("ticketsElsewhere").is_none(),
        "{}",
        asked(&fake)
    );
}
