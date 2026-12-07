//! The replicas of the teams other nodes run.
use super::{write_json, DataDir};
use crate::strict_read::read_one_strict;
use agency_core::ports::ReplicaStore;
use agency_core::views::Replica;
use agency_core::{Error, Result};
use agency_proto::Id;

impl ReplicaStore for DataDir {
    fn load_replica(&self, org: &Id, team: &Id) -> Result<Option<Replica>> {
        read_one_strict(
            &self
                .dir("replicas")
                .join(org.as_str())
                .join(format!("{team}.json")),
        )
    }

    fn save_replica(&self, org: &Id, team: &Id, replica: &Replica) -> Result<()> {
        write_json(
            &self
                .dir("replicas")
                .join(org.as_str())
                .join(format!("{team}.json")),
            replica,
        )
    }

    fn delete_replica(&self, org: &Id, team: &Id) -> Result<()> {
        let path = self
            .dir("replicas")
            .join(org.as_str())
            .join(format!("{team}.json"));
        match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(Error::internal(
                format!("cannot remove {}: {error}", path.display()),
            )),
            _ => Ok(()),
        }
    }
}
