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

/// The Topic header of each notice as `browser`'s push service receives it.
async fn topics(browser: &Browser, notices: &[Notice]) -> Vec<String> {
    let (url, seen) = stand_in().await;
    let subscription = browser.subscription(&format!("{url}/status/201"));
    let sender = web_push();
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
