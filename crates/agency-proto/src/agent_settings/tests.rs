use super::*;

#[test]
fn a_brief_keeps_its_tabs_and_line_breaks_and_refuses_what_hides_a_line() {
    assert!(check_brief("Review.\n\tThen merge.\r\n").is_ok());
    assert!(check_brief("Review.\u{202E}").is_err());
    assert!(check_brief("Review.\u{200B}").is_err());
    assert!(check_brief("Review.\u{1b}[2J").is_err());
    assert!(check_brief(" \n\t").is_err());
    assert!(check_brief("").is_err());
}

#[test]
fn practices_have_a_limit_of_their_own() {
    assert!(check_practices(&"a".repeat(MAX_PRACTICES_BYTES)).is_ok());
    assert!(check_practices(&"a".repeat(MAX_PRACTICES_BYTES + 1)).is_err());
    assert!(check_brief(&"a".repeat(MAX_PRACTICES_BYTES)).is_err());
}

/// The limits are the numbers docs/protocol.md gives ("An agent's settings and a team's practices"): every node
/// refuses the same versions only while each holds the same number, so they are written out here, not read from the
/// constants.
#[test]
fn a_brief_and_practices_hold_the_bytes_the_protocol_states() {
    assert!(check_brief(&"a".repeat(16_384)).is_ok());
    assert!(check_brief(&"a".repeat(16_385)).is_err());
    assert!(check_practices(&"a".repeat(32_768)).is_ok());
    assert!(check_practices(&"a".repeat(32_769)).is_err());
}

#[test]
fn a_job_is_a_label() {
    assert!(check_job("Tech lead").is_ok());
    assert!(check_job("").is_err());
    assert!(check_job(&"a".repeat(81)).is_err());
    assert!(check_job("Lead\u{202E}").is_err());
    assert!(check_job("Lead\nReviewer").is_err());
}

#[test]
fn a_product_model_and_effort_are_written_in_their_forms() {
    let ok = RunsOn::new("claude-code")
        .with_model(Some("claude-opus-5-5".into()))
        .with_effort(Some("high".into()));
    assert!(check_runs_on(&ok).is_ok());
    assert!(check_runs_on(&RunsOn::new("codex").with_model(Some("gpt-5.4:latest".into()))).is_ok());
    let refused = [
        RunsOn::new(""),
        RunsOn::new("Claude"),
        RunsOn::new("-claude"),
        RunsOn::new("1claude"),
        RunsOn::new("a".repeat(MAX_PRODUCT_BYTES + 1)),
        RunsOn::new("codex").with_model(Some("".into())),
        RunsOn::new("codex").with_model(Some("-gpt".into())),
        RunsOn::new("codex").with_model(Some("gpt 5".into())),
        RunsOn::new("codex").with_model(Some("a".repeat(MAX_MODEL_BYTES + 1))),
        RunsOn::new("codex").with_effort(Some("".into())),
        RunsOn::new("codex").with_effort(Some("High".into())),
        RunsOn::new("codex").with_effort(Some("a".repeat(MAX_EFFORT_BYTES + 1))),
    ];
    for one in refused {
        assert!(check_runs_on(&one).is_err(), "{one:?}");
    }
    assert!(check_runs_on(&RunsOn::new("a".repeat(MAX_PRODUCT_BYTES))).is_ok());
    assert!(
        check_runs_on(&RunsOn::new("codex").with_model(Some("a".repeat(MAX_MODEL_BYTES)))).is_ok()
    );
    assert!(
        check_runs_on(&RunsOn::new("codex").with_effort(Some("a".repeat(MAX_EFFORT_BYTES))))
            .is_ok()
    );
}

#[test]
fn an_agent_is_refused_for_any_of_its_settings_and_named() {
    use crate::org_units::Agent;
    let agent = Agent::new(crate::Id::parse("lead").unwrap(), "Lead", None);
    assert!(check_agent(&agent).is_ok());
    let why = check_agent(&agent.clone().with_job(Some("".into()))).unwrap_err();
    assert!(why.starts_with("agent lead: a job"), "{why}");
    assert!(check_agent(&agent.clone().with_brief(Some("\u{202E}".into()))).is_err());
    assert!(check_agent(&agent.with_runs_on(Some(RunsOn::new("X")))).is_err());
}
