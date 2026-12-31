//! Where the node keeps the owner's plugin switches and attachments (`plugins/state.json`), the last good answer of
//! each attachment (`plugin-answers/<org>/<unit>/<plugin>.json`), the record of broken rules (`rule-breakings.json`)
//! and the KPIs that take their numbers from a plugin (`kpi-sources.json`),
//! as `docs/data.md` lists them: business data of the owner's and what it leads to, so the directories are the
//! account's alone (`0700`) and so are the files (`0600`).
use crate::files::{io_error, temp_path, DataDir};
use crate::strict_read::read_one_strict;
use agency_core::error::Result;
use agency_core::plugins::breakings::RuleBreakings;
use agency_core::plugins::{AttachmentOf, KeptAnswer, KpiSources, LinkStarts, PluginState};
use agency_core::ports::PluginStore;
use std::fs;
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

/// The switches and attachments, in a directory of their own.
const PLUGIN_STATE: &str = "plugins/state.json";
/// The last good answers, one file for each attachment.
const PLUGIN_ANSWERS: &str = "plugin-answers";
/// The record of broken rules: ids and times, and the node's own words of a request until its attempt is settled.
const RULE_BREAKINGS: &str = "rule-breakings.json";
/// Which plugin output each linked KPI takes its numbers from.
const KPI_SOURCES: &str = "kpi-sources.json";
const KPI_LINK_STARTS: &str = "kpi-link-starts.json";

impl DataDir {
    fn plugin_state_path(&self) -> PathBuf {
        self.root().join(PLUGIN_STATE)
    }

    /// Outside `plugins`, which holds each plugin's working directory, so that no command finds them beside its own.
    fn plugin_answer_path(&self, attachment: &AttachmentOf) -> PathBuf {
        let AttachmentOf { org, unit, plugin } = attachment;
        self.root()
            .join(PLUGIN_ANSWERS)
            .join(org.as_str())
            .join(unit.as_str())
            .join(format!("{plugin}.json"))
    }
}

/// `text` as the whole of the file at `path`, the account's alone (`0600`) in directories of its own (`0700`): written
/// beside it and put in its place by a rename, so that a reader sees one or the other. The directories from `top` down
/// are made, or have their mode set, on the way.
fn write_private(top: &Path, path: &Path, text: &str) -> Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io_error(path, "no parent directory"))?;
    fs::create_dir_all(dir).map_err(|error| io_error(dir, error))?;
    for one in dir.ancestors().take_while(|one| one.starts_with(top)) {
        fs::set_permissions(one, fs::Permissions::from_mode(0o700))
            .map_err(|error| io_error(one, error))?;
    }
    let tmp = temp_path(path);
    fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(&tmp)
        .and_then(|mut file| {
            file.write_all(text.as_bytes())?;
            file.sync_all()
        })
        .map_err(|error| io_error(&tmp, error))?;
    fs::rename(&tmp, path).map_err(|error| io_error(path, error))
}

impl PluginStore for DataDir {
    /// A file that is not there is none on and none attached; one that is there and cannot be read or parsed is an
    /// error, so that nothing writes over it.
    fn plugin_state(&self) -> Result<PluginState> {
        Ok(read_one_strict(&self.plugin_state_path())?.unwrap_or_default())
    }

    fn save_plugin_state(&self, state: &PluginState) -> Result<()> {
        let path = self.plugin_state_path();
        let text =
            serde_json::to_string_pretty(state).map_err(|error| io_error(&path, error))? + "\n";
        write_private(&self.root().join("plugins"), &path, &text)
    }

    fn plugin_answer(&self, attachment: &AttachmentOf) -> Result<Option<KeptAnswer>> {
        read_one_strict(&self.plugin_answer_path(attachment))
    }

    fn save_plugin_answer(&self, attachment: &AttachmentOf, kept: &KeptAnswer) -> Result<()> {
        let path = self.plugin_answer_path(attachment);
        let text = serde_json::to_string(kept).map_err(|error| io_error(&path, error))? + "\n";
        write_private(&self.root().join(PLUGIN_ANSWERS), &path, &text)
    }

    fn remove_plugin_answer(&self, attachment: &AttachmentOf) -> Result<()> {
        let path = self.plugin_answer_path(attachment);
        match fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(io_error(&path, error))
            }
            _ => Ok(()),
        }
    }

    fn rule_breakings(&self) -> Result<RuleBreakings> {
        let path = self.root().join(RULE_BREAKINGS);
        // A time the clock cannot read does not parse as a `Timestamp`, so such a record is an error here too. The error
        // names the file, never its path or what it holds: `agency status` says it.
        Ok(read_one_strict(&path)?.unwrap_or_default())
    }

    fn save_rule_breakings(&self, record: &RuleBreakings) -> Result<()> {
        let path = self.root().join(RULE_BREAKINGS);
        let text =
            serde_json::to_string_pretty(record).map_err(|error| io_error(&path, error))? + "\n";
        write_private(self.root(), &path, &text)
    }

    fn kpi_sources(&self) -> Result<KpiSources> {
        Ok(read_one_strict(&self.root().join(KPI_SOURCES))?.unwrap_or_default())
    }

    fn save_kpi_sources(&self, sources: &KpiSources) -> Result<()> {
        let path = self.root().join(KPI_SOURCES);
        let text =
            serde_json::to_string_pretty(sources).map_err(|error| io_error(&path, error))? + "\n";
        write_private(self.root(), &path, &text)
    }

    fn kpi_link_starts(&self) -> Result<LinkStarts> {
        Ok(read_one_strict(&self.root().join(KPI_LINK_STARTS))?.unwrap_or_default())
    }

    fn save_kpi_link_starts(&self, starts: &LinkStarts) -> Result<()> {
        let path = self.root().join(KPI_LINK_STARTS);
        let text =
            serde_json::to_string_pretty(starts).map_err(|error| io_error(&path, error))? + "\n";
        write_private(self.root(), &path, &text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::Id;

    fn mode(path: &std::path::Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn the_state_is_kept_whole_in_the_accounts_own_directory_and_file() {
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::new(dir.path().to_owned());
        assert_eq!(
            data.plugin_state().unwrap(),
            PluginState::default(),
            "none kept is none"
        );
        let state = PluginState {
            on: [Id::parse("uptime").unwrap()].into(),
            attachments: vec![],
        };
        data.save_plugin_state(&state).unwrap();
        assert_eq!(data.plugin_state().unwrap(), state);
        assert_eq!(mode(&dir.path().join("plugins")), 0o700);
        assert_eq!(mode(&dir.path().join("plugins/state.json")), 0o600);
        let names: Vec<_> = fs::read_dir(dir.path().join("plugins"))
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(names, ["state.json"], "nothing else left beside it");
    }

    #[test]
    fn the_record_of_broken_rules_is_the_accounts_own_and_one_that_cannot_be_read_is_an_error_left_as_it_is(
    ) {
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::new(dir.path().to_owned());
        assert_eq!(
            data.rule_breakings().unwrap(),
            RuleBreakings::default(),
            "none kept is empty"
        );
        let record = RuleBreakings {
            notices: vec![agency_proto::Timestamp::parse("2026-12-08T00:00:00Z").unwrap()],
            ..RuleBreakings::default()
        };
        data.save_rule_breakings(&record).unwrap();
        assert_eq!(data.rule_breakings().unwrap(), record);
        assert_eq!(mode(&dir.path().join("rule-breakings.json")), 0o600);
        for broken in ["{ not json", "{\"notices\": [\"2026-13-40T00:00:00Z\"]}"] {
            fs::write(dir.path().join("rule-breakings.json"), broken).unwrap();
            assert!(data.rule_breakings().is_err(), "{broken}");
            assert_eq!(
                fs::read_to_string(dir.path().join("rule-breakings.json")).unwrap(),
                broken
            );
        }
    }

    #[test]
    fn a_state_that_cannot_be_read_is_an_error_and_is_never_written_over_by_a_read() {
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::new(dir.path().to_owned());
        fs::create_dir_all(dir.path().join("plugins")).unwrap();
        fs::write(dir.path().join("plugins/state.json"), "{ not json").unwrap();
        assert!(data.plugin_state().is_err());
        assert_eq!(
            fs::read_to_string(dir.path().join("plugins/state.json")).unwrap(),
            "{ not json"
        );
    }
}
