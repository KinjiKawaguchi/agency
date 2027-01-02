//! The CLI's choices that decide what a node does: `init --no-local-clients`, the state directory a team on this
//! node needs, and the confirmations of `join` and `device-add`, which take no answer from a pipe. Each is run through the `agency` binary, as the owner types it.
mod common;

use agency_adapters::files::DataDir;
use agency_core::config::NodeConfig;
use agency_core::invites;
use agency_core::ports::ConfigStore;
use agency_proto::Role;
use common::{alice, id};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Output, Stdio};
use tempfile::TempDir;

/// Runs `agency --dir <dir> <args>`, with `stdin` as what is typed (none when it is `None`).
fn agency(dir: &Path, args: &[&str], stdin: Option<&str>) -> Output {
    let mut child = common::agency_in(dir)
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(typed) = stdin {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(typed.as_bytes())
            .unwrap();
    }
    child.wait_with_output().unwrap()
}

/// `agency` run off the async runtime, so that a node the test serves keeps answering it.
async fn agency_async(dir: PathBuf, args: Vec<String>, stdin: Option<String>) -> Output {
    tokio::task::spawn_blocking(move || {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        agency(&dir, &args, stdin.as_deref())
    })
    .await
    .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// `agency init` for account `account` in `dir`, with `extra` arguments.
fn init(dir: &Path, account: &str, extra: &[&str]) -> Output {
    let mut args = vec!["init", "--account", account, "--label", account];
    args.extend(["--url", "http://127.0.0.1:1", "--listen", "127.0.0.1:1"]);
    args.extend(extra);
    let made = agency(dir, &args, None);
    if made.status.success() {
        common::allow_local_origins(dir);
    }
    made
}

fn config_of(dir: &Path) -> NodeConfig {
    DataDir::new(dir.to_owned()).load_config().unwrap()
}

#[test]
fn init_writes_whether_the_node_admits_local_clients_as_it_is_told() {
    let root = TempDir::new().unwrap();
    const HINT: &str = "Every process on this machine that reaches 127.0.0.1 is admitted";

    let shared = root.path().join("shared");
    let output = init(&shared, "alice", &["--no-local-clients"]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(
        !config_of(&shared).local_clients,
        "--no-local-clients refuses local clients"
    );
    assert!(!text(&output.stdout).contains(HINT), "and says no hint");

    let own = root.path().join("own");
    let output = init(&own, "alice", &[]);
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(
        config_of(&own).local_clients,
        "without it, local clients are admitted"
    );
    assert!(
        text(&output.stdout).contains(HINT),
        "and the hint says so: {}",
        text(&output.stdout)
    );
}

#[test]
fn a_team_on_this_node_needs_a_state_directory_and_nothing_changes_without_one() {
    let root = TempDir::new().unwrap();
    let dir = root.path().join("node");
    assert!(init(&dir, "alice", &[]).status.success());
    let created = agency(
        &dir,
        &["org-create", "--org", "acme", "--label", "Acme"],
        None,
    );
    assert!(created.status.success(), "{}", text(&created.stderr));
    let keys = root.path().join("node-config/agency/root-keys/acme");
    let kept = std::fs::read_dir(&keys).map_or(0, |found| found.count());
    assert_eq!(
        kept,
        1,
        "the root key is in the test's own directory ({})",
        keys.display()
    );

    let args = [
        "team-add", "--org", "acme", "--team", "app", "--label", "App",
    ];
    let refused = agency(&dir, &args, None);
    assert!(!refused.status.success());
    assert!(
        text(&refused.stderr).contains("a team on this node needs --state-dir"),
        "{}",
        text(&refused.stderr)
    );
    assert!(config_of(&dir).teams.is_empty(), "no team in config.json");
    let status = text(&agency(&dir, &["status"], None).stdout);
    assert!(
        status.contains("Org acme (Acme), version 1,") && status.contains("teams: \n"),
        "the org has no new version and no team: {status}"
    );

    let state = root.path().join("state");
    let added = agency(
        &dir,
        &[&args[..], &["--state-dir", state.to_str().unwrap()]].concat(),
        None,
    );
    assert!(added.status.success(), "{}", text(&added.stderr));
    assert_eq!(config_of(&dir).teams.len(), 1, "with one, it is added");
}

#[tokio::test]
async fn join_asks_before_it_joins_unless_told_yes() {
    let (alice, _) = alice().await;
    // The CLI signs its join with the machine's time, which alice's node checks against its own.
    let now = agency_proto::clock::OffsetDateTime::now_utc();
    alice.clock.set(&agency_proto::clock::format(now));
    let link = || invites::invite(&alice.node, &id("acme"), None, Role::Member).unwrap();
    let root = TempDir::new().unwrap();
    let is_member = |dir: &Path| {
        let status = text(&agency(dir, &["status"], None).stdout);
        status.contains("Org acme (Acme)") && status.contains(", member,")
    };

    for (name, answer) in [("bob", "n\n"), ("carol", "\n")] {
        let dir = root.path().join(name);
        assert!(init(&dir, name, &[]).status.success());
        let args = vec!["join".to_owned(), link()];
        let output = agency_async(dir.clone(), args, Some(answer.into())).await;
        assert!(!output.status.success(), "{answer:?} is no");
        assert!(
            text(&output.stdout).contains("Join the org \"Acme\" (acme)?"),
            "it asked: {}",
            text(&output.stdout)
        );
        assert!(
            text(&output.stderr).contains("joining was cancelled"),
            "{}",
            text(&output.stderr)
        );
        assert!(!is_member(&dir), "{name} did not join");
    }

    // A "y" from a pipe is no answer: any process of this OS user could type it for the person.
    let dave = root.path().join("dave");
    assert!(init(&dave, "dave", &[]).status.success());
    let output = agency_async(
        dave.clone(),
        vec!["join".into(), link()],
        Some("y\n".into()),
    )
    .await;
    assert!(!output.status.success(), "a piped y does not join");
    assert!(
        text(&output.stdout).contains("taken only when it is typed at a terminal"),
        "it says why: {}",
        text(&output.stdout)
    );
    assert!(!is_member(&dave), "dave did not join");

    let erin = root.path().join("erin");
    assert!(init(&erin, "erin", &[]).status.success());
    let args = vec!["join".to_owned(), link(), "--yes".to_owned()];
    let output = agency_async(erin.clone(), args, None).await;
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert!(
        !text(&output.stdout).contains("Join the org"),
        "--yes asks nothing: {}",
        text(&output.stdout)
    );
    assert!(is_member(&erin), "--yes joins without an answer");
}

#[test]
fn device_add_takes_no_answer_from_a_pipe() {
    let root = TempDir::new().unwrap();
    let dir = root.path().join("alice");
    assert!(init(&dir, "alice", &[]).status.success());
    let org = agency(
        &dir,
        &["org-create", "--org", "acme", "--label", "Acme"],
        None,
    );
    assert!(org.status.success(), "{}", text(&org.stderr));
    let requested = || {
        let opened =
            agency_node::open(DataDir::new(dir.clone()), agency_node::Overrides::default())
                .unwrap();
        agency_core::devices::pending_requests(&opened.node)
            .unwrap()
            .len()
    };
    {
        let opened =
            agency_node::open(DataDir::new(dir.clone()), agency_node::Overrides::default())
                .unwrap();
        let input = agency_proto::client::DeviceRequestInput {
            label: "Phone".into(),
            public_key: agency_proto::AccountKey::generate().public(),
            custody: None,
        };
        agency_core::devices::request_device(&opened.node, input).unwrap();
    }
    assert_eq!(requested(), 1);

    let output = agency(&dir, &["device-add"], Some("y\n"));
    assert!(
        text(&output.stdout).contains("taken only when it is typed at a terminal"),
        "it says why: {}",
        text(&output.stdout)
    );
    assert!(
        !text(&output.stdout).contains("added"),
        "{}",
        text(&output.stdout)
    );
    assert_eq!(requested(), 1, "the request still waits: nothing was added");
}

#[test]
fn device_reset_takes_no_answer_from_a_pipe_and_signs_when_told_yes() {
    let root = TempDir::new().unwrap();
    let dir = root.path().join("alice");
    assert!(init(&dir, "alice", &[]).status.success());
    let org = agency(
        &dir,
        &["org-create", "--org", "acme", "--label", "Acme"],
        None,
    );
    assert!(org.status.success(), "{}", text(&org.stderr));
    let cli = agency(&dir, &["device-add", "--cli"], None);
    assert!(cli.status.success(), "{}", text(&cli.stderr));
    let reset = ["device-reset", "--org", "acme", "--member", "alice"];

    let piped = agency(&dir, &reset, Some("y\n"));
    assert!(
        text(&piped.stdout).contains("taken only when it is typed at a terminal"),
        "it says why: {}",
        text(&piped.stdout)
    );
    assert!(
        text(&piped.stdout).contains("Nothing was removed."),
        "{}",
        text(&piped.stdout)
    );
    assert!(
        text(&piped.stdout).contains("CLI"),
        "it lists the device: {}",
        text(&piped.stdout)
    );

    let told = agency(&dir, &[&reset[..], &["--yes"]].concat(), None);
    assert!(told.status.success(), "{}", text(&told.stderr));
    assert!(
        text(&told.stdout).contains("Removed the devices of alice"),
        "{}",
        text(&told.stdout)
    );
    let again = agency(&dir, &[&reset[..], &["--yes"]].concat(), None);
    assert!(!again.status.success(), "there is nothing left to remove");
    assert!(
        text(&again.stderr).contains("first device with their account key"),
        "{}",
        text(&again.stderr)
    );
}

#[test]
fn root_sign_takes_no_answer_from_a_pipe_and_lists_the_key_it_would_sign() {
    use agency_core::pending_root::{PendingRootChange, RootChange};
    use agency_proto::{AccountKey, Device, DeviceChange, DeviceOp, Kind, Signed, Timestamp};
    let root = TempDir::new().unwrap();
    let dir = root.path().join("alice");
    assert!(init(&dir, "alice", &[]).status.success());
    let org = agency(
        &dir,
        &["org-create", "--org", "acme", "--label", "Acme"],
        None,
    );
    assert!(org.status.success(), "{}", text(&org.stderr));
    let open =
        || agency_node::open(DataDir::new(dir.clone()), agency_node::Overrides::default()).unwrap();
    let version = || {
        open()
            .node
            .store()
            .load_org(&id("acme"))
            .unwrap()
            .unwrap()
            .body
            .version
    };
    let before = version();

    // A device change held for the root, as a root key that asks for presence holds one.
    let phone = AccountKey::generate();
    let now = agency_proto::clock::format(agency_proto::clock::OffsetDateTime::now_utc());
    let change = DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op: DeviceOp::Add {
            device: Box::new(Device::new(
                phone.public().device_id(),
                "Phone".into(),
                phone.public(),
                Timestamp::parse(&now).unwrap(),
            )),
        },
        at: Timestamp::parse(&now).unwrap(),
    };
    let signed = Signed::sign(Kind::Device, change, phone.public().device_id(), &phone).unwrap();
    let held = PendingRootChange {
        id: "held-phone".into(),
        org: id("acme"),
        received_at: now,
        order: 1,
        change: RootChange::Device {
            change: Box::new(signed),
        },
        signed_version: None,
        signing: None,
        approvals: vec![],
    };
    open().node.store().put_pending_root(&held).unwrap();

    let output = agency(&dir, &["root-sign"], Some("y\n"));
    let said = text(&output.stdout);
    assert!(
        said.contains("taken only when it is typed at a terminal"),
        "it says why: {said}"
    );
    let line = format!(
        "  held-phone  add device \"Phone\" for alice (pairing code {})  (asked ",
        phone.public().pairing_code()
    );
    assert!(said.contains(&line), "the listing names the key: {said}");
    assert!(!said.contains("Signed:"), "{said}");
    let still = agency_core::pending_root::waiting(&open().node).unwrap();
    assert_eq!(still.len(), 1, "the change still waits");
    assert_eq!(version(), before, "the org's version did not move");
}

#[test]
fn status_names_a_team_whose_talk_setting_turned_its_messages_off() {
    let root = TempDir::new().unwrap();
    let dir = root.path().join("alice");
    assert!(init(&dir, "alice", &[]).status.success());
    let data = DataDir::new(dir.clone());
    let mut config = config_of(&dir);
    let team = agency_core::config::HostedTeam::new(
        id("acme"),
        id("app"),
        id("alice"),
        agency_core::config::RuntimeCommand::of(vec!["/nonexistent".into()]),
    )
    .with_talk_custody(vec![agency_proto::Custody::File]);
    config.teams = vec![team];
    data.save_config(&config).unwrap();
    let output = agency(&dir, &["status"], None);
    assert!(
        output.status.success(),
        "the node opens: {}",
        text(&output.stderr)
    );
    let said = text(&output.stdout);
    assert!(
        said.contains(
            "The owner's messages to its agents are off: teams acme/app talk.custody lists file"
        ),
        "{said}"
    );
}

/// A device add held for the root, as a root key that asks for presence holds one, stating `custody`.
fn held_add(
    dir: &Path,
    handle: &str,
    label: &str,
    custody: agency_proto::Custody,
) -> agency_proto::AccountKey {
    use agency_core::pending_root::{PendingRootChange, RootChange};
    use agency_proto::{AccountKey, Device, DeviceChange, DeviceOp, Kind, Signed, Timestamp};
    let key = AccountKey::generate();
    let now = agency_proto::clock::format(agency_proto::clock::OffsetDateTime::now_utc());
    let device = Device::new(
        key.public().device_id(),
        label.into(),
        key.public(),
        Timestamp::parse(&now).unwrap(),
    )
    .with_custody(custody);
    let change = DeviceChange {
        org: id("acme"),
        account: id("alice"),
        op: DeviceOp::Add {
            device: Box::new(device),
        },
        at: Timestamp::parse(&now).unwrap(),
    };
    let signed = Signed::sign(Kind::Device, change, id("alice"), &key).unwrap();
    let held = PendingRootChange {
        id: handle.into(),
        org: id("acme"),
        received_at: now,
        order: 1,
        change: RootChange::Device {
            change: Box::new(signed),
        },
        signed_version: None,
        signing: None,
        approvals: vec![],
    };
    let opened = agency_node::open(
        DataDir::new(dir.to_owned()),
        agency_node::Overrides::default(),
    )
    .unwrap();
    opened.node.store().put_pending_root(&held).unwrap();
    key
}

#[test]
fn root_sign_names_a_change_it_may_not_sign_and_still_offers_the_rest() {
    let root = TempDir::new().unwrap();
    let dir = root.path().join("alice");
    assert!(init(&dir, "alice", &[]).status.success());
    let org = agency(
        &dir,
        &["org-create", "--org", "acme", "--label", "Acme"],
        None,
    );
    assert!(org.status.success(), "{}", text(&org.stderr));
    held_add(&dir, "held-phone", "Phone", agency_proto::Custody::Hardware);
    held_add(&dir, "held-cli", "CLI", agency_proto::Custody::File);

    let output = agency(&dir, &["root-sign"], Some("y\n"));
    assert!(
        output.status.success(),
        "the command does not fail: {}",
        text(&output.stderr)
    );
    let said = text(&output.stdout);
    assert!(
        said.contains(
            "Waits, not signed here: held-phone (it adds or removes a key held apart from files"
        ),
        "{said}"
    );
    assert!(
        said.contains("Sign 1 change for acme: add device \"CLI\" for alice"),
        "the rest is still offered: {said}"
    );
    assert!(
        !said.contains("Sign 2 changes"),
        "the custody change is in no prompt: {said}"
    );
}
