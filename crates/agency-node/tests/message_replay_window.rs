//! A taken message id is kept for as long as a copy of the message can still pass the freshness check, so the team's
//! node takes a relayed copy at most once, whoever relays it. Checks every arrival age (-300..=3600 s, message `at`
//! up to 5 minutes ahead to an hour old) and every later second, plus half-second offsets, on the production functions.
use agency_proto::clock;
use agency_proto::clock::{Duration, OffsetDateTime};
use agency_proto::message::{is_fresh_at, is_still_replayable};

#[test]
fn a_taken_id_outlives_every_fresh_copy() {
    let arrival = OffsetDateTime::from_unix_timestamp(1_800_000_000).unwrap();
    let recorded = clock::format(arrival);
    for age_on_arrival in -300i64..=3600 {
        let at = clock::format(arrival - Duration::seconds(age_on_arrival));
        assert!(
            is_fresh_at(&at, arrival),
            "fresh on arrival: {age_on_arrival}"
        );
        for later in (0i64..=8400).step_by(1) {
            let now = arrival + Duration::milliseconds(later * 500);
            if is_fresh_at(&at, now) {
                assert!(
                    is_still_replayable(&recorded, now),
                    "a copy with age {age_on_arrival}s on arrival is fresh {}ms later, but its id is forgotten",
                    later * 500
                );
            }
        }
    }
}
