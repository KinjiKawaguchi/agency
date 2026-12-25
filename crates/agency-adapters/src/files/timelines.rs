//! `timelines/<org>/<team>/<digest>.json`: one file for each agent, named by the SHA-256 of its name, since a name a
//! runtime gives is not a file name. The file holds the name and what is kept of its timeline.
use super::{io_error, remove, write_json, DataDir};
use crate::strict_read::read_one_strict;
use agency_core::ports::{TimelineAgents, TimelineStore, TimelineTeams};
use agency_core::timeline::TimelineRecord;
use agency_core::{Error, Result};
use agency_proto::Id;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

const FOLDER: &str = "timelines";

#[derive(Serialize, Deserialize)]
struct Kept<R> {
    name: String,
    record: R,
}

impl DataDir {
    fn timeline_folder(&self, org: &Id, team: &Id) -> PathBuf {
        self.dir(FOLDER).join(org.as_str()).join(team.as_str())
    }

    fn timeline_files(&self, org: &Id, team: &Id) -> Result<Vec<PathBuf>> {
        let mut files = entries(&self.timeline_folder(org, team))?;
        files.retain(|path| path.extension().is_some_and(|kind| kind == "json"));
        Ok(files)
    }

    fn timeline_file(&self, org: &Id, team: &Id, agent: &str) -> PathBuf {
        let digest: String = Sha256::digest(agent.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        self.timeline_folder(org, team)
            .join(format!("{digest}.json"))
    }
}

/// The reason a file cannot be read is left out of the error: a parser's words can quote what the file holds, which
/// no answer and no log line may hold.
fn kept(path: &Path) -> Result<Option<Kept<TimelineRecord>>> {
    read_one_strict(path).map_err(|_| {
        let name = path
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned());
        Error::internal(format!("{FOLDER}/{name} of this node could not be read"))
    })
}

/// What is in a folder; nothing when there is no folder.
fn entries(folder: &Path) -> Result<Vec<PathBuf>> {
    match fs::read_dir(folder) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(io_error(folder, error)),
        Ok(found) => found
            .map(|entry| entry.map(|entry| entry.path()))
            .collect::<std::io::Result<_>>()
            .map_err(|error| io_error(folder, error)),
    }
}

fn id_of(path: &Path) -> Option<Id> {
    Id::parse(path.file_name()?.to_str()?).ok()
}

impl TimelineStore for DataDir {
    fn timeline(&self, org: &Id, team: &Id, agent: &str) -> Result<Option<TimelineRecord>> {
        Ok(kept(&self.timeline_file(org, team, agent))?.map(|kept| kept.record))
    }

    fn save_timeline(
        &self,
        org: &Id,
        team: &Id,
        agent: &str,
        record: &TimelineRecord,
    ) -> Result<()> {
        let kept = Kept {
            name: agent.to_owned(),
            record,
        };
        write_json(&self.timeline_file(org, team, agent), &kept)
    }

    fn remove_timeline(&self, org: &Id, team: &Id, agent: &str) -> Result<()> {
        remove(&self.timeline_file(org, team, agent))
    }

    fn timeline_agents(&self, org: &Id, team: &Id) -> Result<TimelineAgents> {
        let mut found = TimelineAgents::default();
        for path in self.timeline_files(org, team)? {
            match kept(&path) {
                Ok(kept) => found.names.extend(kept.map(|kept| kept.name)),
                Err(error) => found.unreadable.push(error.message),
            }
        }
        found.names.sort_unstable();
        Ok(found)
    }

    fn timeline_count(&self, org: &Id, team: &Id) -> Result<usize> {
        Ok(self.timeline_files(org, team)?.len())
    }

    fn timeline_teams(&self) -> Result<TimelineTeams> {
        let mut found = TimelineTeams::default();
        for org_folder in entries(&self.dir(FOLDER))? {
            let Some(org) = id_of(&org_folder) else {
                continue;
            };
            match entries(&org_folder) {
                Ok(folders) => found.teams.extend(
                    folders
                        .iter()
                        .filter_map(|folder| id_of(folder).map(|team| (org.clone(), team))),
                ),
                Err(_) => found
                    .unreadable
                    .push(format!("{FOLDER}/{org} of this node could not be listed")),
            }
        }
        found.teams.sort_unstable();
        Ok(found)
    }
}
