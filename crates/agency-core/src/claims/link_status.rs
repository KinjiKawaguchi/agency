//! An owner's read of a seat's invitation. The claim itself stays here, including its digest and address.
use super::{ClaimRecord, ClaimState, CLAIM_DAYS};
use crate::orgs;
use crate::{Error, ErrorKind, Node, Result};
use agency_proto::claim::ClaimLinkStatus;
use agency_proto::clock::{self, Duration, OffsetDateTime, UtcOffset};
use agency_proto::{Id, Timestamp};

fn unreadable() -> Error {
    Error::internal("could not read invitation status")
}

/// The versions lock excludes a replacement or a change of seat. Redemption replaces one file atomically.
/// A concurrent rejection can remove a file during the strict read, in which case the whole read fails.
pub fn link_status(node: &Node, org: &Id, seat: &Id) -> Result<Option<ClaimLinkStatus>> {
    let _held = orgs::hold_versions(node, org).map_err(|error| match error.kind {
        ErrorKind::Unavailable => Error::new(ErrorKind::Unavailable, "try again in a moment"),
        _ => unreadable(),
    })?;
    let Some(doc) = node.store().load_org(org).map_err(|_| unreadable())? else {
        return Ok(None);
    };
    if !orgs::is_root(node, &doc) || !doc.body.seats.iter().any(|one| one.id == *seat) {
        return Ok(None);
    }

    let records = node.store().claims().map_err(|_| unreadable())?;
    let mut matches = records
        .iter()
        .map(|(_, record)| record)
        .filter(|record| record.org == *org && record.seat == *seat);
    let status = match (matches.next(), matches.next()) {
        (None, _) => ClaimLinkStatus::None,
        (Some(record), None) => status_at(record, node.now())?,
        (Some(_), Some(_)) => return Err(unreadable()),
    };
    Ok(Some(status))
}

pub(super) fn status_at(record: &ClaimRecord, now: OffsetDateTime) -> Result<ClaimLinkStatus> {
    let deadline = match &record.state {
        ClaimState::Open => clock::parse(&record.expires_at),
        ClaimState::Redeemed(used) => clock::parse(&used.redeemed_at)
            .and_then(|at| at.checked_add(Duration::days(CLAIM_DAYS))),
        ClaimState::Confirmed(_) => return Err(unreadable()),
    };
    let Some(end) = deadline else {
        return Ok(ClaimLinkStatus::Ended { until: None });
    };
    let until = timestamp(end)?;
    if now >= end {
        return Ok(ClaimLinkStatus::Ended { until: Some(until) });
    }
    Ok(if matches!(record.state, ClaimState::Open) {
        ClaimLinkStatus::Waiting { until }
    } else {
        ClaimLinkStatus::Used { until }
    })
}

/// Keep fractions of a second when the record has them so the displayed boundary agrees with redemption.
fn timestamp(end: OffsetDateTime) -> Result<Timestamp> {
    let mut text = clock::format(end.to_offset(UtcOffset::UTC));
    if end.nanosecond() != 0 {
        let whole = text.strip_suffix('Z').ok_or_else(unreadable)?;
        text = format!("{whole}.{:09}Z", end.nanosecond());
    }
    Timestamp::parse(&text).map_err(|_| unreadable())
}
