//! The parcels for other nodes, and the ones refused.
use super::{remove, write_json, DataDir};
use agency_core::outbox::Parcel;
use agency_core::ports::OutboxStore;
use agency_core::Result;

impl OutboxStore for DataDir {
    fn put_parcel(&self, parcel: &Parcel) -> Result<()> {
        write_json(
            &self.dir("outbox").join(format!("{}.json", parcel.id)),
            parcel,
        )
    }

    fn pending_parcels(&self) -> Result<Vec<Parcel>> {
        crate::strict_read::read_all_strict(&self.dir("outbox"), |_| true)
    }

    fn remove_parcel(&self, id: &str) -> Result<()> {
        remove(&self.dir("outbox").join(format!("{id}.json")))
    }

    fn refuse_parcel(&self, parcel: &Parcel) -> Result<()> {
        write_json(
            &self.dir("refused").join(format!("{}.json", parcel.id)),
            parcel,
        )
    }

    fn refused_parcels(&self) -> Result<Vec<Parcel>> {
        crate::strict_read::read_all_strict(&self.dir("refused"), |_| true)
    }

    fn prune_refused(&self, keep_days: u32, now: &str) -> Result<()> {
        self.prune_refused_parcels(keep_days, now)
    }
}
