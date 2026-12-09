//! **A claim keeps the invited person's address only while it is open** (agency#3814, Done-when 7 of #201), over
//! generated claim records and times, run on the production `ClaimRecord::kept_at`, the one function every write of a
//! claim goes through (`keep_claim`) and the node's own pass applies.
//!
//! For every record and every `now`, the record `kept_at` gives:
//! - keeps its address exactly when its claim is open: a link not redeemed and not past its expiry, or a redemption that
//!   waits for the owner and is not past its end; the instants themselves are decided as `is_claimant` decides them (the
//!   expiry and the end are not open);
//! - has no address otherwise, whatever the state: expired, redeemed and ended, confirmed, or a time that cannot be read;
//! - is the same record in everything but the address, so the key a confirmed claim needs, the seat and the expiry stay;
//! - gives the same record again when it is applied again, so a record saved twice, or by the pass after a step, never
//!   gets the address back, and one without it stays without.
//!
//! The oracle works the open time out from the offsets the record was generated with, and does not call `is_open`.
//!
//! Bounds and assumptions: three states, times up to about a year before or after `now` and the instants of their
//! edges, and a time that is no time; one address. The store, its lock and the steps that call `keep_claim` are run by
//! the node's tests (`tests/claim_address.rs`), not here.
use super::*;
use agency_proto::AccountKey;
use proptest::prelude::*;

const NOW: &str = "2026-12-09T10:00:00Z";
const ADDRESS: &str = "carol@example.com";
const WEEK: i64 = CLAIM_DAYS * 24 * 3600;
const YEAR: i64 = 366 * 24 * 3600;

fn now() -> OffsetDateTime {
    clock::parse(NOW).unwrap()
}

/// A time `offset` seconds from `now`, or a text that is no time.
fn text(offset: Option<i64>) -> String {
    offset.map_or_else(
        || "not a time".to_owned(),
        |seconds| clock::format(now() + Duration::seconds(seconds)),
    )
}

#[derive(Clone, Copy, Debug)]
enum Kind {
    Open,
    Redeemed,
    Confirmed,
}

fn record(kind: Kind, expires: Option<i64>, redeemed: Option<i64>) -> ClaimRecord {
    let redemption = Redemption {
        public_key: AccountKey::from_seed([9; 32]).public(),
        label: "Firefox".into(),
        redeemed_at: text(redeemed),
    };
    ClaimRecord {
        org: Id::parse("acme").unwrap(),
        seat: Id::parse("carol").unwrap(),
        email: ADDRESS.into(),
        expires_at: text(expires),
        state: match kind {
            Kind::Open => ClaimState::Open,
            Kind::Redeemed => ClaimState::Redeemed(redemption),
            Kind::Confirmed => ClaimState::Confirmed(redemption),
        },
    }
}

/// Whether the claim is open at `now`, worked out from the offsets alone: a link is open until its expiry, a redemption
/// for a week after it was redeemed, and neither when the time cannot be read.
fn is_open(kind: Kind, expires: Option<i64>, redeemed: Option<i64>) -> bool {
    match kind {
        Kind::Open => expires.is_some_and(|seconds| seconds > 0),
        Kind::Redeemed => redeemed.is_some_and(|seconds| seconds + WEEK > 0),
        Kind::Confirmed => false,
    }
}

/// An offset from `now`: anywhere in a year either side, or one of the instants at the edges of an expiry and of an end.
fn offset() -> impl Strategy<Value = Option<i64>> {
    prop_oneof![
        8 => (-YEAR..YEAR).prop_map(Some),
        4 => prop_oneof![Just(0), Just(1), Just(-1), Just(-WEEK), Just(-WEEK + 1), Just(-WEEK - 1), Just(WEEK), Just(WEEK + 1)].prop_map(Some),
        1 => Just(None),
    ]
}

fn kind() -> impl Strategy<Value = Kind> {
    prop_oneof![
        Just(Kind::Open),
        Just(Kind::Redeemed),
        Just(Kind::Confirmed)
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2048))]

    #[test]
    fn a_claim_keeps_the_address_exactly_while_it_is_open(kind in kind(), expires in offset(), redeemed in offset()) {
        let before = record(kind, expires, redeemed);
        let open = is_open(kind, expires, redeemed);
        prop_assert_eq!(before.is_open(now()), open, "is_open disagrees with the offsets");
        let kept = before.clone().kept_at(now());
        if open {
            prop_assert_eq!(&kept, &before, "an open claim lost something it keeps");
        } else {
            prop_assert_eq!(&kept.email, "", "a claim that is not open kept the address");
            prop_assert_eq!(ClaimRecord { email: ADDRESS.into(), ..kept.clone() }, before, "more than the address changed");
        }
        prop_assert_eq!(kept.clone().kept_at(now()), kept, "the record changed when it was kept again");
    }
}
