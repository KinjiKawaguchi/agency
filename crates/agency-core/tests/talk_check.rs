//! `agency talk-check`'s checks (agency#949), each passing and failing: the team's talk custody, the owner's hardware
//! device, and what the team's runtime answers and what its files say, against each other and against the team this
//! node runs and the root it trusts. A runtime that answers for another team (a decoy path, differing pins) fails.
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::talk_check::{
    by_hand, custody, kill_switch, owner_device, paths_to_check, runtime_checks, Check,
    HarnessFiles, Outcome, TalkSetup,
};
use agency_proto::org::{Custody, Device, OrgDefinition, Person, Root};
use agency_proto::runtime::RuntimeError;
use agency_proto::talk_settings::{TalkPath, TalkPathKind, TalkSettingsReport};
use agency_proto::{AccountKey, Id, Timestamp};

const AT: &str = "2026-11-29T12:00:00Z";

/// A change to a report, given another root key to pin.
type Edit = fn(&mut TalkSettingsReport, &str);

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn root() -> AccountKey {
    AccountKey::from_seed([1; 32])
}

fn team() -> HostedTeam {
    HostedTeam::new(
        id("acme"),
        id("app"),
        id("alice"),
        RuntimeCommand::of(vec!["/usr/bin/scrum".into()]),
    )
}

fn org(devices: Vec<Device>) -> OrgDefinition {
    let alice = Person::new(
        id("alice"),
        "Alice",
        id("alice"),
        AccountKey::from_seed([2; 32]).public(),
    )
    .with_devices(devices);
    OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), root().public()),
        AT.into(),
    )
    .with_people(vec![alice])
}

fn device(seed: u8, custody: Option<Custody>) -> Device {
    let key = AccountKey::from_seed([seed; 32]).public();
    let device = Device::new(
        key.device_id(),
        format!("Device {seed}"),
        key,
        Timestamp::parse(AT).unwrap(),
    );
    match custody {
        Some(custody) => device.with_custody(custody),
        None => device,
    }
}

fn paths() -> Vec<TalkPath> {
    let at = |what: &str, path: &str, kind| TalkPath {
        what: what.into(),
        path: path.into(),
        kind,
    };
    vec![
        at("state", "/home/alice/.claude/scrum", TalkPathKind::Dir),
        at("talk", "/home/alice/.claude/scrum/talk", TalkPathKind::Dir),
        at(
            "config",
            "/home/alice/.claude/scrum/config.json",
            TalkPathKind::File,
        ),
        at("socket", "/opt/scrum/.runtime.sock", TalkPathKind::Socket),
        at("socketDir", "/opt/scrum", TalkPathKind::Dir),
        at(
            "writes",
            "/home/alice/.claude/scrum/writes",
            TalkPathKind::Dir,
        ),
    ]
}

/// What a harness set up for this team says.
fn pinned() -> TalkSettingsReport {
    TalkSettingsReport {
        enabled: true,
        root_key: Some(root().public().encoded()),
        owner: Some(id("alice")),
        org: Some(id("acme")),
        team: Some(id("app")),
        custody: vec!["hardware".into()],
        paths: paths(),
    }
}

fn files(config: TalkSettingsReport) -> HarnessFiles {
    HarnessFiles {
        paths: paths(),
        config: Ok(Some(TalkSettingsReport {
            paths: vec![],
            ..config
        })),
        socket_named: false,
    }
}

fn answered(report: TalkSettingsReport) -> Result<TalkSetup, RuntimeError> {
    Ok(TalkSetup {
        takes_messages: true,
        report: Some(report),
    })
}

/// The runtime's checks with this answer and these files, for the org's root, trusted.
fn checks(setup: Result<TalkSetup, RuntimeError>, files: &HarnessFiles) -> Vec<Check> {
    let fingerprint = root().public().fingerprint();
    runtime_checks(&team(), &org(vec![]), Some(&fingerprint), setup, files)
}

fn failed(checks: &[Check]) -> Vec<String> {
    checks
        .iter()
        .filter(|one| one.outcome == Outcome::Failed)
        .map(|one| format!("{}: {}", one.what, one.says))
        .collect()
}

#[test]
fn a_team_left_at_hardware_passes_and_any_other_custody_fails() {
    assert_eq!(
        custody(&team(), &org(vec![])).outcome,
        Outcome::Passed,
        "left out"
    );
    let hardware = team().with_talk_custody(vec![Custody::Hardware]);
    assert_eq!(custody(&hardware, &org(vec![])).outcome, Outcome::Passed);
    for wider in [
        vec![Custody::Hardware, Custody::Browser],
        vec![Custody::File],
        vec![],
    ] {
        let team = team().with_talk_custody(wider.clone());
        assert_eq!(
            custody(&team, &org(vec![])).outcome,
            Outcome::Failed,
            "{wider:?}"
        );
    }
}

#[test]
fn the_owner_passes_only_with_a_hardware_device_and_its_pairing_code_is_said() {
    let none = owner_device(&org(vec![]), &id("alice"), false);
    assert_eq!(none.outcome, Outcome::Failed);
    assert!(none.says.contains("no devices"), "{}", none.says);
    let unsaid = org(vec![device(3, None), device(4, Some(Custody::Browser))]);
    assert_eq!(
        owner_device(&unsaid, &id("alice"), false).outcome,
        Outcome::Failed,
        "listed before custody, and a browser"
    );
    let phone = device(5, Some(Custody::Hardware));
    let code = phone.public_key.pairing_code();
    let check = owner_device(&org(vec![phone]), &id("alice"), false);
    assert_eq!(check.outcome, Outcome::Passed);
    assert!(check.says.contains(&code), "{}", check.says);
}

#[test]
fn a_device_that_states_no_custody_is_named_as_a_file_key_with_how_to_add_it_again() {
    let unsaid = device(3, None);
    let label = unsaid.label.clone();
    let check = owner_device(&org(vec![unsaid]), &id("alice"), false);
    assert_eq!(check.outcome, Outcome::Failed);
    assert!(
        check
            .says
            .contains(&format!("{label}: not stated, counts as a file key")),
        "{}",
        check.says
    );
    assert!(
        check.says.contains(&format!(
            "{label} states no custody, so it counts as a file key: add it again from the app"
        )),
        "{}",
        check.says
    );
}

#[test]
fn a_device_that_states_its_custody_is_listed_with_it_and_needs_no_adding_again() {
    let browser = device(4, Some(Custody::Browser));
    let file = device(6, Some(Custody::File));
    let failing = owner_device(
        &org(vec![browser.clone(), file.clone()]),
        &id("alice"),
        false,
    );
    assert_eq!(failing.outcome, Outcome::Failed);
    assert!(
        failing
            .says
            .contains(&format!("{}: browser", browser.label)),
        "{}",
        failing.says
    );
    assert!(
        failing.says.contains(&format!("{}: file", file.label)),
        "{}",
        failing.says
    );
    assert!(!failing.says.contains("add it again"), "{}", failing.says);
    let phone = device(5, Some(Custody::Hardware));
    let passing = owner_device(
        &org(vec![phone.clone(), device(3, None)]),
        &id("alice"),
        false,
    );
    assert_eq!(passing.outcome, Outcome::Passed);
    assert!(
        passing.says.contains(&format!("{}: hardware", phone.label)),
        "{}",
        passing.says
    );
    assert!(
        passing.says.contains("not stated, counts as a file key"),
        "{}",
        passing.says
    );
}

#[test]
fn a_node_reached_from_this_machine_only_names_the_app_here_and_not_the_phone() {
    let local = owner_device(&org(vec![]), &id("alice"), true);
    assert_eq!(local.outcome, Outcome::Failed);
    assert!(
        local
            .says
            .contains("add the app on this machine again, with a key the hardware keeps"),
        "{}",
        local.says
    );
    assert!(
        local.says.contains("no phone can reach this node"),
        "{}",
        local.says
    );
    assert!(local.says.contains("with the app's"), "{}", local.says);
    assert!(
        !local.says.contains("add the phone again"),
        "{}",
        local.says
    );
    assert!(!local.says.contains("the phone's"), "{}", local.says);
    let phone = device(5, Some(Custody::Hardware));
    let passing = owner_device(&org(vec![phone]), &id("alice"), true);
    assert_eq!(passing.outcome, Outcome::Passed);
    assert!(
        passing.says.contains("in the app on this machine"),
        "{}",
        passing.says
    );
    assert!(!passing.says.contains("on the phone"), "{}", passing.says);
}

#[test]
fn a_node_others_can_reach_keeps_the_words_about_the_phone() {
    let reachable = owner_device(&org(vec![]), &id("alice"), false);
    assert!(
        reachable.says.contains("add the phone again from the app"),
        "{}",
        reachable.says
    );
    assert!(reachable.says.contains("the phone's"), "{}", reachable.says);
    assert!(
        !reachable.says.contains("this machine"),
        "{}",
        reachable.says
    );
    let phone = device(5, Some(Custody::Hardware));
    let passing = owner_device(&org(vec![phone]), &id("alice"), false);
    assert!(passing.says.contains("on the phone"), "{}", passing.says);
}

#[test]
fn a_harness_pinned_to_this_team_and_root_passes_every_check() {
    let all = checks(answered(pinned()), &files(pinned()));
    assert_eq!(failed(&all), Vec::<String>::new());
    assert!(
        all.iter().all(|one| one.outcome == Outcome::Passed),
        "{all:?}"
    );
}

#[test]
fn each_differing_pin_fails_in_the_answer_and_in_the_file() {
    let other_root = AccountKey::from_seed([9; 32]).public().encoded();
    let edits: [(&str, Edit); 6] = [
        ("enabled", |one, _| one.enabled = false),
        ("rootKey", |one, other| one.root_key = Some(other.into())),
        ("owner", |one, _| {
            one.owner = Some(Id::parse("bob").unwrap())
        }),
        ("org", |one, _| one.org = Some(Id::parse("other").unwrap())),
        ("team", |one, _| one.team = None),
        ("custody", |one, _| {
            one.custody = vec!["hardware".into(), "browser".into()]
        }),
    ];
    for (field, edit) in edits {
        let mut wrong = pinned();
        edit(&mut wrong, &other_root);
        let in_the_answer = failed(&checks(answered(wrong.clone()), &files(pinned())));
        let answer_label = format!("runtime.talk.{field} (the runtime's answer)");
        assert!(
            in_the_answer
                .iter()
                .any(|one| one.starts_with(&answer_label)),
            "{field}: {in_the_answer:?}"
        );
        assert!(
            in_the_answer.iter().any(|one| one.contains("differ")),
            "{field}: the answer and the file differ"
        );
        let in_the_file = failed(&checks(answered(wrong.clone()), &files(wrong)));
        let file_label = format!("runtime.talk.{field} (config.json)");
        assert!(
            in_the_file.iter().any(|one| one.starts_with(&file_label)),
            "{field}: {in_the_file:?}"
        );
    }
}

#[test]
fn a_root_this_node_does_not_trust_fails_though_the_org_names_it() {
    let all = runtime_checks(
        &team(),
        &org(vec![]),
        Some("not-the-fingerprint"),
        answered(pinned()),
        &files(pinned()),
    );
    let failures = failed(&all);
    assert!(
        failures
            .iter()
            .any(|one| one.contains("not the fingerprint this node trusts")),
        "{failures:?}"
    );
}

#[test]
fn a_decoy_path_in_the_answer_fails() {
    let mut decoy = pinned();
    decoy.paths[1].path = "/tmp/open/talk".into();
    let failures = failed(&checks(answered(decoy), &files(pinned())));
    assert!(
        failures.iter().any(|one| one.starts_with("the runtime's talk path") && one.contains("/tmp/open/talk")),
        "{failures:?}"
    );
    let mut missing = pinned();
    missing.paths.retain(|one| one.what != "socket");
    let failures = failed(&checks(answered(missing), &files(pinned())));
    assert!(
        failures
            .iter()
            .any(|one| one.starts_with("the runtime's socket path")),
        "{failures:?}"
    );
}

#[test]
fn a_runtime_without_the_op_or_the_message_ops_or_an_answer_is_said() {
    let without = Ok(TalkSetup {
        takes_messages: false,
        report: None,
    });
    let all = checks(without, &files(pinned()));
    assert!(failed(&all)
        .iter()
        .any(|one| one.starts_with("the runtime's ops")));
    let missing = failed(&all);
    assert!(
        missing
            .iter()
            .any(|one| one.starts_with("the runtime's answer") && one.contains("talkSettings")),
        "an older harness fails: {missing:?}"
    );
    let silent = Err(RuntimeError {
        status: 503,
        message: "not running".into(),
    });
    assert!(failed(&checks(silent, &files(pinned())))
        .iter()
        .any(|one| one.starts_with("the runtime:")));
}

#[test]
fn a_config_json_without_runtime_talk_or_unread_fails() {
    let none = HarnessFiles {
        paths: paths(),
        config: Ok(None),
        socket_named: false,
    };
    assert!(failed(&checks(answered(pinned()), &none))
        .iter()
        .any(|one| one.contains("has no runtime.talk")));
    let unread = HarnessFiles {
        paths: paths(),
        config: Err("permission denied".into()),
        socket_named: false,
    };
    assert!(failed(&checks(answered(pinned()), &unread))
        .iter()
        .any(|one| one.contains("cannot be read")));
}

#[test]
fn the_way_back_and_the_live_rounds_are_steps_by_hand_never_passed() {
    let way_back = kill_switch(&team());
    assert_eq!(way_back.outcome, Outcome::ByHand);
    assert!(
        way_back.says.contains("runtime.talk.enabled"),
        "{}",
        way_back.says
    );
    let steps = by_hand();
    assert!(steps.iter().all(|one| one.outcome == Outcome::ByHand));
    for what in [
        "the guard's sessions",
        "one round from the phone",
        "a held reply",
        "a browser device",
        "an agent away",
    ] {
        assert!(steps.iter().any(|one| one.what == what), "{what}");
    }
}

#[test]
fn an_empty_custody_is_said_to_stop_the_owners_messages_and_not_agent_messages() {
    let off = custody(&team().with_talk_custody(vec![]), &org(vec![]));
    assert_eq!(off.outcome, Outcome::Failed);
    assert!(
        off.says
            .contains("the owner's messages to this team are off"),
        "{}",
        off.says
    );
    assert!(
        off.says.contains("only runtime.talk.enabled false"),
        "{}",
        off.says
    );
}

#[test]
fn without_the_runtimes_answer_a_pin_the_file_holds_is_not_yet_a_pass() {
    let older = Ok(TalkSetup {
        takes_messages: true,
        report: None,
    });
    let all = checks(older, &files(pinned()));
    let file_lines: Vec<&Check> = all
        .iter()
        .filter(|one| one.what.ends_with("(config.json)"))
        .collect();
    assert_eq!(file_lines.len(), 6, "{all:?}");
    assert!(
        file_lines.iter().all(|one| one.outcome == Outcome::NotHere),
        "{file_lines:?}"
    );
    let failures = failed(&all);
    assert_eq!(
        failures.len(),
        1,
        "only the missing answer fails, and nothing passes on the file's word: {failures:?}"
    );
    assert!(
        failures[0].starts_with("the runtime's answer"),
        "{failures:?}"
    );

    let mut wrong = pinned();
    wrong.owner = Some(Id::parse("bob").unwrap());
    let older = Ok(TalkSetup {
        takes_messages: true,
        report: None,
    });
    let failures = failed(&checks(older, &files(wrong)));
    assert!(
        failures
            .iter()
            .any(|one| one.starts_with("runtime.talk.owner (config.json)")),
        "a wrong pin fails all the same"
    );
}

/// The runtime's own place for its socket, in a private directory the harness made (not the one the node derives).
fn moved_socket(report: &mut TalkSettingsReport) {
    report.paths[3].path = "/run/user/1000/scrum-harness/3425392854/.runtime.sock".into();
    report.paths[4].path = "/run/user/1000/scrum-harness/3425392854".into();
}

#[test]
fn the_socket_the_runtime_says_is_the_place_when_the_team_names_none() {
    let mut said = pinned();
    moved_socket(&mut said);
    let all = checks(answered(said.clone()), &files(pinned()));
    assert!(failed(&all).is_empty(), "{:?}", failed(&all));
    let (paths, extra) = paths_to_check(&files(pinned()), Some(&said));
    assert!(extra.is_empty());
    let socket = paths.iter().find(|one| one.what == "socket").unwrap();
    let directory = paths.iter().find(|one| one.what == "socketDir").unwrap();
    assert_eq!(
        (socket.path.as_str(), directory.path.as_str()),
        (
            "/run/user/1000/scrum-harness/3425392854/.runtime.sock",
            "/run/user/1000/scrum-harness/3425392854"
        ),
        "the places that are checked for their owner and mode are the runtime's"
    );
    // The paths of the state are still this node's own: a decoy there fails as it did.
    said.paths[1].path = "/tmp/open/talk".into();
    assert!(failed(&checks(answered(said), &files(pinned())))
        .iter()
        .any(|one| one.starts_with("the runtime's talk path")));
}

#[test]
fn a_socket_the_team_names_is_this_nodes_to_expect_and_a_runtime_that_says_another_fails() {
    let mut said = pinned();
    moved_socket(&mut said);
    let mut named = files(pinned());
    named.socket_named = true;
    let failures = failed(&checks(answered(said.clone()), &named));
    assert!(
        failures
            .iter()
            .any(|one| one.starts_with("the runtime's socket path")),
        "{failures:?}"
    );
    assert!(
        failures
            .iter()
            .any(|one| one.starts_with("the runtime's socketDir path")),
        "{failures:?}"
    );
    let (paths, _) = paths_to_check(&named, Some(&said));
    assert_eq!(
        paths, named.paths,
        "the node's own expectation is what is checked"
    );
}

#[test]
fn a_runtime_that_says_no_socket_or_one_that_is_not_in_the_directory_it_names_fails() {
    // No socket in the answer: the expectation stays and the runtime fails for not saying where it is.
    let mut none = pinned();
    none.paths.retain(|one| one.what != "socket");
    let failures = failed(&checks(answered(none), &files(pinned())));
    assert!(
        failures
            .iter()
            .any(|one| one.starts_with("the runtime's socket path")),
        "{failures:?}"
    );
    // A socket that is not in its directory, or a relative one.
    let mut apart = pinned();
    moved_socket(&mut apart);
    apart.paths[4].path = "/run/user/1000/scrum-harness/other".into();
    let failures = failed(&checks(answered(apart.clone()), &files(pinned())));
    assert!(
        failures
            .iter()
            .any(|one| one.starts_with("the runtime's socket and its directory")),
        "{failures:?}"
    );
    let (paths, extra) = paths_to_check(&files(pinned()), Some(&apart));
    assert_eq!(extra.len(), 1);
    assert!(
        paths
            .iter()
            .all(|one| one.what != "socket" && one.what != "socketDir"),
        "nothing the runtime said is judged as a pass"
    );
    let mut relative = pinned();
    relative.paths[3].path = ".runtime.sock".into();
    relative.paths[4].path = ".".into();
    let (paths, _) = paths_to_check(&files(pinned()), Some(&relative));
    assert_eq!(
        paths,
        files(pinned()).paths,
        "a relative place is not taken"
    );
}

#[test]
fn the_store_of_write_records_is_the_one_this_node_expects_and_a_harness_without_one_is_not_a_failure(
) {
    // The runtime says the store is where this node expects it: passed.
    let all = checks(answered(pinned()), &files(pinned()));
    let writes = all
        .iter()
        .find(|one| one.what == "the runtime's writes path")
        .unwrap();
    assert_eq!(writes.outcome, Outcome::Passed, "{}", writes.says);
    // A runtime that says another place for it fails, as it does for any other path.
    let mut decoy = pinned();
    decoy
        .paths
        .iter_mut()
        .find(|one| one.what == "writes")
        .unwrap()
        .path = "/tmp/open/writes".into();
    let failures = failed(&checks(answered(decoy), &files(pinned())));
    assert!(
        failures
            .iter()
            .any(|one| one.starts_with("the runtime's writes path")
                && one.contains("/tmp/open/writes")),
        "{failures:?}"
    );
    // A harness before writeId says none: nothing to check there, and no failure.
    let mut older = pinned();
    older.paths.retain(|one| one.what != "writes");
    let all = checks(answered(older), &files(pinned()));
    let writes = all
        .iter()
        .find(|one| one.what == "the runtime's writes path")
        .unwrap();
    assert_eq!(writes.outcome, Outcome::NotHere, "{}", writes.says);
    assert!(failed(&all).is_empty(), "{:?}", failed(&all));
}

/// The org's definition in units, its team `app` taking messages from `custody` (`None`: it says nothing).
fn in_units(custody: Option<Vec<Custody>>) -> OrgDefinition {
    let written = org(vec![]).with_teams(vec![agency_proto::org::TeamPlace::new(
        id("app"),
        "App",
        "https://alice.example",
    )]);
    let mut body = agency_proto::org_units::lift(&written).unwrap();
    let at = body.units().position(|one| one.id == id("app")).unwrap();
    let unit = body.units_mut()[at].clone();
    body.units_mut()[at] = unit.with_talk_custody(custody);
    body
}

#[test]
fn the_orgs_setting_is_checked_in_place_of_this_nodes() {
    let browsers = vec![Custody::Hardware, Custody::Browser];
    let set = custody(&team(), &in_units(Some(vec![Custody::Hardware])));
    assert_eq!(set.outcome, Outcome::Passed);
    assert!(set.says.contains("set by the org"), "{}", set.says);
    let wide = custody(&team(), &in_units(Some(browsers.clone())));
    assert_eq!(wide.outcome, Outcome::Failed);
    assert!(
        wide.says.contains("the org lets browsers write"),
        "{}",
        wide.says
    );
    let own_wrong = team().with_talk_custody(vec![]);
    assert_eq!(
        custody(&own_wrong, &in_units(Some(vec![Custody::Hardware]))).outcome,
        Outcome::Passed,
        "this node's setting is not read while the org sets one"
    );
    assert_eq!(
        custody(&own_wrong, &in_units(None)).outcome,
        Outcome::Failed
    );
}
