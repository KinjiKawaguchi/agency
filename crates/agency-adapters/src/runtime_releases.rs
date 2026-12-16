//! Which harness release each hosted team's runtime says it is (`version` of `describe`, docs/protocol.md). The
//! node reads `describe` when it first calls a team's runtime and again as `runtime::described` says; what it read
//! last is kept in `runtime-releases.json` of the data directory, so that `agency status`, a separate process, can
//! print it. A team with no entry has not been read since the file was made; an entry without a `version` is a
//! runtime that did not say. An entry of a team the node no longer hosts is dropped the next time a team is noted.
use crate::files::{write_json, DataDir};
use crate::strict_read::read_one_strict;
use agency_core::ports::Clock;
use agency_proto::clock;
use agency_proto::runtime::Describe;
use agency_proto::Id;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

/// The file of the data directory that holds what the runtimes said.
pub const FILE: &str = "runtime-releases.json";

/// What a team's runtime last said, and when the node read it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reported {
    /// The harness release, when the runtime said one that is within the limits (`Describe::release`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    pub read_at: String,
}

fn key(org: &Id, team: &Id) -> String {
    format!("{org}/{team}")
}

/// What the file holds, by `<org>/<team>`: nothing when it is not there, and an error naming it when it is there and
/// cannot be read, so that `agency status` says so instead of "not read yet" for every team.
pub fn read(data: &DataDir) -> agency_core::Result<BTreeMap<String, Reported>> {
    Ok(read_one_strict(&data.root().join(FILE))?.unwrap_or_default())
}

/// What `status` says of a team's runtime, from what `read` returned.
pub fn say(kept: &BTreeMap<String, Reported>, org: &Id, team: &Id) -> String {
    match kept.get(&key(org, team)) {
        None => "runtime release not read yet".to_owned(),
        Some(Reported {
            version: Some(version),
            read_at,
        }) => format!("runtime release {version}, read {read_at}"),
        Some(Reported {
            version: None,
            read_at,
        }) => format!("runtime does not say its release, read {read_at}"),
    }
}

/// Writes what a runtime said into the file, one entry for each team the node hosts.
///
/// The file is shared by the processes of one node (`agency serve` and the commands, each of which reads
/// `describe` for its own use), so every note reads the file again and adds its entry to what is there; it
/// never writes back the copy it read when it started.
pub struct ReleaseLog {
    path: PathBuf,
    clock: Arc<dyn Clock>,
    /// The teams the node serves: those it served at the start and those noted since, as teams the definition places
    /// on the node come while it runs. An entry of any other team is dropped at the next note.
    hosted: Mutex<BTreeSet<String>>,
    /// Serves the notes of this process one at a time.
    writing: Mutex<()>,
}

impl ReleaseLog {
    /// A log in `data`'s directory for the teams `hosted` (org and team).
    pub fn new<'a>(
        data: &DataDir,
        clock: Arc<dyn Clock>,
        hosted: impl IntoIterator<Item = (&'a Id, &'a Id)>,
    ) -> Self {
        Self {
            path: data.root().join(FILE),
            clock,
            hosted: Mutex::new(
                hosted
                    .into_iter()
                    .map(|(org, team)| key(org, team))
                    .collect(),
            ),
            writing: Mutex::new(()),
        }
    }

    /// Notes what `description` says about the team's runtime. A file that cannot be written is left
    /// alone: the release is not needed to serve the team. A file that cannot be read is replaced by this entry: it
    /// holds only what the runtimes said, and each says it again when it is read.
    pub fn note(&self, org: &Id, team: &Id, description: &Describe) {
        let entry = Reported {
            version: description.release().map(str::to_owned),
            read_at: clock::format(self.clock.now()),
        };
        let _one_at_a_time = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut kept: BTreeMap<String, Reported> = match read_one_strict(&self.path) {
            Ok(kept) => kept.unwrap_or_default(),
            Err(_) => BTreeMap::new(),
        };
        let hosted = {
            let mut hosted = self.hosted.lock().unwrap_or_else(PoisonError::into_inner);
            hosted.insert(key(org, team));
            hosted.clone()
        };
        kept.retain(|name, _| hosted.contains(name));
        kept.insert(key(org, team), entry);
        let _ = write_json(&self.path, &kept);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    #[test]
    fn a_team_is_said_by_what_its_runtime_reported() {
        let kept = BTreeMap::from([
            (
                "acme/app".to_owned(),
                Reported {
                    version: Some("0.7.2".into()),
                    read_at: "2026-11-28T01:00:00Z".into(),
                },
            ),
            (
                "acme/old".to_owned(),
                Reported {
                    version: None,
                    read_at: "2026-11-28T01:00:00Z".into(),
                },
            ),
        ]);
        let said = |team| say(&kept, &id("acme"), &id(team));
        assert_eq!(
            said("app"),
            "runtime release 0.7.2, read 2026-11-28T01:00:00Z"
        );
        assert_eq!(
            said("old"),
            "runtime does not say its release, read 2026-11-28T01:00:00Z"
        );
        assert_eq!(said("new"), "runtime release not read yet");
    }
}
