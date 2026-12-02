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
    assert_eq!(
        of("writes"),
        state.join("writes").display().to_string(),
        "the harness's store of writeId records, apart from talk/"
    );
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

#[test]
fn only_the_kind_wrong_fails_and_a_mode_stricter_than_the_owners_passes() {
    let dir = tempfile::tempdir().unwrap();
    let owner = owner_of(dir.path()).unwrap();
    let a_dir = dir.path().join("config.json");
    std::fs::create_dir(&a_dir).unwrap();
    chmod(&a_dir, 0o600);
    let not_a_file = check(&at(&a_dir, "config", TalkPathKind::File), owner);
    assert_eq!(
        not_a_file.outcome,
        Outcome::Failed,
        "a directory where the file is, at the file's mode"
    );
    chmod(&a_dir, 0o700);
    let a_file = dir.path().join("talk");
    std::fs::write(&a_file, "").unwrap();
    chmod(&a_file, 0o700);
    let not_a_dir = check(&at(&a_file, "talk", TalkPathKind::Dir), owner);
    assert_eq!(
        not_a_dir.outcome,
        Outcome::Failed,
        "a file where the directory is"
    );

    let strict = dir.path().join("state");
    std::fs::create_dir(&strict).unwrap();
    chmod(&strict, 0o670);
    let group = check(&at(&strict, "state", TalkPathKind::Dir), owner);
    assert_eq!(
        group.outcome,
        Outcome::Failed,
        "open to the group, though below 0700"
    );
    chmod(&strict, 0o500);
    assert_eq!(
        check(&at(&strict, "state", TalkPathKind::Dir), owner).outcome,
        Outcome::Passed
    );
    chmod(&strict, 0o700);
    let file = strict.join("config.json");
    std::fs::write(&file, "{}").unwrap();
    chmod(&file, 0o400);
    assert_eq!(
        check(&at(&file, "config", TalkPathKind::File), owner).outcome,
        Outcome::Passed
    );
    chmod(&file, 0o604);
    let readable = check(&at(&file, "config", TalkPathKind::File), owner);
    assert_eq!(readable.outcome, Outcome::Failed, "readable by others");
}

#[test]
fn the_default_state_directory_is_under_the_teams_own_home_when_it_sets_one() {
    let team = hosted(
        "/usr/bin/scrum",
        &[
            ("HOME", "/home/team"),
            ("SCRUM_RUNTIME_SOCKET", "/run/team.sock"),
        ],
    );
    let paths = expected(&team, Some(Path::new("/home/node"))).unwrap();
    let state = paths.iter().find(|one| one.what == "state").unwrap();
    assert_eq!(state.path, "/home/team/.claude/scrum");
}

#[test]
fn each_rule_of_the_harnesss_talk_section_makes_a_wrong_one_none() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config.json");
    let root = agency_proto::AccountKey::from_seed([7; 32])
        .public()
        .encoded();
    let p256 = {
        use base64::Engine;
        let key = p256::ecdsa::SigningKey::from_slice(&[8; 32]).unwrap();
        let point = key.verifying_key().to_sec1_point(false).as_bytes().to_vec();
        format!(
            "p256:{}",
            base64::engine::general_purpose::STANDARD.encode(point)
        )
    };
    let good = serde_json::json!({ "enabled": true, "rootKey": root, "owner": "alice", "org": "acme", "team": "app" });
    let read = |talk: serde_json::Value| {
        std::fs::write(
            &config,
            serde_json::json!({ "runtime": { "talk": talk } }).to_string(),
        )
        .unwrap();
        read_config(&config).unwrap()
    };
    assert!(read(good.clone()).is_some());
    let wrong: [(&str, serde_json::Value); 9] = [
        ("enabled", serde_json::Value::Null),
        ("enabled", serde_json::json!("yes")),
        ("rootKey", serde_json::json!("not a key")),
        ("rootKey", serde_json::json!(p256)),
        ("custody", serde_json::json!([])),
        ("org", serde_json::json!("Acme")),
        ("org", serde_json::Value::Null),
        ("team", serde_json::json!("app team")),
        ("team", serde_json::Value::Null),
    ];
    for (field, value) in wrong {
        let mut talk = good.clone();
        match value {
            serde_json::Value::Null => {
                talk.as_object_mut().unwrap().remove(field);
            }
            value => talk[field] = value,
        }
        assert_eq!(read(talk.clone()), None, "{field}: {talk}");
    }
}

#[test]
fn the_store_of_write_records_is_not_made_yet_or_checked_like_every_other_directory() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    let writes = dir.path().join("writes");
    let path = TalkPath {
        what: "writes".into(),
        path: writes.display().to_string(),
        kind: TalkPathKind::Dir,
    };
    let owner = owner_of(dir.path()).unwrap();
    let missing = check(&path, owner);
    assert_eq!(missing.outcome, Outcome::NotHere, "{}", missing.says);
    std::fs::create_dir(&writes).unwrap();
    std::fs::set_permissions(&writes, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(check(&path, owner).outcome, Outcome::Passed);
    std::fs::set_permissions(&writes, std::fs::Permissions::from_mode(0o755)).unwrap();
    let open = check(&path, owner);
    assert_eq!(open.outcome, Outcome::Failed, "{}", open.says);
    assert!(open.says.contains("chmod 700"), "{}", open.says);
}
