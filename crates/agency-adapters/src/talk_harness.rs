//! More of what `agency talk-check` finds of the harness and this node on the machine (agency#949): the guard the
//! harness installs into Claude Code, the harness's package (where it verifies messages), and this node's data
//! directory. Each is read here, never asked of the runtime.
use crate::talk_paths;
use agency_core::talk_check::{Check, Outcome};
use agency_proto::talk_settings::{TalkPath, TalkPathKind};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// The tools that write files, which the guard's PreToolUse hook must see.
pub const WRITING_TOOLS: [&str; 4] = ["Edit", "Write", "MultiEdit", "NotebookEdit"];

/// The mark in the command of every hook the harness installs.
const MARKER: &str = "scrum-harness";

/// The most entries of the harness's package looked at.
const MOST_ENTRIES: usize = 20_000;

fn check(what: &str, outcome: Outcome, says: impl Into<String>) -> Check {
    Check {
        what: what.to_owned(),
        outcome,
        says: says.into(),
    }
}

/// The Claude Code settings files the harness installs its hooks into: `SCRUM_SETTINGS` when the team's runtime has
/// it, else `settings.json` in each of the harness's `claudeConfigDirs` (`~/.claude` when it lists none).
pub fn settings_files(
    config: &serde_json::Value,
    settings: Option<&str>,
    home: Option<&Path>,
) -> Vec<PathBuf> {
    if let Some(one) = settings {
        return vec![PathBuf::from(one)];
    }
    let expand = |dir: &str| match (dir.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest),
        _ if dir == "~" => home.map(Path::to_path_buf).unwrap_or_default(),
        _ => PathBuf::from(dir),
    };
    let listed: Vec<String> = config
        .get("claudeConfigDirs")
        .and_then(serde_json::Value::as_array)
        .map(|dirs| {
            dirs.iter()
                .filter_map(|one| one.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_else(|| vec!["~/.claude".to_owned()]);
    listed
        .iter()
        .map(|dir| expand(dir).join("settings.json"))
        .collect()
}

/// The guard in one settings file: a PreToolUse group of the harness's whose matcher names every tool that writes.
pub fn guard(settings: &Path) -> Check {
    let what = format!("the guard in {}", settings.display());
    let read = std::fs::read_to_string(settings)
        .map_err(|error| error.to_string())
        .and_then(|text| {
            serde_json::from_str::<serde_json::Value>(&text).map_err(|error| error.to_string())
        });
    let settings = match read {
        Ok(settings) => settings,
        Err(why) => {
            return check(
                &what,
                Outcome::Failed,
                format!("cannot be read ({why}): run scrum install"),
            )
        }
    };
    let groups = settings
        .pointer("/hooks/PreToolUse")
        .and_then(serde_json::Value::as_array)
        .cloned()
        .unwrap_or_default();
    let is_ours = |group: &serde_json::Value| {
        let hooks = group.get("hooks").and_then(serde_json::Value::as_array);
        hooks.is_some_and(|hooks| {
            hooks.iter().any(|one| {
                one.get("command")
                    .and_then(serde_json::Value::as_str)
                    .is_some_and(|command| command.contains(MARKER))
            })
        })
    };
    let Some(ours) = groups.iter().find(|group| is_ours(group)) else {
        return check(
            &what,
            Outcome::Failed,
            "has no PreToolUse hook of the harness: run scrum install",
        );
    };
    let matcher = ours
        .get("matcher")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("");
    let named: Vec<&str> = matcher.split('|').collect();
    let missing: Vec<&str> = WRITING_TOOLS
        .iter()
        .copied()
        .filter(|tool| !matcher.is_empty() && matcher != "*" && !named.contains(tool))
        .collect();
    if !missing.is_empty() {
        let says = format!(
            "the PreToolUse matcher {matcher:?} leaves out {}: run scrum install again",
            missing.join(", ")
        );
        return check(&what, Outcome::Failed, says);
    }
    check(
        &what,
        Outcome::Passed,
        format!("PreToolUse sees {}", WRITING_TOOLS.join(", ")),
    )
}

/// The harness's package, where it verifies every message: every file and directory of it is `owner`'s, and none is
/// writable by its group or by others, so no other user can change what checks a message.
pub fn package(dir: &Path, owner: u32) -> Check {
    let what = format!("the harness's package ({})", dir.display());
    let mut open: Vec<String> = vec![];
    let mut count = 0;
    let mut pending = vec![dir.to_path_buf()];
    while let Some(at) = pending.pop() {
        count += 1;
        if count > MOST_ENTRIES {
            return check(
                &what,
                Outcome::Failed,
                format!("holds more than {MOST_ENTRIES} entries: look at it by hand"),
            );
        }
        let Ok(metadata) = std::fs::symlink_metadata(&at) else {
            open.push(format!("{} cannot be read", at.display()));
            continue;
        };
        let is_link = metadata.file_type().is_symlink();
        let mode = metadata.permissions().mode();
        if metadata.uid() != owner || (!is_link && mode & 0o022 != 0) {
            open.push(format!(
                "{} ({:o}, uid {})",
                at.display(),
                mode & 0o777,
                metadata.uid()
            ));
        }
        if is_link {
            open.extend(link_out(&at, dir, owner));
        }
        if metadata.is_dir() {
            match std::fs::read_dir(&at) {
                Ok(entries) => pending.extend(entries.flatten().map(|entry| entry.path())),
                Err(error) => open.push(format!("{} cannot be listed ({error})", at.display())),
            }
        }
    }
    if open.is_empty() {
        return check(
            &what,
            Outcome::Passed,
            format!("{count} entries, each this user's and closed to writing by others"),
        );
    }
    let shown: Vec<&String> = open.iter().take(5).collect();
    let says = format!(
        "{} of {count} entries are another user's or writable by others, such as {}: chmod go-w them",
        open.len(),
        shown.iter().map(|one| one.as_str()).collect::<Vec<_>>().join(", ")
    );
    check(&what, Outcome::Failed, says)
}

/// What a link inside the package leads to when it leads out of it: the harness runs that too, so it is judged as the
/// package is. A link inside the package leads to an entry the walk looks at anyway.
fn link_out(link: &Path, package: &Path, owner: u32) -> Option<String> {
    let Ok(target) = std::fs::canonicalize(link) else {
        return Some(format!(
            "{} links to a place that cannot be read",
            link.display()
        ));
    };
    let inside = std::fs::canonicalize(package).is_ok_and(|root| target.starts_with(root));
    if inside {
        return None;
    }
    let metadata = std::fs::metadata(&target).ok()?;
    let mode = metadata.permissions().mode();
    let is_open = metadata.uid() != owner || mode & 0o022 != 0;
    is_open.then(|| {
        format!(
            "{} links out to {} ({:o}, uid {})",
            link.display(),
            target.display(),
            mode & 0o777,
            metadata.uid()
        )
    })
}

/// This node's data directory: 0700 and `owner`'s.
pub fn data_dir(dir: &Path, owner: u32) -> Check {
    let path = TalkPath {
        what: "node data".into(),
        path: dir.display().to_string(),
        kind: TalkPathKind::Dir,
    };
    let found = talk_paths::check(&path, owner);
    Check {
        what: format!("this node's data directory ({})", dir.display()),
        ..found
    }
}

#[cfg(test)]
mod tests;
