//! `request-holds.json`: the requests people have put off.
use crate::files::{write_json, DataDir};
use crate::strict_read::read_one_strict;
use agency_core::error::Result;
use agency_core::holds::RequestHolds;
use agency_core::ports::HoldStore;

const REQUEST_HOLDS: &str = "request-holds.json";

impl HoldStore for DataDir {
    fn request_holds(&self) -> Result<RequestHolds> {
        let kept = read_one_strict(&self.root().join(REQUEST_HOLDS))?;
        Ok(kept.unwrap_or_default())
    }

    fn save_request_holds(&self, holds: &RequestHolds) -> Result<()> {
        write_json(&self.root().join(REQUEST_HOLDS), holds)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_that_cannot_be_read_is_an_error_and_not_an_empty_record() {
        let dir = tempfile::tempdir().unwrap();
        let data = DataDir::new(dir.path().to_path_buf());
        assert_eq!(data.request_holds().unwrap(), RequestHolds::default());
        std::fs::write(data.root().join(REQUEST_HOLDS), b"{ not json").unwrap();
        assert!(data.request_holds().is_err());
    }
}
