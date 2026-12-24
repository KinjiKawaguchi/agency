//! The small records of the node itself: the clients it has seen, its own origins, the accounts bound to a reader, and what its peers say about themselves.
use super::{io_error, write_json, DataDir};
use crate::strict_read::read_one_strict;
use agency_core::clients_seen::ClientsSeen;
use agency_core::peer_about::PeerAbout;
use agency_core::ports::{
    AboutStore, BoundReaderStore, ClientsSeenStore, OwnOriginStore, ReleaseStore,
};
use agency_core::releases::ReleaseBook;
use agency_core::{Error, Result};
use agency_proto::Id;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;

impl ClientsSeenStore for DataDir {
    /// `clients-seen.json`: no account and no device in it, so it is no more private than the rest.
    fn clients_seen(&self) -> Result<ClientsSeen> {
        Ok(read_one_strict(&self.0.join("clients-seen.json"))?.unwrap_or_default())
    }

    fn save_clients_seen(&self, seen: &ClientsSeen) -> Result<()> {
        write_json(&self.0.join("clients-seen.json"), seen)
    }
}

impl OwnOriginStore for DataDir {
    /// `own-origins.json`: origins only, no key and no secret. A file that is not there is no origins; one that is
    /// there and cannot be read or parsed is an error, so that nothing writes over it.
    fn own_origins(&self) -> Result<Vec<String>> {
        let path = self.0.join("own-origins.json");
        match fs::read_to_string(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(vec![]),
            Err(error) => Err(io_error(&path, error)),
            Ok(text) => serde_json::from_str(&text).map_err(|error| io_error(&path, error)),
        }
    }

    fn save_own_origins(&self, origins: &[String]) -> Result<()> {
        write_json(&self.0.join("own-origins.json"), origins)
    }
}

impl AboutStore for DataDir {
    /// `about/<org>.json`: one file for the org, since an origin is not a file name.
    fn peer_abouts(&self, org: &Id) -> Result<BTreeMap<String, PeerAbout>> {
        // The file is named by its folder too: `<org>.json` alone could be any org's file of the node.
        let kept = read_one_strict(&self.dir("about").join(format!("{org}.json")))
            .map_err(|error| Error::internal(format!("about/{}", error.message)))?;
        Ok(kept.unwrap_or_default())
    }

    fn save_peer_abouts(&self, org: &Id, abouts: &BTreeMap<String, PeerAbout>) -> Result<()> {
        write_json(&self.dir("about").join(format!("{org}.json")), abouts)
    }
}

impl ReleaseStore for DataDir {
    fn release_book(&self) -> Result<ReleaseBook> {
        let kept = read_one_strict(&self.0.join("releases.json"))
            .map_err(|error| Error::internal(error.message))?;
        Ok(kept.unwrap_or_default())
    }

    fn save_release_book(&self, book: &ReleaseBook) -> Result<()> {
        write_json(&self.0.join("releases.json"), book)
    }

    fn release_dates(&self) -> Result<BTreeMap<String, String>> {
        let kept = read_one_strict(&self.0.join("release-dates.json"))
            .map_err(|error| Error::internal(error.message))?;
        Ok(kept.unwrap_or_default())
    }

    fn save_release_dates(&self, dates: &BTreeMap<String, String>) -> Result<()> {
        write_json(&self.0.join("release-dates.json"), dates)
    }
}

impl BoundReaderStore for DataDir {
    /// `bound-readers.json`: account ids only, no key and no signature. A file that is not there is no accounts;
    /// one that is there and cannot be read or parsed is an error, so that nothing writes over it.
    fn bound_readers(&self) -> Result<BTreeSet<Id>> {
        let path = self.0.join("bound-readers.json");
        match fs::read_to_string(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(BTreeSet::new()),
            Err(error) => Err(io_error(&path, error)),
            Ok(text) => serde_json::from_str(&text).map_err(|error| io_error(&path, error)),
        }
    }

    fn save_bound_readers(&self, accounts: &BTreeSet<Id>) -> Result<()> {
        write_json(&self.0.join("bound-readers.json"), accounts)
    }
}
