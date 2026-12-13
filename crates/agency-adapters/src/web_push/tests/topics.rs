//! The Topic header, which a push service reads in the clear, names a notice only to the subscription it is sent to:
//! it cannot be computed from the names the notice is about (an org's, a team's, a unit's id), and it still lets the
//! service replace an earlier message about the same thing.
use super::lengths::every_kind;
use super::*;
use sha2::Digest;

/// The topic anyone who knows the names could compute: a hash of the notice's collapse id with no key.
fn from_names(notice: &Notice) -> String {
    B64.encode(&Sha256::digest(notice.collapse_id().as_bytes())[..18])
}

/// The Topic header of each notice as `browser`'s push service receives it, sent at `T0`.
async fn topics(browser: &Browser, notices: &[Notice]) -> Vec<String> {
    topics_at(T0, browser, notices).await
}

/// The Topic header of each notice as `browser`'s push service receives it, sent at `now`.
async fn topics_at(now: &str, browser: &Browser, notices: &[Notice]) -> Vec<String> {
    let (url, seen) = stand_in().await;
    let subscription = browser.subscription(&format!("{url}/status/201"));
    let sender = WebPush::for_tests(Arc::new(ManualClock::at(now)));
    for notice in notices {
        sender.send(&subscription, notice).await.unwrap();
    }
    let seen = seen.lock().unwrap();
    seen.iter()
        .map(|one| one.1.get("topic").unwrap().to_str().unwrap().to_owned())
        .collect()
}

fn browser_with_auth(auth: [u8; 16]) -> Browser {
    Browser {
        auth,
        ..Browser::new()
    }
}

/// Of every kind: knowing the ids a notice is about does not give its topic.
#[tokio::test]
async fn no_topic_can_be_computed_from_the_names_of_its_notice() {
    let notices = every_kind(None);
    let sent = topics(&Browser::new(), &notices).await;
    for (notice, topic) in notices.iter().zip(&sent) {
        assert_ne!(*topic, from_names(notice), "{notice:?}");
    }
}

/// The topic is keyed per subscription: the same notice to two browsers at one push service is not one topic that
/// links them.
#[tokio::test]
async fn the_same_notice_has_unrelated_topics_at_two_subscriptions() {
    let notices = every_kind(None);
    let one = topics(&browser_with_auth([3u8; 16]), &notices).await;
    let other = topics(&browser_with_auth([4u8; 16]), &notices).await;
    for ((notice, one), other) in notices.iter().zip(&one).zip(&other) {
        assert_ne!(one, other, "{notice:?}");
    }
}

/// Control: at one subscription a notice about the same thing has the same topic, so that the push service replaces
/// the earlier message, and a notice about another thing has another.
#[tokio::test]
async fn at_one_subscription_the_same_thing_has_one_topic_and_another_thing_another() {
    let browser = Browser::new();
    let quiet = every_kind(None);
    let worded = every_kind(Some("Pixel"));
    let first = topics(&browser, &quiet).await;
    let again = topics(&browser, &worded).await;
    assert_eq!(
        first, again,
        "the texts do not change what a notice is about"
    );
    let mut distinct = first.clone();
    distinct.sort_unstable();
    distinct.dedup();
    assert_eq!(
        distinct.len(),
        first.len(),
        "each kind is about another thing"
    );
    for topic in &first {
        assert!(
            topic.len() <= 32,
            "RFC 8030 allows at most 32 characters: {topic}"
        );
        assert!(B64.decode(topic).is_ok(), "base64url: {topic}");
    }
}

/// A team node that is back replaces the notice that told it was gone.
#[tokio::test]
async fn a_team_node_that_is_back_replaces_the_notice_that_it_was_gone() {
    let team_node = |is_back: bool| Notice {
        kind: NoticeKind::TeamNode {
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            label: None,
            teams: 3,
            is_back,
        },
        badge: 1,
    };
    let sent = topics(&Browser::new(), &[team_node(false), team_node(true)]).await;
    assert_eq!(sent[0], sent[1]);
}

fn team_node_gone() -> Notice {
    Notice {
        kind: NoticeKind::TeamNode {
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            label: None,
            teams: 3,
            is_back: false,
        },
        badge: 1,
    }
}

/// Known answer, computed from docs/protocol.md apart from this code (HKDF written out with HMAC-SHA-256): HKDF-SHA-256
/// with no salt of the `auth` secret, info `agency web push topic\0`, then the UTC day `2026-11-24` of `T0`, then the
/// collapse id; 18 octets, base64url without padding.
#[tokio::test]
async fn the_topic_is_the_documented_hkdf_of_the_auth_secret_the_day_and_the_collapse_id() {
    let notice = team_node_gone();
    assert_eq!(notice.collapse_id(), "004a0485d986306deecc09f276e5b70c");
    let sent = topics(&browser_with_auth([3u8; 16]), &[notice]).await;
    assert_eq!(sent, vec!["wJVbmX6mlI0MPsCIdtXtWs5u".to_owned()]);
}

/// The same thing keeps its topic through one UTC day, and has an unrelated one on the next: a pair sent across
/// midnight UTC is not replaced, which a message that lives an hour makes the only pair lost.
#[tokio::test]
async fn the_same_thing_has_one_topic_through_a_utc_day_and_another_on_the_next() {
    let browser = browser_with_auth([3u8; 16]);
    let notice = [team_node_gone()];
    let morning = topics_at("2026-11-24T00:00:00Z", &browser, &notice).await;
    let night = topics_at("2026-11-24T23:59:59Z", &browser, &notice).await;
    let next_day = topics_at("2026-11-25T00:00:00Z", &browser, &notice).await;
    assert_eq!(morning, night);
    assert_eq!(next_day, vec!["7MAD-fLz2wng0blVVLjt6Qjr".to_owned()]);
}

/// The day is the UTC one, whatever offset the clock gives the time in.
#[tokio::test]
async fn the_day_of_a_topic_is_the_utc_day() {
    let browser = browser_with_auth([3u8; 16]);
    let notice = [team_node_gone()];
    let utc = topics_at("2026-11-24T23:30:00Z", &browser, &notice).await;
    let tokyo = topics_at("2026-11-25T08:30:00+09:00", &browser, &notice).await;
    assert_eq!(utc, tokyo);
}
