//! `agency talk-check`'s checks (agency#949), each passing and failing: the team's talk custody, the owner's hardware
//! device, and what the team's runtime answers and what its files say, against each other and against the team this
//! node runs and the root it trusts. A runtime that answers for another team (a decoy path, differing pins) fails.
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::talk_check::{
    by_hand, custody, kill_switch, owner_device, runtime_checks, Check, HarnessFiles, Outcome,
    TalkSetup,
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
    assert_eq!(custody(&team()).outcome, Outcome::Passed, "left out");
    let hardware = team().with_talk_custody(vec![Custody::Hardware]);
    assert_eq!(custody(&hardware).outcome, Outcome::Passed);
    for wider in [
        vec![Custody::Hardware, Custody::Browser],
        vec![Custody::File],
        vec![],
    ] {
        let team = team().with_talk_custody(wider.clone());
        assert_eq!(custody(&team).outcome, Outcome::Failed, "{wider:?}");
    }
}

#[test]
fn the_owner_passes_only_with_a_hardware_device_and_its_pairing_code_is_said() {
    assert_eq!(
        owner_device(&org(vec![]), &id("alice")).outcome,
        Outcome::Failed
    );
    let unsaid = org(vec![device(3, None), device(4, Some(Custody::Browser))]);
    assert_eq!(
        owner_device(&unsaid, &id("alice")).outcome,
        Outcome::Failed,
        "listed before custody, and a browser"
    );
    let phone = device(5, Some(Custody::Hardware));
    let code = phone.public_key.pairing_code();
    let check = owner_device(&org(vec![phone]), &id("alice"));
    assert_eq!(check.outcome, Outcome::Passed);
    assert!(check.says.contains(&code), "{}", check.says);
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
    };
    assert!(failed(&checks(answered(pinned()), &none))
        .iter()
        .any(|one| one.contains("has no runtime.talk")));
    let unread = HarnessFiles {
        paths: paths(),
        config: Err("permission denied".into()),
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
fn an_empty_custody_is_said_to_be_the_way_back() {
    let off = custody(&team().with_talk_custody(vec![]));
    assert_eq!(off.outcome, Outcome::Failed);
    assert!(off.says.contains("the way back"), "{}", off.says);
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
