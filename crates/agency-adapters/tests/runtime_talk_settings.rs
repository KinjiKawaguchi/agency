//! The command runtime's `talkSettings` op (agency#949): asked only of a runtime that lists it, and `describe`'s
//! message ops reported either way, so an older harness gives no answer and is never run for one.
mod common;

use agency_adapters::runtime::CommandRuntime;
use agency_core::ports::TeamRuntime;
use common::*;

const DESCRIBE_WITH: &str = r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","message","conversation","talkSettings"],"label":"App"}}"#;
const DESCRIBE_WITHOUT: &str = r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","message","conversation"],"label":"App"}}"#;

#[tokio::test]
async fn a_runtime_that_does_not_list_talk_settings_is_not_run_for_it() {
    let fake = Fake::new();
    fake.answer("describe", DESCRIBE_WITHOUT, 0);
    fake.answer(
        "talkSettings",
        r#"{"error":{"status":500,"message":"must not be asked"}}"#,
        1,
    );
    let setup = CommandRuntime::default()
        .talk_setup(&fake.team("app"))
        .await
        .unwrap();
    assert!(setup.takes_messages);
    assert_eq!(setup.report, None);
    assert_eq!(fake.read("calls"), "describe\n");
}

#[tokio::test]
async fn a_runtime_that_lists_it_is_asked_and_its_answer_read() {
    let fake = Fake::new();
    fake.answer("describe", DESCRIBE_WITH, 0);
    fake.answer(
        "talkSettings",
        r#"{"result":{"enabled":true,"owner":"alice","org":"acme","team":"app","custody":["hardware"],"paths":[{"what":"talk","path":"/srv/talk","kind":"dir"}]}}"#,
        0,
    );
    let setup = CommandRuntime::default()
        .talk_setup(&fake.team("app"))
        .await
        .unwrap();
    let report = setup.report.unwrap();
    assert!(report.enabled);
    assert_eq!(report.owner, Some(id("alice")));
    assert_eq!(report.paths[0].path, "/srv/talk");
    assert_eq!(fake.read("calls"), "describe\ntalkSettings\n");
}

#[tokio::test]
async fn a_runtime_without_the_message_ops_says_so() {
    let fake = Fake::new();
    fake.answer(
        "describe",
        r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide"],"label":"App"}}"#,
        0,
    );
    let setup = CommandRuntime::default()
        .talk_setup(&fake.team("app"))
        .await
        .unwrap();
    assert!(!setup.takes_messages);
    assert_eq!(setup.report, None);
}
