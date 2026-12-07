use super::{super::fake::Fake, *};
use desktop_client::signin::{CredentialStore, TokenKey, TokenStore};
use desktop_client::{NodeOrigin, Token};
use gpui::TestAppContext;
use std::{
    sync::{Arc, Mutex},
    thread,
};

/// Runs `work` on a thread of its own, as the sign-in does, while the test serves the main thread's side.
fn from_a_thread<T: Send + 'static>(
    cx: &mut TestAppContext,
    work: impl FnOnce() -> T + Send + 'static,
) -> T {
    let result = Arc::new(Mutex::new(None));
    let slot = result.clone();
    let worker = thread::spawn(move || *slot.lock().unwrap() = Some(work()));
    while !worker.is_finished() {
        cx.run_until_parked();
        thread::yield_now();
    }
    worker.join().unwrap();
    result.lock().unwrap().take().unwrap()
}

fn key(account: &str) -> TokenKey {
    TokenKey::new(
        &NodeOrigin::new("https://home.example.com").unwrap(),
        account,
    )
    .unwrap()
}

#[gpui::test]
fn the_token_store_works_over_the_bridge_from_another_thread(cx: &mut TestAppContext) {
    let platform = Fake::default();
    let kept = platform.kept.clone();
    let bridge = cx.update(|cx| Bridge::serve(platform, cx));
    let outcome = from_a_thread(cx, move || {
        let store = CredentialStore::with_sandbox(bridge, false);
        store.check().unwrap();
        let alice = key("alice");
        store
            .save(&alice, &Token::new(&"t".repeat(43)).unwrap())
            .unwrap();
        let found = store.account_of(alice_origin()).unwrap();
        let loaded = store
            .load(&alice)
            .unwrap()
            .map(|token| token.expose().to_owned());
        store.discard(&alice).unwrap();
        (found, loaded, store.account_of(alice_origin()).unwrap())
    });
    assert_eq!(outcome.0.as_deref(), Some("alice"));
    assert_eq!(outcome.1, Some("t".repeat(43)));
    assert_eq!(outcome.2, None, "forgotten with the token");
    assert!(
        kept.borrow().is_empty(),
        "nothing stays in the platform's store"
    );
}

fn alice_origin() -> &'static NodeOrigin {
    use std::sync::OnceLock;
    static ORIGIN: OnceLock<NodeOrigin> = OnceLock::new();
    ORIGIN.get_or_init(|| NodeOrigin::new("https://home.example.com").unwrap())
}

#[gpui::test]
fn a_platform_that_fails_is_a_failure_and_never_carries_its_reason(cx: &mut TestAppContext) {
    let platform = Fake::default();
    *platform.is_failing.borrow_mut() = true;
    let bridge = cx.update(|cx| Bridge::serve(platform, cx));
    let outcome = from_a_thread(cx, move || {
        (bridge.read("any"), bridge.write("any", "user", b"secret"))
    });
    assert_eq!(outcome.0, Err(CredentialsError));
    assert_eq!(outcome.1, Err(CredentialsError));
    assert!(!format!("{outcome:?}").contains("the store failed"));
}

#[gpui::test]
fn the_browser_is_opened_with_the_address_given_and_no_other(cx: &mut TestAppContext) {
    let platform = Fake::default();
    let opened = platform.opened.clone();
    let bridge = cx.update(|cx| Bridge::serve(platform, cx));
    let url = Url::parse("https://home.example.com/app/handoff?state=s&port=5000").unwrap();
    let outcome = from_a_thread(cx, move || bridge.open(&url));
    assert_eq!(outcome, Ok(()));
    assert_eq!(
        *opened.borrow(),
        ["https://home.example.com/app/handoff?state=s&port=5000"]
    );
}

#[gpui::test]
fn without_an_app_a_call_fails_at_once_and_does_not_wait(cx: &mut TestAppContext) {
    let (calls, incoming) = mpsc::unbounded::<Call>();
    drop(incoming);
    let bridge = Bridge {
        calls,
        answer_within: ANSWER_WITHIN,
    };
    let began = std::time::Instant::now();
    let outcome = from_a_thread(cx, move || {
        (
            bridge.read("any"),
            bridge.open(&Url::parse("https://a.example").unwrap()),
        )
    });
    assert_eq!(outcome.0, Err(CredentialsError));
    assert_eq!(outcome.1, Err(SignInError::Browser));
    assert!(began.elapsed() < Duration::from_secs(5));
}
