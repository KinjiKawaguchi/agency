use super::*;
use agency_proto::org::{OrgDefinition, Root};
use agency_proto::{AccountKey, Id, Kind, Signed};
use std::collections::BTreeMap;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

/// Versions 1 to 5 of acme: none has a recovery key in 1, key A comes in at 2, the label changes at 3, key B comes
/// in at 4, and the label changes again at 5. Version `n` is signed at `2026-11-0nT00:00:00Z`.
fn chain() -> BTreeMap<u64, SignedOrg> {
    let root_key = AccountKey::from_seed([1; 32]);
    let (a, b) = (
        AccountKey::from_seed([2; 32]).public(),
        AccountKey::from_seed([3; 32]).public(),
    );
    let sign = |body: OrgDefinition| Signed::sign(Kind::Org, body, id("alice"), &root_key).unwrap();
    let at = |n: u64| format!("2026-11-0{n}T00:00:00Z");
    let root = Root::new(id("alice"), root_key.public());
    let mut kept = BTreeMap::new();
    let mut doc = sign(OrgDefinition::new(id("acme"), "Acme".into(), root, at(1)));
    kept.insert(1, doc.clone());
    for n in 2..=5 {
        let mut body = OrgDefinition::successor_of(&doc, at(n));
        match n {
            2 => body.root = body.root.clone().with_recovery(a.clone()),
            4 => body.root = body.root.clone().with_recovery(b.clone()),
            _ => body.label = format!("Acme {n}"),
        }
        doc = sign(body);
        kept.insert(n, doc.clone());
    }
    kept
}

/// What `work` answers, run on a thread of its own and waited for at most five seconds: a search whose middle never
/// moves fails the test that runs it instead of hanging it, and every test of the run with it (its thread is left behind).
fn within_five_seconds<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
    let (sender, answer) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = sender.send(work());
    });
    answer
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("every search ends within five seconds")
}

/// The state of version `latest`, with this node keeping the versions from `first_kept` on.
fn state_from(kept: &BTreeMap<u64, SignedOrg>, latest: u64, first_kept: u64) -> RecoveryKeyState {
    let kept = kept.clone();
    within_five_seconds(move || {
        state_of(&kept[&latest], |version| {
            Ok((first_kept..=latest)
                .contains(&version)
                .then(|| kept[&version].clone()))
        })
        .unwrap()
    })
}

#[test]
fn the_key_is_said_with_the_time_of_the_version_that_set_the_current_one() {
    let kept = chain();
    assert_eq!(
        state_from(&kept, 5, 1),
        RecoveryKeyState {
            is_set: true,
            made_at: Some("2026-11-04T00:00:00Z".into())
        }
    );
    assert_eq!(
        state_from(&kept, 3, 1).made_at.as_deref(),
        Some("2026-11-02T00:00:00Z"),
        "key A, which version 2 set"
    );
    assert_eq!(
        state_from(&kept, 1, 1),
        RecoveryKeyState {
            is_set: false,
            made_at: None
        }
    );
}

#[test]
fn a_node_that_keeps_no_version_from_before_the_key_says_it_is_set_and_not_when() {
    let kept = chain();
    assert_eq!(
        state_from(&kept, 5, 3).made_at.as_deref(),
        Some("2026-11-04T00:00:00Z"),
        "it keeps version 3, before key B came in at 4"
    );
    assert_eq!(
        state_from(&kept, 5, 4),
        RecoveryKeyState {
            is_set: true,
            made_at: None
        },
        "it keeps nothing before 4, so it cannot tell that 4 set the key"
    );
    assert_eq!(state_from(&kept, 5, 5).made_at, None);
}

/// An org made with its recovery key: version 1 has it, and the label changes at 2 and 3.
fn chain_with_a_key_from_the_start() -> BTreeMap<u64, SignedOrg> {
    let root_key = AccountKey::from_seed([1; 32]);
    let key = AccountKey::from_seed([2; 32]).public();
    let sign = |body: OrgDefinition| Signed::sign(Kind::Org, body, id("alice"), &root_key).unwrap();
    let at = |n: u64| format!("2026-11-0{n}T00:00:00Z");
    let root = Root::new(id("alice"), root_key.public()).with_recovery(key);
    let mut kept = BTreeMap::new();
    let mut doc = sign(OrgDefinition::new(id("acme"), "Acme".into(), root, at(1)));
    kept.insert(1, doc.clone());
    for n in 2..=3 {
        let mut body = OrgDefinition::successor_of(&doc, at(n));
        body.label = format!("Acme {n}");
        doc = sign(body);
        kept.insert(n, doc.clone());
    }
    kept
}

#[test]
fn a_key_that_the_first_version_has_is_dated_by_it_when_this_node_keeps_that_version() {
    let kept = chain_with_a_key_from_the_start();
    assert_eq!(
        state_from(&kept, 3, 1),
        RecoveryKeyState {
            is_set: true,
            made_at: Some("2026-11-01T00:00:00Z".into())
        }
    );
    assert_eq!(
        state_from(&kept, 3, 2).made_at,
        None,
        "a node that keeps from 2 cannot tell that 2 did not set it"
    );
}

#[test]
fn a_version_that_cannot_be_read_is_an_error_whichever_search_reads_it() {
    let kept = chain();
    for unreadable in 1..=4 {
        let kept = kept.clone();
        let state = within_five_seconds(move || {
            state_of(&kept[&5], |version| {
                if version == unreadable {
                    Err(crate::Error::internal(
                        "000000.json of this node could not be read",
                    ))
                } else {
                    Ok(Some(kept[&version].clone()))
                }
            })
        });
        assert!(state.is_err(), "version {unreadable}: {state:?}");
    }
}

#[test]
fn the_search_finds_the_first_version_that_holds_in_every_range_and_ends() {
    let wrong = within_five_seconds(|| {
        let mut wrong = Vec::new();
        for low in 1..=9_u64 {
            for high in low..=low + 9 {
                for from in low..=high {
                    let answer = first(low, high, |version| Ok(version >= from)).unwrap();
                    if answer != from {
                        wrong.push((low, high, from, answer));
                    }
                }
            }
        }
        wrong
    });
    assert_eq!(wrong, Vec::new(), "(low, high, first that holds, found)");
}
