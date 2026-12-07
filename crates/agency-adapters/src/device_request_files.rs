//! Where the node keeps the devices that ask to be added (`device-requests.json`, `docs/data.md`) and the first-device
//! approvals it took (`first-device-approvals.json`). `device-requests.lock` beside them is what a writer of either holds.
use crate::files::{io_error, write_json, DataDir};
use crate::strict_read::read_one_strict;
use agency_core::devices::DeviceRequestRecord;
use agency_core::error::Result;
use agency_core::ports::DeviceRequestStore;
use std::collections::BTreeMap;
use std::fs;

/// The devices waiting to be added.
const DEVICE_REQUESTS: &str = "device-requests.json";
/// The first-device approvals taken, by digest, with when.
const TAKEN_APPROVALS: &str = "first-device-approvals.json";
/// The lock a writer of the requests or the approvals holds. Not `device-requests.json` itself, which is replaced by a
/// rename: a lock is of the file it was taken on.
const DEVICE_REQUESTS_LOCK: &str = "device-requests.lock";

impl DeviceRequestStore for DataDir {
    fn device_requests(&self) -> Result<Vec<DeviceRequestRecord>> {
        Ok(read_one_strict(&self.root().join(DEVICE_REQUESTS))?.unwrap_or_default())
    }

    fn save_device_requests(&self, requests: &[DeviceRequestRecord]) -> Result<()> {
        write_json(&self.root().join(DEVICE_REQUESTS), requests)
    }

    fn lock_device_requests(&self, wait: bool) -> Result<Option<Box<dyn Send>>> {
        let root = self.root();
        fs::create_dir_all(root).map_err(|error| io_error(root, error))?;
        crate::org_versions::lock_file(&root.join(DEVICE_REQUESTS_LOCK), DEVICE_REQUESTS, wait)
    }

    fn taken_approvals(&self) -> Result<BTreeMap<String, String>> {
        let path = self.root().join(TAKEN_APPROVALS);
        match fs::read_to_string(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(error) => Err(io_error(&path, error)),
            Ok(text) => serde_json::from_str(&text).map_err(|error| io_error(&path, error)),
        }
    }

    fn save_taken_approvals(&self, taken: &BTreeMap<String, String>) -> Result<()> {
        write_json(&self.root().join(TAKEN_APPROVALS), taken)
    }
}
