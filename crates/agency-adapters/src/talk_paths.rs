//! The harness's files for messages to agents, as this node finds them itself for `agency talk-check` (agency#949),
//! never as the runtime says: a runtime that answers for another team could report anything.
//!
//! - Where they are comes from the hosted team's `RuntimeCommand`: `SCRUM_STATE_DIR` (else `~/.claude/scrum`), with
//!   `talk/` and `config.json` below it, and `SCRUM_RUNTIME_SOCKET` (else `.runtime.sock` in the harness's package,
//!   two levels above the resolved command).
//! - `runtime.talk` is read from that `config.json` by the harness's own rules: a section the harness would ignore is
//!   none.
//! - Each path is what it says it is, belongs to the user who owns this node's data directory, and is closed to
//!   everyone else (a directory 0700, a file or a socket 0600). A link is followed, and the link and its target are
//!   both judged.
use agency_core::config::HostedTeam;
use agency_core::talk_check::{Check, Outcome};
use agency_proto::talk_settings::{TalkPath, TalkPathKind, TalkSettingsReport};
use agency_proto::{Id, PublicKey};
use std::os::unix::fs::{FileTypeExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// The most bytes of the harness's `config.json` read.
const MOST_CONFIG_BYTES: u64 = 1 << 20;

/// Where the hosted team's configuration puts the harness's files: the paths, or why they cannot be known here.
pub fn expected(hosted: &HostedTeam, home: Option<&Path>) -> Result<Vec<TalkPath>, String> {
    let env = &hosted.runtime.env;
    // The runtime runs with the team's own HOME when its environment sets one, and the node's otherwise.
    let home = env
        .get("HOME")
        .map(PathBuf::from)
        .or_else(|| home.map(Path::to_path_buf));
    let state = match env.get("SCRUM_STATE_DIR") {
        Some(dir) => absolute("SCRUM_STATE_DIR", dir)?,
        None => home
            .ok_or("this node has no home directory, so the harness's default state directory is unknown")?
            .join(".claude")
            .join("scrum"),
    };
    let socket = match env.get("SCRUM_RUNTIME_SOCKET") {
        Some(path) => absolute("SCRUM_RUNTIME_SOCKET", path)?,
        None => package_dir(hosted)?.join(".runtime.sock"),
    };
    let socket_dir = socket.parent().map(Path::to_path_buf).unwrap_or_default();
    let at = |what: &str, path: &Path, kind: TalkPathKind| TalkPath {
        what: what.into(),
        path: path.display().to_string(),
        kind,
    };
    Ok(vec![
        at("state", &state, TalkPathKind::Dir),
        at("talk", &state.join("talk"), TalkPathKind::Dir),
        at("config", &state.join("config.json"), TalkPathKind::File),
        at("socket", &socket, TalkPathKind::Socket),
        at("socketDir", &socket_dir, TalkPathKind::Dir),
        // Where the harness keeps the record of each `writeId` it has answered (agency#1502), apart from `talk/` and the
        // requests' files. A harness before `writeId` has none.
        at("writes", &state.join("writes"), TalkPathKind::Dir),
    ])
}

fn absolute(name: &str, value: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(value);
    if !path.is_absolute() {
        return Err(format!(
            "the team's {name} is {value}, a relative path, which depends on where the node starts the runtime: set it to an absolute one"
        ));
    }
    Ok(path)
}

/// The harness's package: two levels above its command (`<package>/bin/scrum`), links resolved.
pub fn package_dir(hosted: &HostedTeam) -> Result<PathBuf, String> {
    let program = hosted
        .runtime
        .command
        .first()
        .ok_or("the team's runtime has no command")?;
    let found = if program.contains('/') {
        PathBuf::from(program)
    } else {
        let search = hosted
            .runtime
            .env
            .get("PATH")
            .cloned()
            .or_else(|| std::env::var("PATH").ok())
            .unwrap_or_default();
        std::env::split_paths(&search)
            .map(|dir| dir.join(program))
            .find(|candidate| candidate.is_file())
            .ok_or_else(|| format!("{program}, the team's runtime, is not on the PATH"))?
    };
    let real = std::fs::canonicalize(&found)
        .map_err(|error| format!("{} cannot be resolved: {error}", found.display()))?;
    real.parent()
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .ok_or_else(|| format!("{} is in no package", real.display()))
}

/// `runtime.talk` of the harness's `config.json` at `path`, by the harness's rules: `Ok(None)` when it has none, or
/// one the harness would ignore.
pub fn read_config(path: &Path) -> Result<Option<TalkSettingsReport>, String> {
    let size = std::fs::metadata(path)
        .map_err(|error| error.to_string())?
        .len();
    if size > MOST_CONFIG_BYTES {
        return Err(format!("{} is larger than 1 MiB", path.display()));
    }
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    let config: serde_json::Value =
        serde_json::from_str(&text).map_err(|error| format!("is not JSON: {error}"))?;
    Ok(config.pointer("/runtime/talk").and_then(talk_section))
}

/// A `runtime.talk` section as the harness reads it (`parseTalk`): any field of the wrong shape makes it none.
fn talk_section(talk: &serde_json::Value) -> Option<TalkSettingsReport> {
    let enabled = talk.get("enabled")?.as_bool()?;
    let root_key = talk.get("rootKey")?.as_str()?;
    PublicKey::try_from(root_key.to_owned())
        .ok()
        .filter(PublicKey::is_ed25519)?;
    // The harness's member ids are an org's ids: lowercase letters, digits and -, at most 40.
    let member = |field: &str| Id::parse(talk.get(field)?.as_str()?).ok();
    let custody = match talk.get("custody") {
        None => vec!["hardware".to_owned()],
        Some(listed) => {
            let names: Vec<String> = listed
                .as_array()?
                .iter()
                .map(|one| one.as_str().map(str::to_owned))
                .collect::<Option<_>>()?;
            let is_known = names
                .iter()
                .all(|one| one == "hardware" || one == "browser");
            (!names.is_empty() && is_known).then_some(names)?
        }
    };
    Some(TalkSettingsReport {
        enabled,
        root_key: Some(root_key.to_owned()),
        owner: Some(member("owner")?),
        org: Some(member("org")?),
        team: Some(member("team")?),
        custody,
        paths: vec![],
    })
}

/// The check of `path`, owned as `owner` (the uid of this node's data directory) should own it. `talk/` and the socket
/// may not be there yet, and say so.
pub fn check(path: &TalkPath, owner: u32) -> Check {
    let what = format!("the harness's {} ({})", path.what, path.path);
    let says = |outcome: Outcome, says: String| Check {
        what: what.clone(),
        outcome,
        says,
    };
    let at = Path::new(&path.path);
    let link = match std::fs::symlink_metadata(at) {
        Ok(link) => link,
        Err(_) if path.what == "talk" => {
            return says(Outcome::NotHere, "not made yet: the harness makes it at the first message; run talk-check again after it".into());
        }
        Err(_) if path.what == "writes" => {
            return says(Outcome::NotHere, "not made yet: the harness makes it at the first write of an agent, or it is a harness before writeId; run talk-check again after one".into());
        }
        Err(_) if path.kind == TalkPathKind::Socket => {
            return says(
                Outcome::NotHere,
                "no runtime server runs now: run talk-check again while one does".into(),
            );
        }
        Err(error) => return says(Outcome::Failed, format!("cannot be read: {error}")),
    };
    if link.uid() != owner {
        return says(
            Outcome::Failed,
            format!(
                "belongs to uid {}, not to the user who runs this node (uid {owner})",
                link.uid()
            ),
        );
    }
    let (target, metadata) = if link.file_type().is_symlink() {
        match std::fs::canonicalize(at).and_then(|real| Ok((std::fs::metadata(&real)?, real))) {
            Ok((metadata, real)) => (Some(real), metadata),
            Err(error) => {
                return says(
                    Outcome::Failed,
                    format!("links to a place that cannot be read: {error}"),
                )
            }
        }
    } else {
        (None, link)
    };
    let via = target.map_or_else(String::new, |real| {
        format!(" (links to {})", real.display())
    });
    match judged(path.kind, &metadata, owner) {
        Ok(mode) => says(Outcome::Passed, format!("{mode:o}, this user's{via}")),
        Err(why) => says(Outcome::Failed, format!("{why}{via}")),
    }
}

/// Whether `metadata` is of `kind`, belongs to `owner` and is closed to the group and to others: its mode when it is.
fn judged(kind: TalkPathKind, metadata: &std::fs::Metadata, owner: u32) -> Result<u32, String> {
    let file = metadata.file_type();
    let (is_kind, wanted) = match kind {
        TalkPathKind::Dir => (file.is_dir(), 0o700),
        TalkPathKind::File => (file.is_file(), 0o600),
        TalkPathKind::Socket => (file.is_socket(), 0o600),
    };
    if !is_kind {
        return Err(format!("is not a {kind:?}").to_lowercase());
    }
    if metadata.uid() != owner {
        return Err(format!(
            "belongs to uid {}, not to the user who runs this node (uid {owner})",
            metadata.uid()
        ));
    }
    // Closed to the group and to others: the owner's own bits may be fewer (0500, 0400), never more for anyone else.
    let mode = metadata.permissions().mode() & 0o777;
    if mode & 0o077 != 0 {
        return Err(format!("is {mode:o}: chmod {wanted:o} it"));
    }
    Ok(mode)
}

/// The uid that owns `dir`, this node's data directory.
pub fn owner_of(dir: &Path) -> std::io::Result<u32> {
    std::fs::metadata(dir).map(|metadata| metadata.uid())
}

#[cfg(test)]
mod tests;
