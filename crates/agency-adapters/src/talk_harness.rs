//! More of what `agency talk-check` finds of the harness and this node on the machine (agency#949): the guard the
//! harness installs into Claude Code, the harness's package (where it verifies messages), and this node's data
//! directory. Each is read here, never asked of the runtime.
use crate::talk_paths;
use agency_core::talk_check::{Check, Outcome};
use agency_proto::talk_settings::{TalkPath, TalkPathKind};
use std::collections::HashSet;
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

/// What the team's own runtime environment says of where the hooks are (never what the runtime answers): `SCRUM_SETTINGS`,
/// a settings file, and `CLAUDE_CONFIG_DIR`, the Claude Code directory its members run under.
#[derive(Clone, Copy, Debug, Default)]
pub struct SettingsEnv<'a> {
    pub settings: Option<&'a str>,
    pub config_dir: Option<&'a str>,
}

/// The Claude Code settings files the harness installs its hooks into: `SCRUM_SETTINGS` when the team's runtime has
/// it, else `settings.json` of the team's `CLAUDE_CONFIG_DIR` (the directory its members run under; an empty one is
/// Claude Code's own default and says nothing), else `settings.json` in each of the harness's `claudeConfigDirs`
/// (`~/.claude` when it lists none).
pub fn settings_files(
    config: &serde_json::Value,
    env: SettingsEnv<'_>,
    home: Option<&Path>,
) -> Vec<PathBuf> {
    let expand = |dir: &str| match (dir.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest),
        _ if dir == "~" => home.map(Path::to_path_buf).unwrap_or_default(),
        _ => PathBuf::from(dir),
    };
    if let Some(one) = env.settings {
        return vec![PathBuf::from(one)];
    }
    if let Some(dir) = env.config_dir.filter(|dir| !dir.is_empty()) {
        return vec![expand(dir).join("settings.json")];
    }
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
    let mut walk = Walk {
        package: std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf()),
        owner,
        open: vec![],
        count: 0,
        listed: HashSet::new(),
    };
    let mut pending = vec![dir.to_path_buf()];
    while let Some(at) = pending.pop() {
        walk.count += 1;
        if walk.count > MOST_ENTRIES {
            let says = format!("holds more than {MOST_ENTRIES} entries: look at it by hand");
            return check(&what, Outcome::Failed, says);
        }
        pending.extend(walk.visit(&at));
    }
    let (open, count) = (walk.open, walk.count);
    if open.is_empty() {
        let says = format!("{count} entries, each this user's and closed to writing by others");
        return check(&what, Outcome::Passed, says);
    }
    let shown: Vec<&str> = open.iter().take(5).map(String::as_str).collect();
    let says = format!(
        "{} of {count} entries are another user's or writable by others, such as {}: chmod go-w them",
        open.len(),
        shown.join(", ")
    );
    check(&what, Outcome::Failed, says)
}

/// A walk of the package and of what its links lead to outside it.
struct Walk {
    /// The package's real path: what is below it is the package's own.
    package: PathBuf,
    owner: u32,
    open: Vec<String>,
    count: usize,
    /// The real paths of the directories listed so far, so that a loop of links is listed once and ends.
    listed: HashSet<PathBuf>,
}

impl Walk {
    /// Judges the entry at `at` and answers what to look at next: a directory's entries, or the directory outside the
    /// package that a link leads to.
    fn visit(&mut self, at: &Path) -> Vec<PathBuf> {
        let Ok(metadata) = std::fs::symlink_metadata(at) else {
            self.open.push(format!("{} cannot be read", at.display()));
            return vec![];
        };
        let is_link = metadata.file_type().is_symlink();
        let mode = metadata.permissions().mode();
        if metadata.uid() != self.owner || (!is_link && mode & 0o022 != 0) {
            let entry = format!(
                "{} ({:o}, uid {})",
                at.display(),
                mode & 0o777,
                metadata.uid()
            );
            self.open.push(entry);
        }
        if is_link {
            return self.link_out(at);
        }
        if !metadata.is_dir() {
            return vec![];
        }
        let real = std::fs::canonicalize(at).unwrap_or_else(|_| at.to_path_buf());
        if !self.listed.insert(real) {
            return vec![];
        }
        match std::fs::read_dir(at) {
            Ok(entries) => entries.flatten().map(|entry| entry.path()).collect(),
            Err(error) => {
                self.open
                    .push(format!("{} cannot be listed ({error})", at.display()));
                vec![]
            }
        }
    }

    /// What a link leads to when it leads out of the package: the harness runs that too, so it is judged as the package
    /// is, and a directory there is walked as well. A link inside the package leads to an entry the walk looks at anyway.
    fn link_out(&mut self, link: &Path) -> Vec<PathBuf> {
        let Ok(target) = std::fs::canonicalize(link) else {
            self.open.push(format!(
                "{} links to a place that cannot be read",
                link.display()
            ));
            return vec![];
        };
        if target.starts_with(&self.package) {
            return vec![];
        }
        let Ok(metadata) = std::fs::metadata(&target) else {
            return vec![];
        };
        if metadata.is_dir() {
            return vec![target];
        }
        let mode = metadata.permissions().mode();
        if metadata.uid() != self.owner || mode & 0o022 != 0 {
            let says = format!(
                "{} links out to {} ({:o}, uid {})",
                link.display(),
                target.display(),
                mode & 0o777,
                metadata.uid()
            );
            self.open.push(says);
        }
        vec![]
    }
}

/// The directories above `path`, up to `/`, both as it is given and as it resolves: each is `owner`'s or root's, and none is writable by its group or others
/// unless it has the sticky bit (`/tmp` at 1777), since whoever can write a directory can put another `path` in place.
pub fn above(what: &str, path: &Path, owner: u32) -> Check {
    let what = format!("the directories above {what}");
    let real = match std::fs::canonicalize(path) {
        Ok(real) => real,
        Err(error) => {
            return check(
                &what,
                Outcome::Failed,
                format!("{} cannot be resolved: {error}", path.display()),
            )
        }
    };
    // The directories above the path as it is given, and above the place it resolves to: whoever can write the parent
    // of a link on the way (a home directory that is a link) can replace the link, whatever the target's parents are.
    let given = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut judged: HashSet<PathBuf> = HashSet::new();
    let parents = given.ancestors().skip(1).chain(real.ancestors().skip(1));
    let open: Vec<String> = parents
        .filter(|parent| judged.insert(parent.to_path_buf()))
        .filter_map(|parent| {
            let metadata = std::fs::metadata(parent).ok()?;
            let mode = metadata.permissions().mode();
            let is_others = metadata.uid() != owner && metadata.uid() != 0;
            let is_writable = mode & 0o022 != 0 && mode & 0o1000 == 0;
            (is_others || is_writable).then(|| {
                format!(
                    "{} ({:o}, uid {})",
                    parent.display(),
                    mode & 0o7777,
                    metadata.uid()
                )
            })
        })
        .collect();
    if open.is_empty() {
        return check(
            &what,
            Outcome::Passed,
            format!(
                "each up to / is this user's or root's, and closed to writing by others ({})",
                real.display()
            ),
        );
    }
    check(
        &what,
        Outcome::Failed,
        format!(
            "{}: chmod go-w them, or set the sticky bit",
            open.join(", ")
        ),
    )
}

/// This node's data directory, the harness's state directory and its package, each with the directories above it: what
/// `agency talk-check` judges of the places on this machine. A place it does not know (no state directory) is left out.
pub fn places(data: &Path, state: Option<&Path>, package: Option<&Path>, owner: u32) -> Vec<Check> {
    let mut checks = vec![
        data_dir(data, owner),
        above("this node's data directory", data, owner),
    ];
    if let Some(state) = state {
        checks.push(above("the harness's state directory", state, owner));
    }
    if let Some(package) = package {
        checks.push(self::package(package, owner));
        checks.push(above("the harness's package", package, owner));
    }
    checks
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
