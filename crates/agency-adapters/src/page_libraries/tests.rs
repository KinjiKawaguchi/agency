use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};

const REACT: &str = "https://cdn.jsdelivr.net/npm/react@18.3.1/umd/react.production.min.js";
const STYLE: &str = "https://cdnjs.cloudflare.com/ajax/libs/normalize/8.0.1/normalize.min.css";

/// A host that answers what it is set to, counts its fetches, and holds each one for a moment, so that two reads of an
/// address can meet.
struct Host {
    answer: Mutex<Fetched>,
    fetches: AtomicUsize,
    asked: Mutex<Vec<String>>,
}

impl Host {
    fn answering(answer: Fetched) -> Arc<Self> {
        Arc::new(Self {
            answer: Mutex::new(answer),
            fetches: AtomicUsize::new(0),
            asked: Mutex::new(Vec::new()),
        })
    }

    fn set(&self, answer: Fetched) {
        *lock(&self.answer) = answer;
    }

    fn fetches(&self) -> usize {
        self.fetches.load(Ordering::SeqCst)
    }
}

#[async_trait]
impl LibrarySource for Host {
    async fn fetch(&self, url: &LibraryUrl) -> Fetched {
        self.fetches.fetch_add(1, Ordering::SeqCst);
        lock(&self.asked).push(url.as_str().to_owned());
        tokio::time::sleep(Duration::from_millis(20)).await;
        lock(&self.answer).clone()
    }
}

fn store(root: &Path, host: &Arc<Host>) -> (Libraries, Arc<Mutex<Vec<String>>>) {
    store_within(root, host, limits::LIBRARY_CACHE_BYTES)
}

fn store_within(
    root: &Path,
    host: &Arc<Host>,
    cache_bytes: u64,
) -> (Libraries, Arc<Mutex<Vec<String>>>) {
    let lines = Arc::new(Mutex::new(Vec::new()));
    let written = lines.clone();
    let log: crate::Log = Box::new(move |line| lock(&written).push(line.to_owned()));
    let source: Arc<dyn LibrarySource> = host.clone();
    (Libraries::bounded(root, source, log, cache_bytes), lines)
}

#[tokio::test]
async fn a_library_of_the_list_is_fetched_once_and_then_served_from_what_the_node_kept() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"window.React = {}".to_vec()));
    let (libraries, _) = store(root.path(), &host);
    let first = libraries.serve("alice", REACT).await.unwrap();
    assert_eq!(first.bytes, b"window.React = {}");
    assert_eq!(first.kind, LibraryKind::Script);
    host.set(Fetched::Unavailable);
    let again = libraries.serve("bob", REACT).await.unwrap();
    assert_eq!(again, first);
    assert_eq!(host.fetches(), 1, "the second read is the kept file");
    assert_eq!(
        *lock(&host.asked),
        [REACT],
        "the host is asked the address as given"
    );
    let digest = hex_digest(b"window.React = {}");
    assert_eq!(
        fs::read(root.path().join(DIR).join(&digest)).unwrap(),
        first.bytes
    );
    let pins = fs::read_to_string(root.path().join(DIR).join(PINS)).unwrap();
    assert!(pins.contains(&digest) && pins.contains(REACT));
    assert!(
        lock(&libraries.fetching).is_empty(),
        "the gate of one read is let go"
    );
}

#[tokio::test]
async fn a_node_started_again_serves_the_kept_file_without_a_fetch() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b".a{}".to_vec()));
    store(root.path(), &host)
        .0
        .serve("alice", STYLE)
        .await
        .unwrap();
    let (restarted, _) = store(root.path(), &host);
    assert_eq!(
        restarted.serve("alice", STYLE).await.unwrap().bytes,
        b".a{}"
    );
    assert_eq!(host.fetches(), 1);
}

#[tokio::test]
async fn an_address_off_the_list_is_refused_and_nothing_is_fetched() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let (libraries, _) = store(root.path(), &host);
    for address in [
        "https://esm.sh/react@18.3.1/x.js",
        "https://cdn.jsdelivr.net/gh/acme/app@1.0.0/app.js",
        "https://unpkg.com/react@latest/umd/react.js",
        "https://unpkg.com/react@18.3.1/umd/react.js?module",
        "https://unpkg.com/react@18.3.1/umd/../react.js",
        "http://127.0.0.1/react@18.3.1/x.js",
    ] {
        let refused = libraries.serve("alice", address).await.unwrap_err();
        assert!(matches!(refused, NotServed::NotListed(_)), "{address}");
        assert!(refused
            .sentence()
            .starts_with("the library is not on the list: "));
    }
    assert_eq!(host.fetches(), 0);
    assert!(!root.path().join(DIR).exists(), "nothing is written");
}

#[tokio::test]
async fn other_bytes_for_a_pinned_address_are_refused_and_said_in_the_log() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"first".to_vec()));
    // A bound of no bytes lets every file go once it is served, so the next read fetches again.
    let (libraries, lines) = store_within(root.path(), &host, 0);
    assert_eq!(
        libraries.serve("alice", REACT).await.unwrap().bytes,
        b"first"
    );
    host.set(Fetched::Bytes(b".style{}".to_vec()));
    libraries.serve("alice", STYLE).await.unwrap();
    host.set(Fetched::Bytes(b"second".to_vec()));
    let refused = libraries.serve("alice", REACT).await.unwrap_err();
    assert_eq!(refused, NotServed::Changed);
    let said = lock(&lines).clone();
    assert_eq!(said.len(), 1);
    assert!(said[0].contains(REACT) && !said[0].contains("second"));
    host.set(Fetched::Bytes(b"first".to_vec()));
    assert_eq!(
        libraries.serve("alice", REACT).await.unwrap().bytes,
        b"first"
    );
}

#[tokio::test]
async fn a_kept_file_that_was_changed_on_disk_is_not_served() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"kept".to_vec()));
    let (libraries, _) = store(root.path(), &host);
    libraries.serve("alice", REACT).await.unwrap();
    let file = root.path().join(DIR).join(hex_digest(b"kept"));
    fs::write(&file, b"changed").unwrap();
    host.set(Fetched::Bytes(b"kept".to_vec()));
    assert_eq!(
        libraries.serve("alice", REACT).await.unwrap().bytes,
        b"kept"
    );
    assert_eq!(host.fetches(), 2, "fetched again, and the pin held");
}

#[tokio::test]
async fn a_file_beyond_its_bound_is_refused_naming_the_bound() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(vec![b'a'; limits::LIBRARY_FILE_BYTES + 1]));
    let (libraries, _) = store(root.path(), &host);
    let refused = libraries.serve("alice", REACT).await.unwrap_err();
    assert_eq!(refused, NotServed::TooLarge);
    assert_eq!(
        refused.sentence(),
        "the library is larger than 4194304 bytes"
    );
    host.set(Fetched::TooLarge);
    let refused = libraries.serve("alice", STYLE).await.unwrap_err();
    assert_eq!(refused, NotServed::TooLarge);
    host.set(Fetched::Bytes(vec![b'a'; limits::LIBRARY_FILE_BYTES]));
    let at_the_bound = libraries.serve("alice", REACT).await.unwrap();
    assert_eq!(at_the_bound.bytes.len(), limits::LIBRARY_FILE_BYTES);
}

#[tokio::test]
async fn what_the_host_did_not_give_is_said_in_the_nodes_words() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::NotFound);
    let (libraries, _) = store(root.path(), &host);
    assert_eq!(
        libraries.serve("alice", REACT).await,
        Err(NotServed::NotFound)
    );
    host.set(Fetched::Unavailable);
    assert_eq!(
        libraries.serve("alice", REACT).await,
        Err(NotServed::Unavailable)
    );
    assert!(
        !root.path().join(DIR).join(PINS).exists(),
        "nothing is pinned"
    );
}

#[tokio::test]
async fn a_member_beyond_its_reads_a_minute_is_refused_naming_the_bound_and_another_is_not() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let start = Instant::now();
    let later = Arc::new(Mutex::new(Duration::ZERO));
    let read = later.clone();
    let (libraries, _) = store(root.path(), &host);
    let libraries = libraries.with_clock(Arc::new(move || start + *lock(&read)));
    for _ in 0..limits::LIBRARY_READS_PER_MINUTE {
        libraries.serve("alice", REACT).await.unwrap();
    }
    let refused = libraries.serve("alice", REACT).await.unwrap_err();
    assert_eq!(refused, NotServed::TooMany);
    assert_eq!(refused.sentence(), "more than 60 library reads in a minute");
    libraries.serve("bob", REACT).await.unwrap();
    *lock(&later) = Duration::from_secs(59);
    assert_eq!(
        libraries.serve("alice", REACT).await,
        Err(NotServed::TooMany)
    );
    *lock(&later) = Duration::from_secs(60);
    libraries.serve("alice", REACT).await.unwrap();
}

#[tokio::test]
async fn reads_of_one_address_at_once_make_one_fetch() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let (libraries, _) = store(root.path(), &host);
    let reads = (0..8).map(|at| {
        let libraries = &libraries;
        async move { libraries.serve(&format!("member-{at}"), REACT).await }
    });
    let served = futures_util::future::join_all(reads).await;
    assert!(served.iter().all(Result::is_ok));
    assert_eq!(host.fetches(), 1);
    assert!(
        lock(&libraries.fetching).is_empty(),
        "no gate is left behind"
    );
}

#[tokio::test]
async fn the_least_recently_served_files_go_first_beyond_the_bound_and_their_pins_stay() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(vec![b'a'; 10]));
    let (libraries, _) = store_within(root.path(), &host, 25);
    let addresses: Vec<String> = (0..3)
        .map(|at| format!("https://unpkg.com/lib{at}@1.0.0/x.js"))
        .collect();
    for (at, address) in addresses.iter().enumerate() {
        host.set(Fetched::Bytes(vec![b'a' + at as u8; 10]));
        libraries.serve("alice", address).await.unwrap();
    }
    // lib0 was served first and not since: it went when lib2 came.
    let fetched = host.fetches();
    libraries.serve("alice", &addresses[1]).await.unwrap();
    libraries.serve("alice", &addresses[2]).await.unwrap();
    assert_eq!(host.fetches(), fetched, "lib1 and lib2 are kept");
    host.set(Fetched::Bytes(vec![b'a'; 10]));
    libraries.serve("alice", &addresses[0]).await.unwrap();
    assert_eq!(host.fetches(), fetched + 1, "lib0 was fetched again");
    let guard = lock(&libraries.kept);
    let kept = guard.as_ref().unwrap();
    assert_eq!(kept.pins.len(), 3);
    assert!(kept.total <= 25);
}

fn address(at: usize) -> String {
    format!("https://unpkg.com/lib{at}@1.0.0/x.js")
}

/// The digests kept, with their sizes and when each was last served.
fn files_of(libraries: &Libraries) -> (HashMap<String, (u64, u64)>, u64) {
    let guard = lock(&libraries.kept);
    let kept = guard.as_ref().unwrap();
    (kept.files.clone(), kept.total)
}

#[tokio::test]
async fn a_file_read_again_is_served_later_than_one_kept_after_it_and_goes_after_it() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Unavailable);
    let (libraries, _) = store_within(root.path(), &host, 20);
    for at in 0..2 {
        host.set(Fetched::Bytes(vec![b'a' + at as u8; 10]));
        libraries.serve("alice", &address(at)).await.unwrap();
    }
    let (files, _) = files_of(&libraries);
    let used = |byte: u8| files[&hex_digest(&[byte; 10])].1;
    assert!(
        used(b'b') > used(b'a'),
        "the later kept is the later served"
    );
    libraries.serve("alice", &address(0)).await.unwrap();
    let (files, _) = files_of(&libraries);
    assert!(files[&hex_digest(&[b'a'; 10])].1 > files[&hex_digest(&[b'b'; 10])].1);
    host.set(Fetched::Bytes(vec![b'c'; 10]));
    libraries.serve("alice", &address(2)).await.unwrap();
    let (files, total) = files_of(&libraries);
    assert!(
        files.contains_key(&hex_digest(&[b'a'; 10])),
        "lib0 was read again and stays"
    );
    assert!(!files.contains_key(&hex_digest(&[b'b'; 10])), "lib1 goes");
    assert_eq!(total, 20);
}

#[tokio::test]
async fn files_that_fill_the_bound_exactly_are_all_kept_and_the_total_is_their_sizes() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Unavailable);
    let (libraries, _) = store_within(root.path(), &host, 30);
    for at in 0..3 {
        host.set(Fetched::Bytes(vec![b'a' + at as u8; 10]));
        libraries.serve("alice", &address(at)).await.unwrap();
    }
    let (files, total) = files_of(&libraries);
    assert_eq!((files.len(), total), (3, 30));
    host.set(Fetched::Bytes(vec![b'z'; 4]));
    libraries.serve("alice", &address(3)).await.unwrap();
    let (files, total) = files_of(&libraries);
    assert_eq!(
        (files.len(), total),
        (3, 24),
        "one 10-byte file went for the 4-byte one"
    );
    let (restarted, _) = store_within(root.path(), &host, 30);
    restarted.serve("alice", &address(3)).await.unwrap();
    assert_eq!(
        files_of(&restarted).1,
        24,
        "a restart counts the files it finds"
    );
}

#[tokio::test]
async fn the_reads_of_members_whose_minute_passed_are_forgotten_beyond_the_most_readers() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Unavailable);
    let start = Instant::now();
    let later = Arc::new(Mutex::new(Duration::ZERO));
    let read = later.clone();
    let (libraries, _) = store(root.path(), &host);
    let libraries = libraries.with_clock(Arc::new(move || start + *lock(&read)));
    // An address off the list counts the read and fetches nothing.
    let off = "https://esm.sh/x@1.0.0/x.js";
    for at in 0..MOST_READERS {
        let _ = libraries.serve(&format!("member-{at}"), off).await;
    }
    *lock(&later) = Duration::from_secs(60);
    let _ = libraries.serve("one-more", off).await;
    assert_eq!(
        lock(&libraries.reads).len(),
        MOST_READERS + 1,
        "not beyond the most yet"
    );
    let _ = libraries.serve("another", off).await;
    assert_eq!(
        lock(&libraries.reads).len(),
        2,
        "the members whose minute has passed, exactly a minute ago included, are forgotten"
    );
}

#[tokio::test]
async fn no_address_is_pinned_beyond_the_most_pins() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let (libraries, _) = store(root.path(), &host);
    {
        let mut guard = lock(&libraries.kept);
        let kept = guard.get_or_insert_with(Kept::default);
        for at in 0..MOST_PINS {
            kept.pins.insert(format!("pinned-{at}"), "0".repeat(64));
        }
    }
    assert_eq!(
        libraries.serve("alice", REACT).await,
        Err(NotServed::Unavailable)
    );
}

/// The CDNs over the built-in connection, toward a test's host: the path the host is asked is the address's, and an
/// answer that is not a file is not served.
#[tokio::test]
async fn the_cdn_is_asked_the_path_of_the_address_and_its_answer_is_read_within_the_bound() {
    use axum::http::{StatusCode, Uri};
    use axum::response::IntoResponse;
    use axum::Router;
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = asked.clone();
    let app = Router::new().fallback(move |uri: Uri| {
        let seen = seen.clone();
        async move {
            let path = uri.path().to_owned();
            lock(&seen).push(uri.to_string());
            match path.as_str() {
                p if p.ends_with("/big.js") => {
                    (StatusCode::OK, vec![b'a'; limits::LIBRARY_FILE_BYTES + 1]).into_response()
                }
                p if p.ends_with("/at.js") => {
                    (StatusCode::OK, vec![b'a'; limits::LIBRARY_FILE_BYTES]).into_response()
                }
                p if p.ends_with("/missing.js") => StatusCode::NOT_FOUND.into_response(),
                p if p.ends_with("/moved.js") => (
                    StatusCode::FOUND,
                    [(axum::http::header::LOCATION, "/elsewhere.js")],
                )
                    .into_response(),
                _ => (StatusCode::OK, "window.Lib = 1").into_response(),
            }
        }
    });
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    tokio::spawn(async move { axum::serve(listener, app).await });
    let cdn = Cdn::on_loopback_for_tests(crate::public_address::system_lookup(), port);
    let url = |file: &str| {
        LibraryUrl::parse(&format!(
            "https://cdn.jsdelivr.net/npm/@acme/lib@1.0.0-beta.1/dist/{file}"
        ))
        .unwrap()
    };
    assert_eq!(
        cdn.fetch(&url("lib.min.js")).await,
        Fetched::Bytes(b"window.Lib = 1".to_vec())
    );
    assert_eq!(
        lock(&asked)[0],
        "/npm/@acme/lib@1.0.0-beta.1/dist/lib.min.js",
        "the path as the address has it, byte for byte"
    );
    assert_eq!(cdn.fetch(&url("big.js")).await, Fetched::TooLarge);
    let at = cdn.fetch(&url("at.js")).await;
    assert_eq!(
        at,
        Fetched::Bytes(vec![b'a'; limits::LIBRARY_FILE_BYTES]),
        "a file of the bound, far beyond the plugins' 256 KiB, is read whole"
    );
    assert_eq!(cdn.fetch(&url("missing.js")).await, Fetched::NotFound);
    assert_eq!(cdn.fetch(&url("moved.js")).await, Fetched::Unavailable);
    assert_eq!(lock(&asked).len(), 5, "the redirect is not followed");
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(500))]

    /// Property: for any address the grammar takes, the url the node sends (its host's origin, with the path set from
    /// the segments, as `Https::get` sets it) is the address, byte for byte, so that what was checked is what is asked.
    #[test]
    fn the_url_the_node_sends_is_the_address_that_was_checked(
        name in "[a-z0-9][a-z0-9._-]{0,8}",
        scope in proptest::option::of("[a-z0-9][a-z0-9._-]{0,8}"),
        version in "(0|[1-9][0-9]{0,2})\\.(0|[1-9][0-9]{0,2})\\.(0|[1-9][0-9]{0,2})(-[0-9A-Za-z-]{0,3}[A-Za-z-][0-9A-Za-z-]{0,3})?",
        file in "([A-Za-z0-9_-][A-Za-z0-9._-]{0,6}/){0,3}[A-Za-z0-9_-][A-Za-z0-9._-]{0,6}\\.(js|mjs|css|woff2)",
        host in 0..3usize,
    ) {
        let package = match &scope {
            Some(scope) => format!("@{scope}/{name}"),
            None => name.clone(),
        };
        let address = match host {
            0 => format!("https://cdn.jsdelivr.net/npm/{package}@{version}/{file}"),
            1 => format!("https://unpkg.com/{package}@{version}/{file}"),
            _ => format!("https://cdnjs.cloudflare.com/ajax/libs/{name}/{version}/{file}"),
        };
        let url = LibraryUrl::parse(&address).expect("the grammar takes it");
        let origin = Origin::https(url.host().name()).expect("an origin");
        let mut sent = reqwest::Url::parse(&format!("https://{}/", origin.host())).unwrap();
        sent.path_segments_mut().unwrap().clear().extend(url.path_segments());
        proptest::prop_assert_eq!(sent.as_str(), address.as_str());
        proptest::prop_assert!(origin.holds(&sent));
    }
}

/// The addresses a guest names that no page of its own view names are refused before anything is fetched or kept,
/// however many it reads, and the owner's first read of a library no one has read yet is served.
#[tokio::test]
async fn a_guests_reads_of_addresses_no_page_names_fetch_and_pin_nothing_and_leave_the_owner_served(
) {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let start = Instant::now();
    let later = Arc::new(Mutex::new(Duration::ZERO));
    let read = later.clone();
    let (libraries, _) = store(root.path(), &host);
    let libraries = libraries.with_clock(Arc::new(move || start + *lock(&read)));
    for at in 0..MOST_PINS {
        if at > 0 && at % limits::LIBRARY_READS_PER_MINUTE as usize == 0 {
            *lock(&later) += Duration::from_secs(60);
        }
        let refused = libraries
            .serve_named("guest", &address(at), |_| async { false })
            .await;
        assert_eq!(refused, Err(NotServed::NotNamed), "address {at}");
    }
    assert_eq!(host.fetches(), 0, "nothing was fetched for a guest");
    assert!(lock(&libraries.kept).is_none(), "nothing was pinned");
    assert_eq!(
        libraries
            .serve("alice", REACT)
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec()),
        "the owner is served a library no one has read yet"
    );
}

/// The control: a library a page of the guest's view names is fetched and pinned as any other, and is asked about once the
/// address is on the list and the guest is within its reads.
#[tokio::test]
async fn a_library_a_guests_page_names_is_served_and_pinned_and_the_question_is_not_asked_of_a_bad_address(
) {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let (libraries, _) = store(root.path(), &host);
    let asked = Arc::new(AtomicUsize::new(0));
    let counted = asked.clone();
    let served = libraries
        .serve_named("guest", REACT, |library| async move {
            counted.fetch_add(1, Ordering::SeqCst);
            library.as_str() == REACT
        })
        .await;
    assert_eq!(served.map(|served| served.bytes), Ok(b"x".to_vec()));
    assert_eq!(host.fetches(), 1);
    assert_eq!(lock(&libraries.kept).as_ref().unwrap().pins.len(), 1);
    let counted = asked.clone();
    let off_the_list = libraries
        .serve_named(
            "guest",
            "https://esm.sh/react@18.3.1/x.js",
            |_| async move {
                counted.fetch_add(1, Ordering::SeqCst);
                true
            },
        )
        .await;
    assert!(matches!(off_the_list, Err(NotServed::NotListed(_))));
    assert_eq!(
        asked.load(Ordering::SeqCst),
        1,
        "no page is looked through for an address off the list"
    );
}

/// A store whose pins already hold `count` addresses of no file, none of them `REACT` or `STYLE`.
fn pinned(root: &Path, host: &Arc<Host>, count: usize) -> Libraries {
    let (libraries, _) = store(root, host);
    {
        let mut guard = lock(&libraries.kept);
        let kept = guard.get_or_insert_with(Kept::default);
        for at in 0..count {
            kept.pins.insert(format!("pinned-{at}"), "0".repeat(64));
        }
    }
    libraries
}

/// Guests' reads pin at most `MOST_GUEST_PINS` addresses together: once they are pinned, a guest's read of a new address
/// its page names fetches and pins nothing, and the owner's read of a new address is still fetched and pinned, so that
/// what guests' pages name never takes the room the owner's pages need.
#[tokio::test]
async fn guests_pin_at_most_their_share_and_the_owner_still_pins_beyond_it() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned(root.path(), &host, MOST_GUEST_PINS);
    assert_eq!(
        libraries
            .serve_named("guest", REACT, |_| async { true })
            .await,
        Err(NotServed::Unavailable),
        "a guest pins nothing beyond the guests' share"
    );
    assert_eq!(host.fetches(), 0, "nothing was fetched for that guest");
    assert_eq!(
        libraries
            .serve("owner", STYLE)
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec()),
        "the owner's read pins a new address beyond the guests' share"
    );
    assert_eq!(
        lock(&libraries.kept).as_ref().unwrap().pins.len(),
        MOST_GUEST_PINS + 1
    );
}

/// Below the guests' share, a guest's read of a new address its page names is fetched and pinned as before.
#[tokio::test]
async fn a_guest_pins_a_new_address_while_the_pins_are_below_the_guests_share() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned(root.path(), &host, MOST_GUEST_PINS - 1);
    assert_eq!(
        libraries
            .serve_named("guest", REACT, |_| async { true })
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec())
    );
    assert_eq!(
        lock(&libraries.kept).as_ref().unwrap().pins.len(),
        MOST_GUEST_PINS
    );
}

/// The share bounds new pins only: an address already pinned, whose file was let go, is fetched again for a guest beyond
/// the share and served when the CDN gives the pinned bytes.
#[tokio::test]
async fn an_address_already_pinned_is_served_to_a_guest_beyond_the_guests_share() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned(root.path(), &host, MOST_GUEST_PINS);
    lock(&libraries.kept)
        .as_mut()
        .unwrap()
        .pins
        .insert(REACT.to_owned(), hex_digest(b"x"));
    assert_eq!(
        libraries
            .serve_named("guest", REACT, |_| async { true })
            .await
            .map(|served| served.bytes),
        Ok(b"x".to_vec())
    );
    assert_eq!(host.fetches(), 1);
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
/// them; the addresses one guest's pages name never take the room the owner's pages need, however many pages its view
/// holds within their limits.
#[tokio::test]
async fn what_a_guests_pages_name_leaves_the_owners_next_library_served() {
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
            .serve_named("guest", address, |library| async move {
                named.iter().any(|page| library.is_named_in(&page.html))
            })
            .await;
    }
    *lock(&later) += Duration::from_secs(60);
    assert_eq!(
        libraries
            .serve("owner", REACT)
            .await
            .map(|served| served.bytes),
        Ok(REACT.as_bytes().to_vec()),
        "the owner's page is served a library no one has read yet"
    );
}

/// Two guests' reads of new addresses that meet with one pin left below the guests' share both find room before they
/// fetch; the pin is decided again with the fetched bytes, so that one of them is pinned and the other is refused.
#[tokio::test]
async fn two_guests_reads_that_meet_at_the_last_pin_of_the_share_pin_one_address() {
    let root = tempfile::tempdir().unwrap();
    let host = Host::answering(Fetched::Bytes(b"x".to_vec()));
    let libraries = pinned(root.path(), &host, MOST_GUEST_PINS - 1);
    let (one, other) = tokio::join!(
        libraries.serve_named("alice", REACT, |_| async { true }),
        libraries.serve_named("bob", STYLE, |_| async { true }),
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
        lock(&libraries.kept).as_ref().unwrap().pins.len(),
        MOST_GUEST_PINS
    );
}
