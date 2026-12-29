//! The org definitions, the history of their versions and when each was taken, the marks and suspensions of unit keys,
//! and the start of a recovery.
use super::{write_json, DataDir};
use agency_core::ports::{OrgStore, SuspendedKey};
use agency_core::Result;
use agency_proto::org::SignedOrg;
use agency_proto::Id;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

impl DataDir {
    fn recovery_start_path(&self, org: &Id, version: u64) -> PathBuf {
        self.dir("orgs")
            .join(format!("{org}.history"))
            .join(format!("{version:06}.recovery-start.json"))
    }

    fn version_taken_path(&self, org: &Id, version: u64) -> PathBuf {
        self.dir("orgs")
            .join(format!("{org}.history"))
            .join(format!("{version:06}.taken.json"))
    }

    fn org_version_path(&self, org: &Id, version: u64) -> PathBuf {
        self.dir("orgs")
            .join(format!("{org}.history"))
            .join(format!("{version:06}.json"))
    }

    fn org_path(&self, org: &Id) -> PathBuf {
        self.dir("orgs").join(format!("{org}.json"))
    }

    /// The suspended unit keys, by org: none when the file is not there, an error when it cannot be read.
    pub(super) fn suspended_unit_keys_of_all(&self) -> Result<BTreeMap<Id, Vec<SuspendedKey>>> {
        Ok(
            crate::strict_read::read_one_strict(&self.0.join("suspended-unit-keys.json"))?
                .unwrap_or_default(),
        )
    }
}

impl OrgStore for DataDir {
    fn load_org(&self, org: &Id) -> Result<Option<SignedOrg>> {
        Ok(self.load_org_shared(org)?.map(|doc| (*doc).clone()))
    }

    fn load_org_shared(&self, org: &Id) -> Result<Option<Arc<SignedOrg>>> {
        self.1.load(org, &self.org_path(org))
    }

    fn load_org_version(&self, org: &Id, version: u64) -> Result<Option<SignedOrg>> {
        crate::strict_read::read_one_strict(&self.org_version_path(org, version))
    }

    fn save_org(&self, doc: &SignedOrg) -> Result<()> {
        // Before the version is written, so a release that cannot read units never finds one it can't read.
        if doc.body.is_in_units() {
            self.raise_format(agency_core::data_format::UNITS)?;
        }
        let org = &doc.body.org;
        crate::org_versions::refuse_older(&self.org_version_path(org, doc.body.version + 1), doc)?;
        let history = self.org_version_path(org, doc.body.version);
        crate::org_versions::keep_version_once(&history, doc)?;
        self.1.write(org, || write_json(&self.org_path(org), doc))
    }

    fn lock_versions(&self, org: &Id, wait: bool) -> Result<Option<Box<dyn Send>>> {
        crate::org_versions::lock(&self.dir("orgs"), org, wait, self.2)
    }

    fn suspended_unit_keys(&self, org: &Id) -> Result<Vec<SuspendedKey>> {
        let all = self.suspended_unit_keys_of_all()?;
        Ok(all.get(org).cloned().unwrap_or_default())
    }

    fn unit_marks(&self, org: &Id) -> Result<Vec<agency_core::ports::UnitMark>> {
        let path = self.dir("orgs").join(format!("{org}.unit-marks.json"));
        Ok(crate::strict_read::read_one_strict(&path)?.unwrap_or_default())
    }

    fn add_unit_mark(
        &self,
        org: &Id,
        mark: &agency_core::ports::UnitMark,
        since: &str,
    ) -> Result<()> {
        let since = agency_proto::clock::parse(since);
        let is_recent = |one: &agency_core::ports::UnitMark| {
            agency_proto::clock::parse(&one.at)
                .zip(since)
                .is_none_or(|(at, since)| at >= since)
        };
        let mut marks: Vec<agency_core::ports::UnitMark> = self
            .unit_marks(org)?
            .into_iter()
            .filter(is_recent)
            .collect();
        marks.push(mark.clone());
        write_json(
            &self.dir("orgs").join(format!("{org}.unit-marks.json")),
            &marks,
        )
    }

    fn set_unit_key_suspended(
        &self,
        org: &Id,
        key: &SuspendedKey,
        is_suspended: bool,
    ) -> Result<()> {
        let path = self.0.join("suspended-unit-keys.json");
        let mut all = self.suspended_unit_keys_of_all()?;
        let keys = all.entry(org.clone()).or_default();
        keys.retain(|one| one != key);
        if is_suspended {
            keys.push(key.clone());
        }
        all.retain(|_, keys| !keys.is_empty());
        write_json(&path, &all)
    }

    fn archive_org(&self, org: &Id, name: &str) -> Result<String> {
        self.archive_org_files(org, name)
    }

    fn read_orgs(&self) -> Result<Vec<SignedOrg>> {
        // An org's file is `<org id>.json`; the folder holds other files too (`<org id>.unit-marks.json`, `<org id>.history/`,
        // `<org id>.lock`), and those are not orgs.
        crate::strict_read::read_all_strict(&self.dir("orgs"), |stem| Id::parse(stem).is_ok())
    }

    fn note_recovery_start(&self, org: &Id, version: u64, at: &str) -> Result<()> {
        write_json(&self.recovery_start_path(org, version), at)
    }

    fn recovery_started(&self, org: &Id, version: u64) -> Result<Option<String>> {
        crate::strict_read::read_one_strict(&self.recovery_start_path(org, version))
    }

    fn note_version_taken(&self, org: &Id, version: u64, at: &str) -> Result<()> {
        let path = self.version_taken_path(org, version);
        if path.exists() {
            return Ok(());
        }
        write_json(&path, at)
    }

    fn version_taken(&self, org: &Id, version: u64) -> Result<Option<String>> {
        crate::strict_read::read_one_strict(&self.version_taken_path(org, version))
    }
}
