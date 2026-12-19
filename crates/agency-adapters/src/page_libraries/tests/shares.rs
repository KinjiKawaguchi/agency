//! Each member's own share of the pins: the owner's reads pin at most `MOST_PINS` new addresses and each guest's at most
//! `MOST_GUEST_PINS`, counted against that member alone and kept in `pins.json` across a restart.
use super::*;

/// A store whose pins already hold, for each member, as many addresses of no file as its count, all counted against it,
/// none of them `REACT` or `STYLE`.
fn pinned_by<S: AsRef<str>>(root: &Path, host: &Arc<Host>, members: &[(S, usize)]) -> Libraries {
    let (libraries, _) = store(root, host);
    {
        let mut guard = lock(&libraries.kept);
        let kept = guard.get_or_insert_with(Kept::default);
        for (member, count) in members {
            let member = member.as_ref();
            for at in 0..*count {
                kept.pins
                    .insert(format!("pinned-{member}-{at}"), "0".repeat(64));
            }
            kept.counts.insert(member.to_owned(), *count);
        }
    }
    libraries
}

/// How many pins the store counts against `member`.
fn count_of(libraries: &Libraries, member: &str) -> usize {
    pins_of(lock(&libraries.kept).as_ref().unwrap(), member)
}

/// The owner's reads pin at most `MOST_PINS` new addresses: once they have, its read of a new one fetches nothing.
#[tokio::test]
async fn the_owner_pins_no_address_beyond_the_most_pins() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned_by(root.path(), &host, &[("alice", MOST_PINS)]);
    assert_eq!(
        libraries.serve("alice", REACT).await,
        Err(NotServed::Unavailable)
    );
    assert_eq!(host.fetches(), 0, "a read the bound refuses reaches no CDN");
}

/// A guest whose reads pinned its whole share pins nothing more, and is fetched nothing; another guest and the owner
/// still pin a new address each, so that the pins of one member's pages never stop another member's page.
#[tokio::test]
async fn a_guest_at_its_share_pins_nothing_more_and_another_member_still_pins() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned_by(root.path(), &host, &[(of("alice"), MOST_GUEST_PINS)]);
    assert_eq!(
        libraries
            .serve_named(&guest("alice"), REACT, |_| async { true })
            .await,
        Err(NotServed::Unavailable),
        "a guest pins nothing beyond its share"
    );
    assert_eq!(host.fetches(), 0, "nothing was fetched for that guest");
    assert_eq!(
        libraries
            .serve_named(&guest("bob"), REACT, |_| async { true })
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec()),
        "another guest pins a new address"
    );
    assert_eq!(
        libraries
            .serve("owner", STYLE)
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec()),
        "the owner pins a new address"
    );
    assert_eq!(count_of(&libraries, &of("alice")), MOST_GUEST_PINS);
    assert_eq!(count_of(&libraries, &of("bob")), 1);
    assert_eq!(count_of(&libraries, "owner"), 1);
}

/// The owner's share is the whole of `MOST_PINS`, and a guest's is less: the owner pins beyond a guest's share.
#[tokio::test]
async fn the_owner_pins_beyond_a_guests_share_and_below_the_most_pins() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned_by(root.path(), &host, &[("owner", MOST_PINS - 1)]);
    assert_eq!(
        libraries
            .serve("owner", REACT)
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec())
    );
    assert_eq!(count_of(&libraries, "owner"), MOST_PINS);
    const { assert!(MOST_GUEST_PINS < MOST_PINS) };
}

/// Below its share, a guest's read of a new address its page names is fetched and pinned, and counted against it.
#[tokio::test]
async fn a_guest_pins_a_new_address_while_its_reads_pinned_fewer_than_its_share() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned_by(root.path(), &host, &[(of("alice"), MOST_GUEST_PINS - 1)]);
    assert_eq!(
        libraries
            .serve_named(&guest("alice"), REACT, |_| async { true })
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec())
    );
    assert_eq!(count_of(&libraries, &of("alice")), MOST_GUEST_PINS);
}

/// The share bounds new pins only: an address already pinned, whose file was let go, is fetched again for a guest beyond
/// its share, served when the CDN gives the pinned bytes, and counted again against no one.
#[tokio::test]
async fn an_address_already_pinned_is_served_to_a_guest_beyond_its_share_and_counted_again_against_no_one(
) {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned_by(
        root.path(),
        &host,
        &[(of("alice"), MOST_GUEST_PINS), (of("bob"), 1)],
    );
    lock(&libraries.kept)
        .as_mut()
        .unwrap()
        .pins
        .insert(REACT.to_owned(), hex_digest(b"x"));
    assert_eq!(
        libraries
            .serve_named(&guest("alice"), REACT, |_| async { true })
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec())
    );
    assert_eq!(host.fetches(), 1);
    assert_eq!(count_of(&libraries, &of("alice")), MOST_GUEST_PINS);
    assert_eq!(count_of(&libraries, &of("bob")), 1);
}

/// The counts are in `pins.json`: a node started again counts each member's pins as before it stopped, so that a guest
/// at its share stays there and another guest still pins.
#[tokio::test]
async fn the_counts_of_each_members_pins_are_kept_across_a_restart() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    {
        let libraries = pinned_by(root.path(), &host, &[(of("alice"), MOST_GUEST_PINS - 1)]);
        libraries
            .serve_named(&guest("alice"), REACT, |_| async { true })
            .await
            .unwrap();
    }
    let (restarted, _) = store(root.path(), &host);
    assert_eq!(
        restarted
            .serve_named(&guest("alice"), STYLE, |_| async { true })
            .await,
        Err(NotServed::Unavailable),
        "the guest is still at its share"
    );
    assert_eq!(host.fetches(), 1, "nothing more was fetched for it");
    assert_eq!(
        restarted
            .serve_named(&guest("bob"), STYLE, |_| async { true })
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec())
    );
    let (again, _) = store(root.path(), &host);
    assert_eq!(
        again
            .serve_named(&guest("alice"), REACT, |_| async { true })
            .await,
        Ok(served(b"x".to_vec(), &LibraryUrl::parse(REACT).unwrap())),
        "the address it pinned is still served"
    );
    assert_eq!(count_of(&again, &of("alice")), MOST_GUEST_PINS);
    assert_eq!(count_of(&again, &of("bob")), 1);
    assert_eq!(
        lock(&again.kept).as_ref().unwrap().pins.len(),
        MOST_GUEST_PINS + 1
    );
}

/// A `pins.json` of the pins alone, as an earlier node wrote it, is read: its pins are served and count against no member.
#[tokio::test]
async fn a_pins_file_without_counts_is_read_as_pins_counted_against_no_one() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let digest = hex_digest(b"x");
    fs::create_dir_all(root.path().join(DIR)).unwrap();
    fs::write(
        root.path().join(DIR).join(PINS),
        serde_json::json!({ REACT: digest }).to_string(),
    )
    .unwrap();
    fs::write(root.path().join(DIR).join(&digest), b"x").unwrap();
    let (libraries, _) = store(root.path(), &host);
    assert_eq!(
        libraries
            .serve_named(&guest("alice"), REACT, |_| async { true })
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec())
    );
    assert_eq!(host.fetches(), 0);
    assert!(lock(&libraries.kept).as_ref().unwrap().counts.is_empty());
}

/// A pin that cannot be written is taken back with its count, so that a member is never counted a pin it does not have.
#[tokio::test]
async fn a_pin_that_cannot_be_written_is_not_counted() {
    use std::os::unix::fs::PermissionsExt;
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned_by(root.path(), &host, &[(of("alice"), 1)]);
    let dir = root.path().join(DIR);
    fs::create_dir_all(&dir).unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o500)).unwrap();
    let refused = libraries
        .serve_named(&guest("alice"), REACT, |_| async { true })
        .await;
    let first_refused = libraries
        .serve_named(&guest("carol"), STYLE, |_| async { true })
        .await;
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(refused, Err(NotServed::Unavailable));
    assert_eq!(first_refused, Err(NotServed::Unavailable));
    assert_eq!(count_of(&libraries, &of("alice")), 1);
    assert!(
        !lock(&libraries.kept)
            .as_ref()
            .unwrap()
            .counts
            .contains_key(&of("carol")),
        "a member whose only pin was taken back has no count"
    );
    assert!(!lock(&libraries.kept)
        .as_ref()
        .unwrap()
        .pins
        .contains_key(REACT));
    assert_eq!(
        libraries
            .serve_named(&guest("bob"), REACT, |_| async { true })
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec())
    );
    assert_eq!(count_of(&libraries, &of("bob")), 1);
}

/// A host that answers every address at once with bytes of its own.
struct EveryFile;

#[async_trait]
impl LibrarySource for EveryFile {
    async fn fetch(&self, url: &LibraryUrl) -> Fetched {
        Fetched::Bytes(url.as_str().as_bytes().to_vec())
    }
}

/// A guest has the node fetch the libraries its pages name, and a client gives a page at most `limits::LIBRARIES` of
/// them; the addresses one guest's pages name never take the room another guest's or the owner's pages need, however
/// many pages its view holds within their limits.
#[tokio::test]
async fn what_a_guests_pages_name_leaves_another_members_next_library_served() {
    let addresses: Vec<String> = (0..MOST_PINS)
        .map(|at| format!("https://unpkg.com/lib{at}@1.0.0/x.js"))
        .collect();
    // Pages within their limits, each naming as many libraries as its HTML holds.
    let mut pages: Vec<agency_proto::page::Page> = Vec::new();
    let mut html = String::new();
    for address in &addresses {
        if html.chars().count() + address.len() + 1 > limits::HTML {
            pages.push(agency_proto::page::Page {
                html: std::mem::take(&mut html),
                fallback: "libraries".into(),
            });
        }
        html.push_str(address);
        html.push(' ');
    }
    pages.push(agency_proto::page::Page {
        html,
        fallback: "libraries".into(),
    });
    for page in &pages {
        page.check_limits().unwrap();
    }
    let pages_bytes: usize = pages.iter().map(agency_proto::page::Page::bytes).sum();
    assert!(
        pages_bytes <= limits::PAGES_IN_VIEW_BYTES,
        "the pages fit one view: {pages_bytes} bytes"
    );
    let root = tempfile::tempdir().unwrap();
    let source: Arc<dyn LibrarySource> = Arc::new(EveryFile);
    let log: crate::Log = Box::new(|_| {});
    let start = Instant::now();
    let later = Arc::new(Mutex::new(Duration::ZERO));
    let read = later.clone();
    let libraries = Libraries::bounded(root.path(), source, log, limits::LIBRARY_CACHE_BYTES)
        .with_clock(Arc::new(move || start + *lock(&read)));
    let pages = Arc::new(pages);
    for (at, address) in addresses.iter().enumerate() {
        if at > 0 && at % limits::LIBRARY_READS_PER_MINUTE as usize == 0 {
            *lock(&later) += Duration::from_secs(60);
        }
        let named = pages.clone();
        // What `guest_reads::names_library` asks of the guest's view.
        let _ = libraries
            .serve_named(&guest("guest"), address, |library| async move {
                named.iter().any(|page| library.is_named_in(&page.html))
            })
            .await;
    }
    *lock(&later) += Duration::from_secs(60);
    assert_eq!(count_of(&libraries, &of("guest")), MOST_GUEST_PINS);
    assert_eq!(
        libraries
            .serve_named(&guest("another"), STYLE, |_| async { true })
            .await
            .map(|served| served.bytes),
        Ok(STYLE.as_bytes().to_vec()),
        "another guest's page is served a library no one has read yet"
    );
    assert_eq!(
        libraries
            .serve("owner", REACT)
            .await
            .map(|served| served.bytes),
        Ok(REACT.as_bytes().to_vec()),
        "the owner's page is served a library no one has read yet"
    );
}

/// Two reads of one guest that meet with one pin left of its share both find room before they fetch; the pin is decided
/// again with the fetched bytes, so that one of them is pinned and the other is refused.
#[tokio::test]
async fn two_reads_of_one_guest_that_meet_at_the_last_pin_of_its_share_pin_one_address() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned_by(root.path(), &host, &[(of("alice"), MOST_GUEST_PINS - 1)]);
    let alice = guest("alice");
    let (one, other) = tokio::join!(
        libraries.serve_named(&alice, REACT, |_| async { true }),
        libraries.serve_named(&alice, STYLE, |_| async { true }),
    );
    assert_eq!(host.fetches(), 2, "both reads found room before the fetch");
    let results = [
        one.map(|served| served.bytes),
        other.map(|served| served.bytes),
    ];
    assert!(
        results.contains(&Ok(b"x".to_vec())) && results.contains(&Err(NotServed::Unavailable)),
        "one read is pinned and the other is refused: {results:?}"
    );
    assert_eq!(count_of(&libraries, &of("alice")), MOST_GUEST_PINS);
}

/// Two guests' reads that meet, each with one pin left of its own share, both pin: neither's pin is the other's room.
#[tokio::test]
async fn two_guests_reads_that_meet_at_the_last_pin_of_each_share_both_pin() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned_by(
        root.path(),
        &host,
        &[
            (of("alice"), MOST_GUEST_PINS - 1),
            (of("bob"), MOST_GUEST_PINS - 1),
        ],
    );
    let (alice, bob) = (guest("alice"), guest("bob"));
    let (one, other) = tokio::join!(
        libraries.serve_named(&alice, REACT, |_| async { true }),
        libraries.serve_named(&bob, STYLE, |_| async { true }),
    );
    assert_eq!(one.map(|served| served.bytes), Ok(b"x".to_vec()));
    assert_eq!(other.map(|served| served.bytes), Ok(b"x".to_vec()));
    assert_eq!(count_of(&libraries, &of("alice")), MOST_GUEST_PINS);
    assert_eq!(count_of(&libraries, &of("bob")), MOST_GUEST_PINS);
}

/// Two orgs on one node may each have a member of the same id: a guest is counted by its org and member together, so
/// that the guest `alice` of one org at its share never stops the guest `alice` of the other from pinning, and their
/// reads of a minute are counted apart as well.
#[tokio::test]
async fn guests_of_two_orgs_with_one_member_id_have_a_share_each() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned_by(root.path(), &host, &[(of("alice"), MOST_GUEST_PINS)]);
    let other_org = GuestRef {
        org: agency_proto::Id::parse("globex").unwrap(),
        member: agency_proto::Id::parse("alice").unwrap(),
    };
    assert_eq!(
        libraries
            .serve_named(&guest("alice"), REACT, |_| async { true })
            .await,
        Err(NotServed::Unavailable),
        "acme's alice is at its share"
    );
    assert_eq!(
        libraries
            .serve_named(&other_org, REACT, |_| async { true })
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec()),
        "the other org's alice pins a new address"
    );
    assert_eq!(count_of(&libraries, "globex/alice"), 1);
    assert_eq!(count_of(&libraries, &of("alice")), MOST_GUEST_PINS);
    assert_eq!(
        count_of(&libraries, "alice"),
        0,
        "no count by the member alone"
    );
    for _ in 1..limits::LIBRARY_READS_PER_MINUTE {
        let _ = libraries
            .serve_named(&guest("alice"), STYLE, |_| async { false })
            .await;
    }
    assert_eq!(
        libraries
            .serve_named(&guest("alice"), STYLE, |_| async { false })
            .await,
        Err(NotServed::TooMany),
        "acme's alice is past its reads of the minute"
    );
    assert_eq!(
        libraries
            .serve_named(&other_org, STYLE, |_| async { false })
            .await,
        Err(NotServed::NotNamed),
        "the other org's alice is still within its own"
    );
}

/// Guests each at its share, `count` pins together, named `g0`, `g1`, … of `acme`.
fn guests_holding(count: usize) -> Vec<(String, usize)> {
    (0..count.div_ceil(MOST_GUEST_PINS))
        .map(|at| {
            let held = MOST_GUEST_PINS.min(count - at * MOST_GUEST_PINS);
            (of(&format!("g{at}")), held)
        })
        .collect()
}

/// Once the guests together pinned `MOST_PINS`, their total, a guest below its own share pins nothing more and is fetched
/// nothing, and the owner still pins: the guests' total never takes the owner's room.
#[tokio::test]
async fn guests_at_their_total_pin_nothing_more_and_the_owner_still_pins() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned_by(root.path(), &host, &guests_holding(MOST_PINS));
    assert_eq!(
        libraries
            .serve_named(&guest("bob"), REACT, |_| async { true })
            .await,
        Err(NotServed::Unavailable),
        "a guest below its share pins nothing beyond the guests' total"
    );
    assert_eq!(host.fetches(), 0, "a read the total refuses reaches no CDN");
    assert_eq!(
        libraries
            .serve("owner", STYLE)
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec()),
        "the owner pins beyond the guests' total"
    );
    assert_eq!(count_of(&libraries, &of("bob")), 0);
}

/// Below the guests' total, a guest below its share pins, whatever the other guests hold.
#[tokio::test]
async fn a_guest_pins_while_the_guests_together_are_below_their_total() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned_by(root.path(), &host, &guests_holding(MOST_GUESTS_PINS - 1));
    assert_eq!(
        libraries
            .serve_named(&guest("bob"), REACT, |_| async { true })
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec())
    );
    assert_eq!(count_of(&libraries, &of("bob")), 1);
}

/// The owner's pins are apart from the guests' total, and pins counted against no one (a file of an earlier node) are in
/// neither: with the owner at `MOST_PINS` and as many uncounted pins, a guest still pins.
#[tokio::test]
async fn the_owners_pins_and_uncounted_ones_are_not_in_the_guests_total() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned_by(root.path(), &host, &[("owner", MOST_PINS)]);
    {
        let mut guard = lock(&libraries.kept);
        let kept = guard.as_mut().unwrap();
        for at in 0..MOST_GUESTS_PINS {
            kept.pins.insert(format!("uncounted-{at}"), "0".repeat(64));
        }
    }
    assert_eq!(
        libraries
            .serve_named(&guest("bob"), REACT, |_| async { true })
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec())
    );
    assert_eq!(
        libraries.serve("owner", STYLE).await,
        Err(NotServed::Unavailable),
        "the owner is at its own bound"
    );
}

/// Two guests' reads that meet with one pin left of the guests' total both find room before they fetch; the total is
/// decided again with the fetched bytes, so that one of them is pinned and the other is refused.
#[tokio::test]
async fn two_guests_reads_that_meet_at_the_last_pin_of_the_guests_total_pin_one_address() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned_by(root.path(), &host, &guests_holding(MOST_GUESTS_PINS - 1));
    let (bob, carol) = (guest("bob"), guest("carol"));
    let (one, other) = tokio::join!(
        libraries.serve_named(&bob, REACT, |_| async { true }),
        libraries.serve_named(&carol, STYLE, |_| async { true }),
    );
    assert_eq!(host.fetches(), 2, "both reads found room before the fetch");
    let results = [
        one.map(|served| served.bytes),
        other.map(|served| served.bytes),
    ];
    assert!(
        results.contains(&Ok(b"x".to_vec())) && results.contains(&Err(NotServed::Unavailable)),
        "one read is pinned and the other is refused: {results:?}"
    );
    assert_eq!(
        count_of(&libraries, &of("bob")) + count_of(&libraries, &of("carol")),
        1
    );
}
