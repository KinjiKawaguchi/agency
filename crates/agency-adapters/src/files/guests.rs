//! The guests' records and the lists of what a guest was told.
use super::{remove, write_json, DataDir};
use agency_core::guests::Guest;
use agency_core::ports::GuestStore;
use agency_core::Result;
use agency_proto::client::GuestRef;
use sha2::Digest;
use std::path::PathBuf;

impl DataDir {
    fn guest_notified_path(&self, guest: &GuestRef) -> PathBuf {
        let name: String =
            sha2::Sha256::digest(format!("{}/{}", guest.org, guest.member).as_bytes())
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
        self.dir("guests")
            .join("notified")
            .join(format!("{name}.json"))
    }

    fn guest_path(&self, email: &str) -> PathBuf {
        let name: String = sha2::Sha256::digest(email.trim().to_lowercase().as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        self.dir("guests").join(format!("{name}.json"))
    }
}

impl GuestStore for DataDir {
    /// `guests/<sha256 of the email>.json`: an email is never a file name.
    fn guest(&self, email: &str) -> Result<Option<Guest>> {
        crate::strict_read::read_one_strict(&self.guest_path(email))
    }

    fn put_guest(&self, guest: &Guest) -> Result<()> {
        write_json(&self.guest_path(&guest.email), guest)
    }

    fn remove_guest(&self, email: &str) -> Result<()> {
        remove(&self.guest_path(email))
    }

    /// The records in `guests/`, one file each (the notified lists are in a directory of their own).
    fn guests(&self) -> Result<Vec<Guest>> {
        crate::strict_read::read_all_strict(&self.dir("guests"), |_| true)
    }

    /// `guests/notified/<sha256 of org/member>.json`.
    fn guest_notified(&self, guest: &GuestRef) -> Result<Option<Vec<String>>> {
        crate::strict_read::read_one_strict(&self.guest_notified_path(guest))
    }

    fn save_guest_notified(&self, guest: &GuestRef, keys: &[String]) -> Result<()> {
        write_json(&self.guest_notified_path(guest), &keys)
    }

    fn remove_guest_notified(&self, guest: &GuestRef) -> Result<()> {
        remove(&self.guest_notified_path(guest))
    }
}
