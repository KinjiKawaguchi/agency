//! The sign-in's own values and its loopback listener (protocol, "App sign-in", `via=loopback`).
use desktop_client::signin::{Cancel, Loopback, SignInError, SignInStart, challenge_of};
use proptest::prelude::*;
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    thread,
    time::{Duration, Instant},
};
use url::Url;

const PAGE: &str = "You can close this page.";

/// Sends one request to the listener and gives the answer's status line.
fn send(address: SocketAddr, request: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    answer.lines().next().unwrap_or_default().to_owned()
}

fn get(target: &str) -> String {
    format!("GET {target} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n")
}

/// The state text of a secret, read from the handoff, where the protocol puts it.
fn state_of(start: &SignInStart) -> String {
    let handoff = start.handoff(&Url::parse("https://node.example.com").unwrap(), 5000);
    handoff
        .query_pairs()
        .find(|(key, _)| key == "state")
        .unwrap()
        .1
        .into_owned()
}

const CODE: &str = "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";

/// The value is Python's `hashlib.sha256` and `base64.urlsafe_b64encode` of the verifier, unpadded: an
/// implementation apart from the app's.
#[test]
fn the_challenge_is_the_unpadded_base64url_sha_256_of_the_verifier() {
    assert_eq!(
        challenge_of("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQ"),
        "RqIZl4LIgn8KxW9QO-nTnv7pf0CnNrksx9fF-CXP2FE"
    );
}

#[test]
fn the_handoff_asks_exactly_the_protocols_four_parameters_and_never_the_verifier() {
    let start = SignInStart::new().unwrap();
    let handoff = start.handoff(
        &Url::parse("https://node.example.com/elsewhere?x=1#y").unwrap(),
        49152,
    );
    let pairs: Vec<(String, String)> = handoff.query_pairs().into_owned().collect();
    let names: Vec<&str> = pairs.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["state", "challenge", "via", "port"]);
    assert_eq!(handoff.path(), "/app/handoff");
    assert_eq!(handoff.fragment(), None);
    assert_eq!(&pairs[2].1, "loopback");
    assert_eq!(&pairs[3].1, "49152");
    assert_eq!(pairs[0].1.len(), 43);
    assert_eq!(
        pairs[1].1,
        start.challenge(),
        "the challenge, never the verifier"
    );
    let other = SignInStart::new().unwrap();
    assert_ne!(
        state_of(&start),
        state_of(&other),
        "each sign-in has its own state"
    );
    let debug = format!("{:?} {:?}", start.state, start.verifier);
    assert!(
        !debug.contains(&state_of(&start)),
        "a secret is never shown"
    );
}

#[test]
fn the_listener_is_bound_to_127_0_0_1_only() {
    let address = Loopback::bind().unwrap().local_addr().unwrap();
    assert_eq!(address.ip(), Ipv4Addr::LOCALHOST);
    assert_ne!(address.port(), 0);
}

#[test]
fn only_this_sign_ins_callback_ends_the_wait_and_the_port_closes_after_it() {
    let start = SignInStart::new().unwrap();
    let state = state_of(&start);
    let listener = Loopback::bind().unwrap();
    let address = listener.local_addr().unwrap();
    let browser = thread::spawn(move || {
        let other = SignInStart::new().unwrap();
        let wrong = get(&format!("/callback?code={CODE}&state={}", state_of(&other)));
        assert!(
            send(address, &wrong).contains("404"),
            "a wrong state is answered"
        );
        assert!(
            send(address, &get("/")).contains("404"),
            "another path is answered"
        );
        let elsewhere = get(&format!("/elsewhere?code={CODE}&state={state}"));
        assert!(send(address, &elsewhere).contains("404"), "only /callback");
        let short = get(&format!("/callback?code={}&state={state}", &CODE[1..]));
        assert!(
            send(address, &short).contains("404"),
            "only a 43-character code"
        );
        let posted = format!("POST /callback?code={CODE}&state={state} HTTP/1.1\r\n\r\n");
        assert!(send(address, &posted).contains("404"), "only GET");
        let right = get(&format!("/callback?code={CODE}&state={state}"));
        assert!(send(address, &right).contains("200"));
    });
    let code = listener
        .wait(
            &start.state,
            Duration::from_secs(10),
            PAGE,
            &Cancel::default(),
        )
        .unwrap();
    browser.join().unwrap();
    assert!(!format!("{code:?}").contains(CODE), "a code is never shown");
    assert!(
        TcpStream::connect(address).is_err(),
        "the listener is closed once the callback came"
    );
}

/// A browser may open its connection before it sends anything (a preconnect), so the listener waits for the
/// request on an accepted connection rather than reading only what has already arrived.
#[test]
fn a_callback_sent_a_moment_after_the_connection_is_still_read() {
    let start = SignInStart::new().unwrap();
    let state = state_of(&start);
    let listener = Loopback::bind().unwrap();
    let address = listener.local_addr().unwrap();
    let browser = thread::spawn(move || {
        let mut stream = TcpStream::connect(address).unwrap();
        thread::sleep(Duration::from_millis(300));
        let request = get(&format!("/callback?code={CODE}&state={state}"));
        let _ = stream.write_all(request.as_bytes());
        let mut answer = String::new();
        let _ = stream.read_to_string(&mut answer);
        answer.lines().next().unwrap_or_default().to_owned()
    });
    let code = listener.wait(
        &start.state,
        Duration::from_secs(3),
        PAGE,
        &Cancel::default(),
    );
    let answer = browser.join().unwrap();
    assert!(code.is_ok(), "{code:?}");
    assert!(answer.contains("200"), "{answer}");
}

#[test]
fn with_no_callback_the_wait_ends_in_time_and_the_port_closes() {
    let start = SignInStart::new().unwrap();
    let listener = Loopback::bind().unwrap();
    let address = listener.local_addr().unwrap();
    let began = Instant::now();
    let ended = listener.wait(
        &start.state,
        Duration::from_millis(200),
        PAGE,
        &Cancel::default(),
    );
    assert_eq!(ended.unwrap_err(), SignInError::TimedOut);
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "the wait is bounded"
    );
    assert!(TcpStream::connect(address).is_err(), "no port stays open");
}

#[test]
fn no_error_says_a_secret() {
    for error in [
        SignInError::Random,
        SignInError::Listener,
        SignInError::TimedOut,
    ] {
        let shown = format!("{error} {error:?}");
        assert!(
            !shown.contains("127.0.0.1") && !shown.contains("port"),
            "{shown}"
        );
    }
}

/// Requests that are not this sign-in's callback: any other path, query or method, or a state of its own (a fresh
/// 256-bit state is never generated by chance).
fn not_the_callback() -> impl Strategy<Value = String> {
    let code = "[A-Za-z0-9_-]{43}";
    prop_oneof![
        "/[a-z/]{0,12}".prop_map(|path| get(&path)),
        (code, code).prop_map(|(code, state)| get(&format!("/callback?code={code}&state={state}"))),
        code.prop_map(|code| get(&format!("/callback?state=x&code={code}"))),
        code.prop_map(|code| format!("POST /callback?code={code} HTTP/1.1\r\n\r\n")),
        "[ -~]{0,40}".prop_map(|query| get(&format!("/callback?{query}"))),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]
    #[test]
    fn no_request_but_the_callback_ends_the_sign_in(
        requests in proptest::collection::vec(not_the_callback(), 1..4)
    ) {
        let start = SignInStart::new().unwrap();
        let state = state_of(&start);
        let listener = Loopback::bind().unwrap();
        let address = listener.local_addr().unwrap();
        let browser = thread::spawn(move || {
            let answers: Vec<String> = requests.iter().map(|request| send(address, request)).collect();
            (answers, send(address, &get(&format!("/callback?code={CODE}&state={state}"))))
        });
        let code = listener.wait(&start.state, Duration::from_secs(10), PAGE, &Cancel::default());
        let (answers, last) = browser.join().unwrap();
        prop_assert!(answers.iter().all(|answer| answer.contains("404")), "{answers:?}");
        prop_assert!(last.contains("200"), "the right callback ends it, after the others");
        prop_assert!(code.is_ok());
    }
}

#[test]
fn a_cancel_ends_the_wait_at_once_and_closes_the_port() {
    let start = SignInStart::new().unwrap();
    let listener = Loopback::bind().unwrap();
    let address = listener.local_addr().unwrap();
    let cancel = Cancel::default();
    let asker = cancel.clone();
    let person = thread::spawn(move || {
        thread::sleep(Duration::from_millis(150));
        asker.cancel();
    });
    let began = Instant::now();
    let ended = listener.wait(&start.state, Duration::from_secs(5), PAGE, &cancel);
    person.join().unwrap();
    assert_eq!(ended.unwrap_err(), SignInError::Cancelled);
    assert!(
        began.elapsed() < Duration::from_secs(2),
        "the wait does not run out its time"
    );
    assert!(TcpStream::connect(address).is_err(), "no port stays open");
}

#[test]
fn a_callback_that_waits_in_the_queue_when_the_sign_in_was_cancelled_is_not_taken() {
    let start = SignInStart::new().unwrap();
    let listener = Loopback::bind().unwrap();
    let port = listener.local_addr().unwrap().port();
    let state = state_of(&start);
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .write_all(get(&format!("/callback?code={CODE}&state={state}")).as_bytes())
        .unwrap();
    let cancel = Cancel::default();
    cancel.cancel();
    let ended = listener.wait(&start.state, Duration::from_secs(5), PAGE, &cancel);
    assert_eq!(ended.unwrap_err(), SignInError::Cancelled);
}

#[test]
fn a_cancel_of_one_sign_in_does_not_end_another() {
    let start = SignInStart::new().unwrap();
    let listener = Loopback::bind().unwrap();
    let other = Cancel::default();
    other.cancel();
    let ended = listener.wait(
        &start.state,
        Duration::from_millis(200),
        PAGE,
        &Cancel::default(),
    );
    assert_eq!(ended.unwrap_err(), SignInError::TimedOut);
}
