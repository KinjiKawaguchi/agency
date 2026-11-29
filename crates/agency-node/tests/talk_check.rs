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
async fn a_node_that_is_not_the_root_says_where_the_root_key_is_checked() {
    let (alice, _) = alice().await;
    let bob = joined_bob(&alice).await;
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
    let current = alice.node.store().load_org(&id("acme")).unwrap();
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
