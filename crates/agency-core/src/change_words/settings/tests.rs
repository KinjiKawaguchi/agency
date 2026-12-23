use crate::change_words::{describe, every_change};
use agency_proto::agent_settings::RunsOn;
use agency_proto::org::{Person, Root};
use agency_proto::org_units::{Agent, OrgUnit};
use agency_proto::{AccountKey, Id, OrgDefinition};

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

/// acme written in units: a team `app` with the agent `lead` in it.
fn before() -> OrgDefinition {
    let key = AccountKey::from_seed([1; 32]).public();
    let mut body = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), key.clone()),
        "2026-12-17T00:00:00Z".into(),
    );
    body.version = 1;
    let mut body = agency_proto::org_units::lift(&body).unwrap();
    body.units_mut()
        .push(OrgUnit::new(id("app"), "App").with_team("https://one.example.com"));
    let alice = Person::new(id("alice"), "Alice", id("alice"), key);
    body.with_people(vec![alice])
        .with_agents(vec![Agent::new(id("lead"), "Lead", Some(id("app")))])
}

fn after(edit: impl Fn(Agent) -> Agent, practices: Option<&str>) -> OrgDefinition {
    let before = before();
    let agents = before.agents().iter().cloned().map(edit).collect();
    let mut after = before.with_agents(agents);
    for unit in after.units_mut() {
        *unit = unit.clone().with_practices(practices.map(Into::into));
    }
    after.version = 2;
    after
}

#[test]
fn each_setting_is_said_and_a_brief_is_never_quoted() {
    let runs_on = RunsOn::new("claude-code")
        .with_model(Some("claude-opus-5-5".into()))
        .with_effort(Some("high".into()));
    let after = after(
        |agent| {
            agent
                .with_job(Some("Reviewer".into()))
                .with_brief(Some("Never merge by hand.".into()))
                .with_runs_on(Some(runs_on.clone()))
        },
        Some("Take the top ticket."),
    );
    let said = every_change(&before(), &after);
    for words in [
        "make agent lead Reviewer",
        "change the brief of agent lead",
        "run agent lead on claude-code claude-opus-5-5 (high)",
        "change the practices of team app",
    ] {
        assert!(said.iter().any(|one| one == words), "{words}: {said:?}");
    }
    assert!(!said
        .iter()
        .any(|one| one.contains("merge") || one.contains("ticket")));
}

#[test]
fn settings_taken_away_are_said_as_cleared() {
    let set = after(
        |agent| {
            agent
                .with_job(Some("Reviewer".into()))
                .with_brief(Some("Review.".into()))
                .with_runs_on(Some(RunsOn::new("codex")))
        },
        Some("Take the top ticket."),
    );
    let mut cleared = before();
    cleared.version = 3;
    let said = every_change(&set, &cleared);
    for words in [
        "clear the job of agent lead",
        "clear the brief of agent lead",
        "clear what agent lead runs on",
        "clear the practices of team app",
    ] {
        assert!(said.iter().any(|one| one == words), "{words}: {said:?}");
    }
}

#[test]
fn a_brief_changed_among_many_changes_is_still_named() {
    let mut after = after(|agent| agent.with_brief(Some("Review.".into())), None);
    for n in 0..8 {
        after
            .units_mut()
            .push(OrgUnit::new(id(&format!("u{n}")), "U"));
    }
    let said = describe(Some(&before()), &after);
    assert!(said.contains("change the brief of agent lead"), "{said}");
}

#[test]
fn a_change_of_a_teams_working_settings_names_its_sections_and_never_their_values() {
    use agency_proto::working_settings::WorkingSettings;
    let with = |settings: WorkingSettings| {
        let mut body = before();
        for unit in body.units_mut() {
            *unit = unit.clone().with_working_settings(settings.clone());
        }
        body.version = 2;
        body
    };
    let first = with(WorkingSettings::from([
        ("alerts".to_owned(), serde_json::json!({ "channel": "ops" })),
        ("dispatch".to_owned(), serde_json::json!("pull")),
    ]));
    let said = every_change(&before(), &first);
    assert!(
        said.iter()
            .any(|one| one == "change the working settings of team app: alerts, dispatch"),
        "{said:?}"
    );
    assert!(!said.iter().any(|one| one.contains("ops")), "{said:?}");

    let second = with(WorkingSettings::from([
        ("alerts".to_owned(), serde_json::json!({ "channel": "ops" })),
        ("staffing".to_owned(), serde_json::json!(2)),
    ]));
    let said = every_change(&first, &second);
    assert!(
        said.iter()
            .any(|one| one == "change the working settings of team app: dispatch, staffing"),
        "only the sections that differ: {said:?}"
    );
    assert!(every_change(&second, &second)
        .iter()
        .all(|one| !one.contains("working settings")));
}
