use super::*;
use agency_core::config::RuntimeCommand;
use std::os::unix::fs::PermissionsExt;

fn at(path: &Path, what: &str, kind: TalkPathKind) -> TalkPath {
    TalkPath {
        what: what.into(),
        path: path.display().to_string(),
        kind,
    }
}

fn chmod(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn hosted(command: &str, env: &[(&str, &str)]) -> HostedTeam {
    let mut runtime = RuntimeCommand::of(vec![command.into(), "runtime".into()]);
    for (name, value) in env {
        runtime.env.insert((*name).into(), (*value).into());
    }
    HostedTeam::new(
        Id::parse("acme").unwrap(),
        Id::parse("app").unwrap(),
        Id::parse("alice").unwrap(),
        runtime,
    )
}

#[test]
fn a_directory_and_a_file_pass_only_closed_to_others_and_as_what_they_are() {
    let dir = tempfile::tempdir().unwrap();
    let owner = owner_of(dir.path()).unwrap();
    let state = dir.path().join("state");
    std::fs::create_dir(&state).unwrap();
    chmod(&state, 0o700);
    assert_eq!(
        check(&at(&state, "state", TalkPathKind::Dir), owner).outcome,
        Outcome::Passed
    );
    chmod(&state, 0o750);
    let open = check(&at(&state, "state", TalkPathKind::Dir), owner);
    assert_eq!(open.outcome, Outcome::Failed);
    assert!(open.says.contains("chmod 700"), "{}", open.says);
    chmod(&state, 0o700);
    let not_a_file = check(&at(&state, "config", TalkPathKind::File), owner);
    assert_eq!(not_a_file.outcome, Outcome::Failed);
    let another = check(&at(&state, "state", TalkPathKind::Dir), owner + 1);
    assert_eq!(another.outcome, Outcome::Failed, "another user's");

    let config = state.join("config.json");
    std::fs::write(&config, "{}").unwrap();
    chmod(&config, 0o600);
    assert_eq!(
        check(&at(&config, "config", TalkPathKind::File), owner).outcome,
        Outcome::Passed
    );
    chmod(&config, 0o644);
    assert_eq!(
        check(&at(&config, "config", TalkPathKind::File), owner).outcome,
        Outcome::Failed
    );
}

#[test]
fn a_socket_passes_at_0600_and_a_missing_one_or_talk_is_said_not_failed() {
    let dir = tempfile::tempdir().unwrap();
    let owner = owner_of(dir.path()).unwrap();
    let socket = dir.path().join("runtime.sock");
    let _listener = std::os::unix::net::UnixListener::bind(&socket).unwrap();
    chmod(&socket, 0o600);
    assert_eq!(
        check(&at(&socket, "socket", TalkPathKind::Socket), owner).outcome,
        Outcome::Passed
    );
    chmod(&socket, 0o666);
    assert_eq!(
        check(&at(&socket, "socket", TalkPathKind::Socket), owner).outcome,
        Outcome::Failed
    );

    let gone = dir.path().join("nowhere");
    assert_eq!(
        check(&at(&gone, "talk", TalkPathKind::Dir), owner).outcome,
        Outcome::NotHere
    );
    assert_eq!(
        check(&at(&gone, "socket", TalkPathKind::Socket), owner).outcome,
        Outcome::NotHere
    );
    assert_eq!(
        check(&at(&gone, "state", TalkPathKind::Dir), owner).outcome,
        Outcome::Failed
    );
}

#[test]
fn a_talk_directory_that_links_to_an_open_one_fails_and_to_a_closed_one_passes() {
    let dir = tempfile::tempdir().unwrap();
    let owner = owner_of(dir.path()).unwrap();
    let open = dir.path().join("open");
    std::fs::create_dir(&open).unwrap();
    chmod(&open, 0o777);
    let talk = dir.path().join("talk");
    std::os::unix::fs::symlink(&open, &talk).unwrap();
    let linked = check(&at(&talk, "talk", TalkPathKind::Dir), owner);
    assert_eq!(linked.outcome, Outcome::Failed, "{}", linked.says);
    assert!(linked.says.contains("links to"), "{}", linked.says);
    chmod(&open, 0o700);
    assert_eq!(
        check(&at(&talk, "talk", TalkPathKind::Dir), owner).outcome,
        Outcome::Passed
    );
}

#[test]
fn the_paths_come_from_the_teams_configuration_and_a_relative_one_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let state = dir.path().join("state");
    let socket = dir.path().join("runtime.sock");
    let team = hosted(
        "/usr/bin/scrum",
        &[
            ("SCRUM_STATE_DIR", state.to_str().unwrap()),
            ("SCRUM_RUNTIME_SOCKET", socket.to_str().unwrap()),
        ],
    );
    let paths = expected(&team, None).unwrap();
    let of = |what: &str| {
        paths
            .iter()
            .find(|one| one.what == what)
            .unwrap()
            .path
            .clone()
    };
    assert_eq!(of("state"), state.display().to_string());
    assert_eq!(of("talk"), state.join("talk").display().to_string());
    assert_eq!(
        of("config"),
        state.join("config.json").display().to_string()
    );
    assert_eq!(of("socket"), socket.display().to_string());
    assert_eq!(of("socketDir"), dir.path().display().to_string());
    let relative = hosted("/usr/bin/scrum", &[("SCRUM_STATE_DIR", "state")]);
    assert!(expected(&relative, None).unwrap_err().contains("relative"));
}

#[test]
fn without_a_socket_setting_it_is_in_the_package_the_command_links_into() {
    let dir = tempfile::tempdir().unwrap();
    let package = dir.path().join("scrum-harness");
    std::fs::create_dir_all(package.join("bin")).unwrap();
    std::fs::write(package.join("bin/scrum"), "#!/bin/sh\n").unwrap();
    let on_path = dir.path().join("scrum");
    std::os::unix::fs::symlink(package.join("bin/scrum"), &on_path).unwrap();
    let team = hosted(on_path.to_str().unwrap(), &[]);
    let paths = expected(&team, Some(dir.path())).unwrap();
    let socket = paths.iter().find(|one| one.what == "socket").unwrap();
    let real = std::fs::canonicalize(&package).unwrap();
    assert_eq!(
        socket.path,
        real.join(".runtime.sock").display().to_string()
    );
    let state = paths.iter().find(|one| one.what == "state").unwrap();
    assert_eq!(
        state.path,
        dir.path().join(".claude/scrum").display().to_string()
    );
}

#[test]
fn runtime_talk_is_read_as_the_harness_reads_it() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.json");
    let root = agency_proto::AccountKey::from_seed([7; 32])
        .public()
        .encoded();
    let write = |talk: serde_json::Value| {
        std::fs::write(
            &config,
            serde_json::json!({ "runtime": { "talk": talk } }).to_string(),
        )
        .unwrap();
    };
    write(
        serde_json::json!({ "enabled": true, "rootKey": root, "owner": "alice", "org": "acme", "team": "app" }),
    );
    let read = read_config(&config).unwrap().unwrap();
    assert!(read.enabled);
    assert_eq!(read.owner, Some(Id::parse("alice").unwrap()));
    assert_eq!(read.custody, ["hardware"], "the harness's default");
    write(
        serde_json::json!({ "enabled": true, "rootKey": root, "owner": "Alice", "org": "acme", "team": "app" }),
    );
    assert_eq!(
        read_config(&config).unwrap(),
        None,
        "a section the harness ignores is none"
    );
    write(
        serde_json::json!({ "enabled": true, "rootKey": root, "owner": "alice", "org": "acme", "team": "app", "custody": ["file"] }),
    );
    assert_eq!(read_config(&config).unwrap(), None);
    std::fs::write(&config, "{}").unwrap();
    assert_eq!(read_config(&config).unwrap(), None);
    assert!(read_config(&dir.path().join("nowhere.json")).is_err());
}
