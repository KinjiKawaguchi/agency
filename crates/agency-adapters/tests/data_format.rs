//! The data directory's `format`: a new directory gets the first, and the first version of an org written in units
//! the node saves raises it, so that a release that cannot read units stops at start.
use agency_adapters::files::DataDir;
use agency_core::data_format::{check, CURRENT, FIRST, UNITS};
use agency_core::ports::OrgStore;
use agency_proto::keys::AccountKey;
use agency_proto::org::{Department, Person, Root, TeamPlace};
use agency_proto::signed::{Kind, Signed};
use agency_proto::{Id, OrgDefinition};

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

/// Version 1 of acme with departments and teams, and the version that moves it to units.
fn versions() -> (agency_proto::org::SignedOrg, agency_proto::org::SignedOrg) {
    let key = AccountKey::from_seed([7; 32]);
    let body = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), key.public()),
        "2026-11-28T00:00:00Z".into(),
    )
    .with_departments(vec![Department {
        id: id("dev"),
        label: "Dev".into(),
        parent: None,
        head: None,
    }])
    .with_people(vec![Person::new(
        id("owner"),
        "Alice",
        id("alice"),
        key.public(),
    )])
    .with_teams(vec![TeamPlace::new(
        id("app"),
        "App",
        "https://one.example.com",
    )]);
    let first = Signed::sign(Kind::Org, body, id("alice"), &key).unwrap();
    let mut moved = agency_proto::org_units::lift(&first.body).unwrap();
    moved.version = 2;
    moved.prev = Some(first.digest());
    let moved = Signed::sign(Kind::Org, moved, id("alice"), &key).unwrap();
    (first, moved)
}

fn format_of(data: &DataDir) -> String {
    std::fs::read_to_string(data.root().join("format")).unwrap()
}

#[test]
fn a_version_in_units_raises_the_format_and_one_with_departments_does_not() {
    let dir = tempfile::tempdir().unwrap();
    let data = DataDir::new(dir.path().join("node"));
    std::fs::create_dir_all(data.root()).unwrap();
    data.ensure_format().unwrap();
    assert_eq!(
        format_of(&data).trim(),
        FIRST.to_string(),
        "a new directory gets the first"
    );
    let (first, moved) = versions();
    data.save_org(&first).unwrap();
    assert_eq!(format_of(&data).trim(), FIRST.to_string());
    data.save_org(&moved).unwrap();
    assert_eq!(format_of(&data).trim(), UNITS.to_string());
    data.save_org(&moved).unwrap();
    assert_eq!(format_of(&data).trim(), UNITS.to_string(), "and stays");
}

#[test]
fn this_release_reads_units_and_refuses_what_is_newer() {
    assert_eq!(CURRENT, UNITS);
    assert!(check(UNITS).is_ok());
    assert!(check(UNITS + 1).is_err());
}

#[test]
fn a_version_in_units_is_not_written_when_the_format_cannot_be_raised() {
    let dir = tempfile::tempdir().unwrap();
    let data = DataDir::new(dir.path().join("node"));
    std::fs::create_dir_all(data.root()).unwrap();
    let (first, moved) = versions();
    data.save_org(&first).unwrap();
    // A `format` that cannot be read stands for any raise that fails.
    std::fs::remove_file(data.root().join("format")).ok();
    std::fs::create_dir(data.root().join("format")).unwrap();
    assert!(data.save_org(&moved).is_err());
    let org = &moved.body.org;
    assert_eq!(
        data.load_org(org).unwrap(),
        Some(first.clone()),
        "the version before stays current"
    );
    assert_eq!(
        data.load_org_version(org, moved.body.version).unwrap(),
        None,
        "and nothing of the move was kept"
    );
}
