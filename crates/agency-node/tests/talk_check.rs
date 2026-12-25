//! `agency talk-check` on a node (agency#949): the root key's checks on the root's node (in the keychain, apart from the
//! account key) and their absence elsewhere, this node's release and `agentMessages`, and the team runtime's answer
//! reaching the checks.
mod common;

use agency_core::talk_check::{self, Check, HarnessFiles, Outcome};
use agency_proto::talk_settings::TalkSettingsReport;
use common::{alice, id, joined_bob, Running};

async fn run(running: &Running, files: HarnessFiles) -> Vec<Check> {
    talk_check::run(&running.node, &id("acme"), &id("app"), files)
        .await
        .unwrap()
        .checks
}

fn no_files() -> HarnessFiles {
    HarnessFiles {
        paths: vec![],
        config: Ok(None),
        socket_named: false,
    }
}

fn find<'a>(checks: &'a [Check], what: &str) -> &'a Check {
    checks
        .iter()
        .find(|one| one.what.starts_with(what))
        .unwrap_or_else(|| panic!("no check {what}: {checks:?}"))
}

#[tokio::test]
async fn the_root_key_passes_in_the_keychain_and_apart_from_the_account_key() {
    let (alice, _) = alice().await;
    alice.root_keys.ask_presence(true);
    let checks = run(&alice, no_files()).await;
    assert_eq!(
        find(&checks, "the root key, in the keychain").outcome,
        Outcome::Passed
    );
    assert_eq!(
        find(&checks, "the root key, not the account key").outcome,
        Outcome::Passed
    );

    alice.root_keys.ask_presence(false);
    let checks = run(&alice, no_files()).await;
    let in_files = find(&checks, "the root key, in the keychain");
    assert_eq!(in_files.outcome, Outcome::Failed, "{}", in_files.says);
}

#[tokio::test]
async fn a_node_on_loopback_names_the_app_on_this_machine_for_a_missing_hardware_device() {
    let (alice, _) = alice().await;
    let checks = run(&alice, no_files()).await;
    let owner = find(&checks, "the owner's hardware device");
    assert_eq!(owner.outcome, Outcome::Failed, "{}", owner.says);
    assert!(
        owner.says.contains("add the app on this machine again"),
        "{}",
        owner.says
    );
    assert!(
        !owner.says.contains("add the phone again"),
        "{}",
        owner.says
    );
}

#[tokio::test]
async fn a_node_that_is_not_the_root_says_where_the_root_key_is_checked() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
    // The team runs on bob's node once the definition places it there (agency#4219).
    agency_core::peer_about::read_origin(&alice.node, &id("acme"), &bob.url())
        .await
        .unwrap();
    alice
        .clock
        .advance(agency_proto::clock::Duration::minutes(1));
    agency_core::orgs::move_team(&alice.node, &id("acme"), &id("app"), bob.url()).unwrap();
    agency_core::outbox::deliver_due(&alice.node).await.unwrap();
    bob.node
        .update_config(|config| {
            let runtime = agency_core::config::RuntimeCommand::of(vec!["/nonexistent".into()]);
            config.teams.push(agency_core::config::HostedTeam::new(
                id("acme"),
                id("app"),
                id("alice"),
                runtime,
            ));
        })
        .unwrap();
    let checks = run(&bob, no_files()).await;
    let here = find(&checks, "the root key, in the keychain");
    assert_eq!(here.outcome, Outcome::NotHere);
    assert!(here.says.contains("run talk-check there"), "{}", here.says);
}

#[tokio::test]
async fn this_nodes_release_is_said_with_whether_it_lists_agent_messages() {
    let (alice, _) = alice().await;
    let checks = run(&alice, no_files()).await;
    let mine = find(&checks, "this node");
    let lists = agency_core::about::this_node()
        .capabilities
        .iter()
        .any(|one| one == talk_check::AGENT_MESSAGES);
    assert_eq!(mine.outcome == Outcome::Passed, lists, "{}", mine.says);
    assert!(
        mine.says.contains(agency_core::about::NODE_VERSION),
        "{}",
        mine.says
    );
}

#[tokio::test]
async fn the_runtimes_answer_reaches_the_checks() {
    let (alice, memory) = alice().await;
    let checks = run(&alice, no_files()).await;
    let silent = find(&checks, "the runtime's answer");
    assert_eq!(
        silent.outcome,
        Outcome::Failed,
        "the memory runtime reports no talkSettings yet, which fails"
    );

    memory.lock().unwrap().talk_settings = Some(TalkSettingsReport {
        enabled: true,
        root_key: None,
        owner: Some(id("bob")),
        org: Some(id("acme")),
        team: Some(id("app")),
        custody: vec!["hardware".into()],
        paths: vec![],
    });
    let checks = run(&alice, no_files()).await;
    assert_eq!(
        find(&checks, "runtime.talk.owner (the runtime's answer)").outcome,
        Outcome::Failed
    );
    assert_eq!(
        find(&checks, "runtime.talk.rootKey (the runtime's answer)").outcome,
        Outcome::Failed
    );
    assert_eq!(
        find(&checks, "runtime.talk.team (the runtime's answer)").outcome,
        Outcome::Passed
    );
}

#[tokio::test]
async fn a_root_key_that_is_the_account_key_fails() {
    let (alice, _) = alice().await;
    // A version whose root key is the account key, as an org made before root keys of their own were: kept as it
    // is, since only the root key the node holds signs a version.
    let current = alice.node.store().load_org(&id("acme")).unwrap().unwrap();
    let mut body = agency_proto::OrgDefinition::successor_of(&current, current.body.at.clone());
    body.root.public_key = alice.node.key().public();
    let next =
        agency_proto::Signed::sign(agency_proto::Kind::Org, body, id("alice"), alice.node.key())
            .unwrap();
    alice.node.store().save_org(&next).unwrap();
    let checks = run(&alice, no_files()).await;
    let apart = find(&checks, "the root key, not the account key");
    assert_eq!(apart.outcome, Outcome::Failed, "{}", apart.says);
    assert!(apart.says.contains("root-rotate"), "{}", apart.says);
}

/// The runtime's own place for its socket (a private directory it made) is the place that is checked, by its owner and
/// its mode: a directory that others can reach fails, so taking the runtime's word does not weaken the check.
#[tokio::test]
async fn the_socket_the_runtime_says_is_the_one_whose_directory_is_checked() {
    use agency_adapters::talk_paths;
    use agency_proto::talk_settings::{TalkPath, TalkPathKind};
    use std::os::unix::fs::PermissionsExt;
    let (alice, memory) = alice().await;
    let root = tempfile::TempDir::new().unwrap();
    let directory = root.path().join("private");
    std::fs::create_dir(&directory).unwrap();
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o700)).unwrap();
    let socket = directory.join(".runtime.sock");
    let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600)).unwrap();
    let at = |what: &str, path: &std::path::Path, kind| TalkPath {
        what: what.into(),
        path: path.display().to_string(),
        kind,
    };
    let old_place = std::path::Path::new("/opt/scrum");
    memory.lock().unwrap().talk_settings = Some(TalkSettingsReport {
        enabled: true,
        root_key: None,
        owner: Some(id("alice")),
        org: Some(id("acme")),
        team: Some(id("app")),
        custody: vec!["hardware".into()],
        paths: vec![
            at("socket", &socket, TalkPathKind::Socket),
            at("socketDir", &directory, TalkPathKind::Dir),
        ],
    });
    let expected = vec![
        at(
            "socket",
            &old_place.join(".runtime.sock"),
            TalkPathKind::Socket,
        ),
        at("socketDir", old_place, TalkPathKind::Dir),
    ];
    let files = |named| HarnessFiles {
        paths: expected.clone(),
        config: Ok(None),
        socket_named: named,
    };
    let owner = talk_paths::owner_of(root.path()).unwrap();

    // The configuration names no socket: the runtime's place is the one, and its owner and mode pass.
    let found = talk_check::run(&alice.node, &id("acme"), &id("app"), files(false))
        .await
        .unwrap();
    assert_eq!(
        find(&found.checks, "the runtime's socket path").outcome,
        Outcome::Passed
    );
    assert_eq!(
        find(&found.checks, "the runtime's socketDir path").outcome,
        Outcome::Passed
    );
    let judged: Vec<Check> = found
        .paths
        .iter()
        .map(|one| talk_paths::check(one, owner))
        .collect();
    assert!(
        judged.iter().any(|one| one.what.contains("socketDir")
            && one.what.contains("private")
            && one.outcome == Outcome::Passed),
        "{judged:?}"
    );

    // The same place, with a directory that others can reach: the check that is not weakened fails.
    std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o755)).unwrap();
    let found = talk_check::run(&alice.node, &id("acme"), &id("app"), files(false))
        .await
        .unwrap();
    let judged: Vec<Check> = found
        .paths
        .iter()
        .map(|one| talk_paths::check(one, owner))
        .collect();
    let open = judged
        .iter()
        .find(|one| one.what.contains("socketDir"))
        .unwrap();
    assert_eq!(open.outcome, Outcome::Failed, "{}", open.says);
    assert!(open.says.contains("chmod 700"), "{}", open.says);

    // A configuration that names the socket keeps its expectation, and a runtime that says another fails.
    let found = talk_check::run(&alice.node, &id("acme"), &id("app"), files(true))
        .await
        .unwrap();
    assert_eq!(
        find(&found.checks, "the runtime's socket path").outcome,
        Outcome::Failed
    );
}

#[tokio::test]
async fn what_was_kept_of_the_other_nodes_that_cannot_be_read_is_a_failed_check_that_names_the_file(
) {
    let (alice, _) = alice().await;
    let abouts = alice.data_dir().join("about").join("acme.json");
    std::fs::create_dir_all(abouts.parent().unwrap()).unwrap();
    std::fs::write(&abouts, "{ not an about").unwrap();
    let checks = run(&alice, no_files()).await;
    let others = find(&checks, "the org's other nodes");
    assert_eq!(others.outcome, Outcome::Failed, "{}", others.says);
    assert!(others.says.contains("about/acme.json"), "{}", others.says);
}
