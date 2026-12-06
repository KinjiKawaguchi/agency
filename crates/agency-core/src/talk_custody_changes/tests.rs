use crate::error::ErrorKind;
use crate::pending_root::RootChange;
use agency_proto::org::{Root, TeamPlace};
use agency_proto::{AccountKey, Custody, Id, OrgDefinition};

const BROWSERS: [Custody; 2] = [Custody::Hardware, Custody::Browser];

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

/// A held change is kept under the `kind` of every held change, its custodies as the definition writes them, and reads
/// back to the bytes it was written in.
#[test]
fn a_held_talk_change_is_kept_in_one_form() {
    let text =
        r#"{"kind":"setTalkCustody","by":"alice","team":"app","custody":["hardware","browser"]}"#;
    let change: RootChange = serde_json::from_str(text).unwrap();
    assert!(matches!(change, RootChange::Owner(_)), "{text}");
    assert_eq!(serde_json::to_string(&change).unwrap(), text);
}

#[test]
fn the_words_say_what_the_change_lets_write_and_name_the_team_quoted() {
    let browsers = [Custody::Hardware, Custody::Browser];
    assert_eq!(
        super::words(&id("app"), &browsers, None),
        r#"let browsers write to the agents of team "app""#
    );
    assert_eq!(
        super::words(&id("app"), &[Custody::Hardware], None),
        r#"let only the hardware write to the agents of team "app""#
    );
}

/// acme written in units with its team `app`, whose definition sets `custody` (`None`: says nothing).
fn org_with(custody: Option<Vec<Custody>>) -> OrgDefinition {
    let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
    let flat = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        root,
        "2026-11-24T12:00:00Z".into(),
    )
    .with_teams(vec![TeamPlace::new(
        id("app"),
        "App",
        "https://one.example.com",
    )]);
    let mut org = agency_proto::org_units::lift(&flat).unwrap();
    let at = org.units().position(|unit| unit.id == id("app")).unwrap();
    org.units_mut()[at] = org.units_mut()[at].clone().with_talk_custody(custody);
    org
}

#[test]
fn a_team_the_definition_already_lets_browsers_write_keeps_them_without_presence() {
    let app = id("app");
    let letting = org_with(Some(BROWSERS.to_vec()));
    assert!(!super::needs_presence(&letting, &app, &BROWSERS));
    assert!(!super::needs_presence(&letting, &app, &[Custody::Hardware]));
}

#[test]
fn a_definition_that_says_nothing_takes_the_hardware_only_as_what_the_team_took_before() {
    let app = id("app");
    let silent = org_with(None);
    assert!(
        super::needs_presence(&silent, &app, &BROWSERS),
        "adding browsers to the default needs presence"
    );
    assert!(!super::needs_presence(&silent, &app, &[Custody::Hardware]));
    let hardware = org_with(Some(vec![Custody::Hardware]));
    assert!(super::needs_presence(&hardware, &app, &BROWSERS));
}

#[test]
fn a_list_the_definition_already_has_is_refused_with_the_words_of_that_list() {
    for (custody, said) in [
        (vec![Custody::Hardware], "hardware"),
        (BROWSERS.to_vec(), "hardware and browser"),
    ] {
        let mut org = org_with(Some(custody.clone()));
        let error = super::apply(&mut org, &id("app"), &custody).unwrap_err();
        assert_eq!(error.kind, ErrorKind::Conflict);
        assert_eq!(
            error.message,
            format!("team app already takes messages from {said}")
        );
    }
}

#[test]
fn a_list_of_custodies_is_read_by_the_name_of_each_in_the_order_given() {
    assert_eq!(super::words_of(&[Custody::Hardware]), "hardware");
    assert_eq!(super::words_of(&[Custody::Browser]), "browser");
    assert_eq!(super::words_of(&[Custody::File]), "file");
    assert_eq!(
        super::words_of(&[Custody::File, Custody::Browser, Custody::Hardware]),
        "file and browser and hardware"
    );
}
