use super::*;
use agency_proto::Id;
use std::sync::Mutex;

/// A holder that keeps what it was given and answers `answer`.
struct Holder {
    given: Mutex<Vec<(Reorganization, Option<String>)>>,
    answer: Result<Applied, String>,
}

impl Holder {
    fn answering(answer: Result<Applied, String>) -> Self {
        Self {
            given: Mutex::default(),
            answer,
        }
    }

    fn given(&self) -> Vec<(Reorganization, Option<String>)> {
        self.given.lock().unwrap().clone()
    }
}

#[async_trait]
impl UnitHolder for Holder {
    fn unit(&self) -> String {
        "dev".into()
    }

    fn described(&self, _: &Reorganization) -> Vec<String> {
        vec!["add agent worker".into()]
    }

    async fn apply(&self, change: Reorganization, note: Option<String>) -> Result<Applied, String> {
        self.given.lock().unwrap().push((change, note));
        self.answer.clone()
    }

    async fn set_figures(
        &self,
        _: agency_core::agent_unit_changes::UnitFigures,
        _: Option<String>,
    ) -> Result<Applied, String> {
        unreachable!("change_org sets no figures")
    }
}

fn agent() -> Agent {
    Agent {
        org: Id::parse("acme").unwrap(),
        team: Id::parse("dev").unwrap(),
        name: "scout".into(),
    }
}

fn text(answer: &Value) -> &str {
    answer["content"][0]["text"].as_str().unwrap()
}

fn hire() -> Value {
    json!({ "agents": [{ "id": "worker", "label": "Worker", "unit": "dev" }], "note": "alice asked" })
}

#[tokio::test]
async fn the_change_and_its_note_reach_the_holder_as_the_agent_stated_them() {
    let holder = Holder::answering(Ok(Applied::Marked { version: 7 }));
    let answer = call(&agent(), &holder, hire()).await;
    assert_eq!(answer["isError"], false, "{answer}");
    assert!(text(&answer).contains("version 7"), "{answer}");
    assert!(
        text(&answer).contains("add agent worker"),
        "the change in words"
    );
    let given = holder.given();
    assert_eq!(given.len(), 1);
    assert_eq!(given[0].0.agents[0].id, Id::parse("worker").unwrap());
    assert_eq!(given[0].1.as_deref(), Some("alice asked"));
}

#[tokio::test]
async fn a_held_change_is_no_error_and_says_nothing_changed_yet() {
    let held = Applied::Held {
        pending: "h1".into(),
        message: "it adds a person".into(),
    };
    let answer = call(&agent(), &Holder::answering(Ok(held)), hire()).await;
    assert_eq!(answer["isError"], false);
    assert!(text(&answer).contains("(h1): it adds a person"), "{answer}");
    assert!(text(&answer).contains("do not send it again"), "{answer}");
}

#[tokio::test]
async fn a_refusal_is_a_tool_error_with_the_reason() {
    let holder = Holder::answering(Err("outside the reach".into()));
    let answer = call(&agent(), &holder, hire()).await;
    assert_eq!(answer["isError"], true);
    assert_eq!(text(&answer), "Refused: outside the reach");
}

#[tokio::test]
async fn what_is_not_a_change_never_reaches_the_holder() {
    let holder = Holder::answering(Ok(Applied::Marked { version: 7 }));
    for (given, says) in [
        (json!({}), "empty"),
        (json!({ "note": "x" }), "empty"),
        (json!({ "remove": {} }), "empty"),
        (json!({ "head": "bob" }), "owner's"),
        (json!({ "head": null }), "owner's"),
        (json!({ "budgets": [] }), "not a change"),
        (
            json!({ "agents": [{ "id": "w", "role": "x" }] }),
            "not a change",
        ),
        (
            json!({ "agents": [{ "id": "w" }], "note": 3 }),
            "note is not text",
        ),
        (json!([]), "not an object"),
    ] {
        let answer = call(&agent(), &holder, given.clone()).await;
        assert_eq!(answer["isError"], true, "{given}");
        assert!(text(&answer).contains(says), "{given}: {answer}");
    }
    assert!(holder.given().is_empty());
}

#[tokio::test]
async fn a_change_of_seats_alone_reaches_the_holder() {
    let holder = Holder::answering(Ok(Applied::Marked { version: 7 }));
    let seats = json!({ "seats": [{ "id": "carol", "label": "Carol", "unit": "dev" }] });
    let answer = call(&agent(), &holder, seats).await;
    assert_eq!(answer["isError"], false, "{answer}");
    let given = holder.given();
    assert_eq!(given[0].0.seats.len(), 1);
    assert!(
        tool("dev")["inputSchema"]["properties"]["seats"].is_object(),
        "the tool says it takes seats"
    );
}
