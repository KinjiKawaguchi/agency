use super::*;
use serde_json::json;

fn chmod(path: &Path, mode: u32) {
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

fn settings_with(dir: &Path, pre_tool_use: serde_json::Value) -> PathBuf {
    let path = dir.join("settings.json");
    std::fs::write(
        &path,
        json!({ "hooks": { "PreToolUse": pre_tool_use } }).to_string(),
    )
    .unwrap();
    path
}

fn ours(matcher: &str) -> serde_json::Value {
    json!([{ "matcher": matcher, "hooks": [{ "type": "command", "command": "/opt/scrum-harness/bin/scrum hook PreToolUse" }] }])
}

#[test]
fn the_guard_passes_only_when_its_matcher_names_every_tool_that_writes() {
    let dir = tempfile::tempdir().unwrap();
    let full = settings_with(dir.path(), ours("Bash|Edit|Write|MultiEdit|NotebookEdit"));
    assert_eq!(guard(&full).outcome, Outcome::Passed);
    let without = settings_with(dir.path(), ours("Bash|Edit|Write|MultiEdit"));
    let failed = guard(&without);
    assert_eq!(failed.outcome, Outcome::Failed);
    assert!(failed.says.contains("NotebookEdit"), "{}", failed.says);
    let bash_only = settings_with(dir.path(), ours("Bash"));
    assert!(guard(&bash_only)
        .says
        .contains("Edit, Write, MultiEdit, NotebookEdit"));
    let everything = settings_with(dir.path(), ours("*"));
    assert_eq!(
        guard(&everything).outcome,
        Outcome::Passed,
        "a matcher of every tool"
    );
}

#[test]
fn a_guard_that_is_not_the_harnesss_or_not_there_fails() {
    let dir = tempfile::tempdir().unwrap();
    let other = json!([{ "matcher": "Bash|Edit|Write|MultiEdit|NotebookEdit", "hooks": [{ "type": "command", "command": "/usr/bin/other-hook" }] }]);
    let theirs = settings_with(dir.path(), other);
    assert!(guard(&theirs)
        .says
        .contains("no PreToolUse hook of the harness"));
    let gone = guard(&dir.path().join("nowhere.json"));
    assert_eq!(gone.outcome, Outcome::Failed);
    assert!(gone.says.contains("scrum install"), "{}", gone.says);
}

#[test]
fn the_settings_files_follow_the_teams_environment_then_the_harnesss_configuration() {
    let home = Path::new("/home/alice");
    let none = SettingsEnv::default();
    let default = settings_files(&json!({}), none, Some(home));
    assert_eq!(default, [home.join(".claude/settings.json")]);
    let listed_config = json!({ "claudeConfigDirs": ["~/.claude-a", "/srv/b"] });
    assert_eq!(
        settings_files(&listed_config, none, Some(home)),
        [
            home.join(".claude-a/settings.json"),
            PathBuf::from("/srv/b/settings.json")
        ]
    );
    let dir = SettingsEnv {
        settings: None,
        config_dir: Some("~/.claude-accounts/work"),
    };
    assert_eq!(
        settings_files(&listed_config, dir, Some(home)),
        [home.join(".claude-accounts/work/settings.json")],
        "the directory the team's members run under replaces the list"
    );
    let absolute = SettingsEnv {
        settings: None,
        config_dir: Some("/srv/members"),
    };
    assert_eq!(
        settings_files(&json!({}), absolute, Some(home)),
        [PathBuf::from("/srv/members/settings.json")]
    );
    let both = SettingsEnv {
        settings: Some("/srv/settings.json"),
        config_dir: Some("/srv/members"),
    };
    assert_eq!(
        settings_files(&listed_config, both, Some(home)),
        [PathBuf::from("/srv/settings.json")],
        "SCRUM_SETTINGS replaces the directory and the list"
    );
}

#[test]
fn an_empty_claude_config_dir_says_nothing_and_the_list_is_used() {
    let home = Path::new("/home/alice");
    let empty = SettingsEnv {
        settings: None,
        config_dir: Some(""),
    };
    assert_eq!(
        settings_files(
            &json!({ "claudeConfigDirs": ["/srv/b"] }),
            empty,
            Some(home)
        ),
        [PathBuf::from("/srv/b/settings.json")]
    );
    assert_eq!(
        settings_files(&json!({}), empty, Some(home)),
        [home.join(".claude/settings.json")]
    );
}

#[test]
fn a_package_with_a_file_writable_by_others_fails() {
    let dir = tempfile::tempdir().unwrap();
    let owner = talk_paths::owner_of(dir.path()).unwrap();
    let package = dir.path().join("scrum-harness");
    std::fs::create_dir_all(package.join("src/talk")).unwrap();
    std::fs::write(package.join("src/talk/rules.ts"), "export {}").unwrap();
    for path in [&package, &package.join("src"), &package.join("src/talk")] {
        chmod(path, 0o755);
    }
    chmod(&package.join("src/talk/rules.ts"), 0o644);
    assert_eq!(package_check(&package, owner).outcome, Outcome::Passed);
    chmod(&package.join("src/talk/rules.ts"), 0o664);
    let open = package_check(&package, owner);
    assert_eq!(open.outcome, Outcome::Failed);
    assert!(open.says.contains("rules.ts"), "{}", open.says);
    chmod(&package.join("src/talk/rules.ts"), 0o644);
    chmod(&package.join("src"), 0o777);
    assert_eq!(
        package_check(&package, owner).outcome,
        Outcome::Failed,
        "a directory open to writing"
    );
    chmod(&package.join("src"), 0o755);
    assert_eq!(
        package_check(&package, owner + 1).outcome,
        Outcome::Failed,
        "another user's"
    );
}

#[test]
fn the_nodes_data_directory_passes_only_at_0700() {
    let dir = tempfile::tempdir().unwrap();
    let owner = talk_paths::owner_of(dir.path()).unwrap();
    let data = dir.path().join("node");
    std::fs::create_dir(&data).unwrap();
    chmod(&data, 0o700);
    let closed = data_dir(&data, owner);
    assert_eq!(closed.outcome, Outcome::Passed);
    assert!(closed.what.starts_with("this node's data directory"));
    chmod(&data, 0o755);
    assert_eq!(data_dir(&data, owner).outcome, Outcome::Failed);
}

fn package_check(dir: &Path, owner: u32) -> Check {
    package(dir, owner)
}

#[test]
fn a_link_out_of_the_package_to_an_open_file_fails_and_an_unlistable_directory_is_said() {
    let dir = tempfile::tempdir().unwrap();
    let owner = talk_paths::owner_of(dir.path()).unwrap();
    let package = dir.path().join("scrum-harness");
    std::fs::create_dir_all(package.join("src")).unwrap();
    chmod(&package, 0o755);
    chmod(&package.join("src"), 0o755);
    let outside = dir.path().join("rules.ts");
    std::fs::write(&outside, "export {}").unwrap();
    chmod(&outside, 0o666);
    std::os::unix::fs::symlink(&outside, package.join("src/rules.ts")).unwrap();
    let open = package_check(&package, owner);
    assert_eq!(open.outcome, Outcome::Failed);
    assert!(open.says.contains("links out to"), "{}", open.says);
    chmod(&outside, 0o644);
    assert_eq!(
        package_check(&package, owner).outcome,
        Outcome::Passed,
        "a closed file outside"
    );

    chmod(&package.join("src"), 0o300);
    let hidden = package_check(&package, owner);
    chmod(&package.join("src"), 0o755);
    assert_eq!(hidden.outcome, Outcome::Failed);
    assert!(hidden.says.contains("cannot be listed"), "{}", hidden.says);
}

#[test]
fn a_directory_a_link_leads_out_to_is_walked_and_a_loop_ends() {
    let dir = tempfile::tempdir().unwrap();
    let owner = talk_paths::owner_of(dir.path()).unwrap();
    let package = dir.path().join("scrum-harness");
    std::fs::create_dir(&package).unwrap();
    chmod(&package, 0o755);
    let modules = dir.path().join("node_modules");
    std::fs::create_dir(&modules).unwrap();
    chmod(&modules, 0o755);
    let file = modules.join("verify.js");
    std::fs::write(&file, "").unwrap();
    chmod(&file, 0o666);
    std::os::unix::fs::symlink(&modules, package.join("node_modules")).unwrap();
    let open = package_check(&package, owner);
    assert_eq!(
        open.outcome,
        Outcome::Failed,
        "a closed directory outside, holding an open file"
    );
    assert!(open.says.contains("verify.js"), "{}", open.says);
    chmod(&file, 0o644);
    assert_eq!(package_check(&package, owner).outcome, Outcome::Passed);

    // A link in the directory outside leads back to it: walked once, and the walk ends.
    std::os::unix::fs::symlink(&modules, modules.join("again")).unwrap();
    let looped = package_check(&package, owner);
    assert_eq!(looped.outcome, Outcome::Passed, "{}", looped.says);
    // The package, its link, the directory outside, its file, and its link back, which is met once more and not listed.
    assert!(looped.says.starts_with("6 entries"), "{}", looped.says);
}

#[test]
fn a_directory_above_that_others_can_write_fails_unless_it_is_sticky() {
    let dir = tempfile::tempdir().unwrap();
    // The temporary directory is made with the machine's umask, which may leave it open to the group.
    chmod(dir.path(), 0o700);
    let owner = talk_paths::owner_of(dir.path()).unwrap();
    let above_it = dir.path().join("shared");
    let package = above_it.join("scrum-harness");
    std::fs::create_dir_all(&package).unwrap();
    chmod(&above_it, 0o755);
    let closed = above("the harness's package", &package, owner);
    assert_eq!(closed.outcome, Outcome::Passed, "{}", closed.says);
    chmod(&above_it, 0o777);
    let open = above("the harness's package", &package, owner);
    assert_eq!(open.outcome, Outcome::Failed);
    assert!(open.says.contains("shared (777"), "{}", open.says);
    chmod(&above_it, 0o757);
    let others = above("the harness's package", &package, owner);
    assert_eq!(
        others.outcome,
        Outcome::Failed,
        "writable by others only: {}",
        others.says
    );
    chmod(&above_it, 0o1757);
    assert_eq!(
        above("the harness's package", &package, owner).outcome,
        Outcome::Passed,
        "the same, sticky"
    );
    chmod(&above_it, 0o1777);
    assert_eq!(
        above("the harness's package", &package, owner).outcome,
        Outcome::Passed,
        "sticky, as /tmp is"
    );
    chmod(&above_it, 0o755);
    let another = above("the harness's package", &package, owner + 1);
    assert_eq!(
        another.outcome,
        Outcome::Failed,
        "a directory of another user, not root"
    );
    assert!(
        above("the harness's package", &dir.path().join("nowhere"), owner)
            .says
            .contains("cannot be resolved")
    );
}

#[test]
fn a_linked_home_whose_parent_others_can_write_fails_though_its_target_is_closed() {
    let dir = tempfile::tempdir().unwrap();
    chmod(dir.path(), 0o700);
    let owner = talk_paths::owner_of(dir.path()).unwrap();
    let real_home = dir.path().join("disk").join("alice");
    std::fs::create_dir_all(real_home.join("scrum-harness")).unwrap();
    chmod(&dir.path().join("disk"), 0o755);
    chmod(&real_home, 0o700);
    let homes = dir.path().join("home");
    std::fs::create_dir(&homes).unwrap();
    chmod(&homes, 0o775);
    std::os::unix::fs::symlink(&real_home, homes.join("alice")).unwrap();
    let through_the_link = homes.join("alice").join("scrum-harness");
    let open = above("the harness's package", &through_the_link, owner);
    assert_eq!(open.outcome, Outcome::Failed, "{}", open.says);
    assert!(open.says.contains("home (775"), "{}", open.says);
    let resolved = above(
        "the harness's package",
        &real_home.join("scrum-harness"),
        owner,
    );
    assert_eq!(
        resolved.outcome,
        Outcome::Passed,
        "the target's own parents are closed: {}",
        resolved.says
    );
    chmod(&homes, 0o755);
    assert_eq!(
        above("the harness's package", &through_the_link, owner).outcome,
        Outcome::Passed
    );
}

#[test]
fn a_closed_link_whose_target_has_a_parent_others_can_write_fails() {
    let dir = tempfile::tempdir().unwrap();
    chmod(dir.path(), 0o700);
    let owner = talk_paths::owner_of(dir.path()).unwrap();
    let shared = dir.path().join("shared");
    let real_home = shared.join("alice");
    std::fs::create_dir_all(real_home.join("scrum-harness")).unwrap();
    chmod(&shared, 0o775);
    chmod(&real_home, 0o700);
    let homes = dir.path().join("home");
    std::fs::create_dir(&homes).unwrap();
    chmod(&homes, 0o755);
    std::os::unix::fs::symlink(&real_home, homes.join("alice")).unwrap();
    let open = above(
        "the harness's package",
        &homes.join("alice").join("scrum-harness"),
        owner,
    );
    assert_eq!(open.outcome, Outcome::Failed, "{}", open.says);
    assert!(open.says.contains("shared (775"), "{}", open.says);
}

#[test]
fn the_places_are_each_judged_with_what_is_above_them() {
    let dir = tempfile::tempdir().unwrap();
    chmod(dir.path(), 0o700);
    let owner = talk_paths::owner_of(dir.path()).unwrap();
    let (data, state, package) = (
        dir.path().join("node"),
        dir.path().join("state"),
        dir.path().join("pkg"),
    );
    for one in [&data, &state, &package] {
        std::fs::create_dir(one).unwrap();
        chmod(one, 0o700);
    }
    let names =
        |checks: Vec<Check>| -> Vec<String> { checks.into_iter().map(|one| one.what).collect() };
    let all = names(places(&data, Some(&state), Some(&package), owner));
    for above_one in [
        "this node's data directory",
        "the harness's state directory",
        "the harness's package",
    ] {
        assert!(
            all.contains(&format!("the directories above {above_one}")),
            "{above_one}: {all:?}"
        );
    }
    assert!(
        all.iter()
            .any(|one| one.starts_with("this node's data directory (")),
        "{all:?}"
    );
    assert!(
        all.iter()
            .any(|one| one.starts_with("the harness's package (")),
        "{all:?}"
    );
    let without_state = names(places(&data, None, Some(&package), owner));
    assert_eq!(without_state.len(), all.len() - 1, "{without_state:?}");
}
