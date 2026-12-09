//! The in-process runner of the plugins built into the node: the answer is read as a command's is, a key that is not
//! given means no call, a panic is `failed`, a call that outlives its time is cancelled and its place comes back only
//! when its task has ended, and what a call logs holds no value.
use super::*;
use agency_core::config::PluginKeyConfig;
use agency_core::plugins::built_in::BuiltIns;
use agency_core::ports::{BuiltInPlugin, PluginFailure};
use agency_proto::plugin::{BadAnswer, Description, ReadRequest};
use agency_proto::{Id, Timestamp};
use async_trait::async_trait;
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

const KEY_ENV: &str = "FAKE_PLUGIN_KEY";
const KEY: &str = "tok3n-value-123";

/// What a fake plugin does when it is read.
#[derive(Clone)]
enum Does {
    Answers(Vec<u8>),
    Panics,
    /// Waits for ever, noting when it is dropped.
    Hangs,
    /// Answers after `ms`, noting how many calls are inside at once.
    Takes(u64),
}

struct Fake {
    does: Does,
    inside: AtomicUsize,
    most_inside: AtomicUsize,
    calls: AtomicUsize,
    was_dropped: Arc<AtomicBool>,
    describes: Description,
}

struct Marks(Arc<AtomicBool>);

impl Drop for Marks {
    fn drop(&mut self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

impl Fake {
    fn new(does: Does) -> Arc<Self> {
        Arc::new(Self {
            does,
            inside: AtomicUsize::new(0),
            most_inside: AtomicUsize::new(0),
            calls: AtomicUsize::new(0),
            was_dropped: Arc::new(AtomicBool::new(false)),
            describes: serde_json::from_value(json!({
                "plugins": ["agency-plugin/1"], "version": "1", "settings": [], "rules": []
            }))
            .unwrap(),
        })
    }
}

#[async_trait]
impl BuiltInPlugin for Fake {
    fn id(&self) -> Id {
        id("agency-fake")
    }
    fn label(&self) -> &str {
        "Fake"
    }
    fn reads(&self) -> &str {
        "Nothing"
    }
    fn key_count(&self) -> usize {
        1
    }
    fn describe(&self) -> Description {
        self.describes.clone()
    }
    async fn read(
        &self,
        _: &ReadRequest,
        keys: &[agency_core::ports::BuiltInKey],
    ) -> Result<Vec<u8>, PluginFailure> {
        assert_eq!(keys[0].expose(), KEY);
        self.calls.fetch_add(1, Ordering::SeqCst);
        match &self.does {
            Does::Answers(bytes) => Ok(bytes.clone()),
            Does::Panics => panic!("a plugin that panics, with the {KEY} in its message"),
            Does::Hangs => {
                let _marks = Marks(Arc::clone(&self.was_dropped));
                std::future::pending::<()>().await;
                unreachable!()
            }
            Does::Takes(ms) => {
                let now = self.inside.fetch_add(1, Ordering::SeqCst) + 1;
                self.most_inside.fetch_max(now, Ordering::SeqCst);
                tokio::time::sleep(Duration::from_millis(*ms)).await;
                self.inside.fetch_sub(1, Ordering::SeqCst);
                Ok(br#"{"parts":[],"measures":[]}"#.to_vec())
            }
        }
    }
}

fn entry() -> PluginConfig {
    PluginConfig::built_in(id("agency-fake"))
        .with_keys(vec![PluginKeyConfig::new("Token", KEY_ENV)])
}

fn request() -> ReadRequest {
    ReadRequest::new(
        id("acme"),
        id("app"),
        Default::default(),
        Timestamp::parse("2026-12-07T12:00:00Z").unwrap(),
    )
}

type Logged = Arc<std::sync::Mutex<Vec<String>>>;

fn runner(fake: &Arc<Fake>, key: Option<&'static str>) -> (BuiltInRunner, Logged) {
    let logged: Logged = Arc::default();
    let sink = Arc::clone(&logged);
    let environment: SharedEnvironment =
        Arc::new(move |name| (name == KEY_ENV).then(|| key.map(str::to_owned)).flatten());
    let plugins = BuiltIns::new(vec![fake.clone() as Arc<dyn BuiltInPlugin>]);
    let runner = BuiltInRunner::new(
        plugins,
        environment,
        Box::new(move |line| sink.lock().unwrap().push(line.to_owned())),
    );
    (runner, logged)
}

#[tokio::test]
async fn the_answer_is_read_as_a_commands_is_printable_and_within_its_limits() {
    let answer =
        r#"{"parts":[{"type":"text","text":"a\u202eb"}],"measures":[{"id":"m","value":"1"}]}"#;
    let (runner, _) = runner(
        &Fake::new(Does::Answers(answer.as_bytes().to_vec())),
        Some(KEY),
    );
    let read = runner.read(&entry(), &request()).await.unwrap();
    assert_eq!(read.measures.len(), 1);
    let agency_proto::explanation::Part::Text { text, .. } = &read.parts[0] else {
        panic!("a text part");
    };
    assert!(!text.contains('\u{202e}'), "made printable: {text:?}");
    let too_many = format!(
        r#"{{"parts":[],"measures":[{}]}}"#,
        (0..41)
            .map(|n| format!(r#"{{"id":"m{n}","value":"1"}}"#))
            .collect::<Vec<_>>()
            .join(",")
    );
    let fake = Fake::new(Does::Answers(too_many.into_bytes()));
    let (over, _) = self::runner(&fake, Some(KEY));
    assert!(matches!(
        over.read(&entry(), &request()).await,
        Err(PluginFailure::BadAnswer(BadAnswer::OverLimit(_)))
    ));
}

#[tokio::test]
async fn an_answer_that_holds_the_value_of_a_key_is_refused_whole_and_the_log_names_no_value() {
    let answer = format!(r#"{{"parts":[{{"type":"text","text":"see {KEY}"}}],"measures":[]}}"#);
    let (runner, logged) = runner(&Fake::new(Does::Answers(answer.into_bytes())), Some(KEY));
    let outcome = runner.read(&entry(), &request()).await;
    assert!(matches!(
        outcome,
        Err(PluginFailure::BadAnswer(BadAnswer::KeyInAnswer))
    ));
    let logged = logged.lock().unwrap();
    assert_eq!(logged.len(), 1);
    assert!(
        logged[0].contains("agency-fake") && !logged[0].contains(KEY),
        "{logged:?}"
    );
}

#[tokio::test]
async fn a_key_that_is_unset_or_too_short_means_the_plugin_is_not_called() {
    for key in [None, Some("short")] {
        let fake = Fake::new(Does::Answers(b"{}".to_vec()));
        let (runner, _) = runner(&fake, key);
        assert_eq!(
            runner.read(&entry(), &request()).await.unwrap_err(),
            PluginFailure::KeyMissing
        );
        assert_eq!(fake.calls.load(Ordering::SeqCst), 0, "{key:?}");
    }
}

#[tokio::test]
async fn a_panic_is_failed_and_the_next_call_is_made_and_nothing_logged_holds_its_message() {
    let fake = Fake::new(Does::Panics);
    let (runner, logged) = runner(&fake, Some(KEY));
    for _ in 0..2 {
        assert_eq!(
            runner.read(&entry(), &request()).await.unwrap_err(),
            PluginFailure::Failed
        );
    }
    assert_eq!(fake.calls.load(Ordering::SeqCst), 2, "the place came back");
    assert!(logged
        .lock()
        .unwrap()
        .iter()
        .all(|line| !line.contains(KEY)));
}

#[tokio::test]
async fn a_call_past_its_time_is_cancelled_and_is_timed_out() {
    let fake = Fake::new(Does::Hangs);
    let (runner, _) = runner(&fake, Some(KEY));
    let runner = runner.with_limit(Duration::from_millis(50));
    let outcome = tokio::time::timeout(Duration::from_secs(10), runner.read(&entry(), &request()))
        .await
        .expect("the call was cancelled at its limit");
    assert_eq!(outcome.unwrap_err(), PluginFailure::TimedOut);
    assert!(
        fake.was_dropped.load(Ordering::SeqCst),
        "the call was dropped, so its connections close, before the read answered"
    );
}

#[tokio::test]
async fn the_place_of_a_cancelled_call_comes_back_for_the_next_read() {
    let fake = Fake::new(Does::Hangs);
    let (runner, _) = runner(&fake, Some(KEY));
    let runner = runner.with_limit(Duration::from_millis(30));
    for _ in 0..3 {
        let outcome =
            tokio::time::timeout(Duration::from_secs(10), runner.read(&entry(), &request()))
                .await
                .expect("the place came back, so the read was made");
        assert_eq!(outcome.unwrap_err(), PluginFailure::TimedOut);
    }
    assert_eq!(fake.calls.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn two_reads_of_one_plugin_are_never_inside_it_together() {
    let fake = Fake::new(Does::Takes(40));
    let (runner, _) = runner(&fake, Some(KEY));
    let runner = Arc::new(runner);
    let reads: Vec<_> = (0..4)
        .map(|_| {
            let runner = Arc::clone(&runner);
            tokio::spawn(async move { runner.read(&entry(), &request()).await })
        })
        .collect();
    for read in reads {
        assert!(read.await.unwrap().is_ok());
    }
    assert_eq!(fake.most_inside.load(Ordering::SeqCst), 1);
    assert_eq!(fake.calls.load(Ordering::SeqCst), 4);
}

#[tokio::test]
async fn a_description_is_read_through_the_checks_of_a_commands_and_an_unknown_plugin_fails() {
    let (runner, _) = runner(&Fake::new(Does::Answers(vec![])), Some(KEY));
    let described = runner.describe(&entry()).unwrap();
    assert_eq!(described.version.as_deref(), Some("1"));
    let other = PluginConfig::built_in(id("agency-other"));
    assert_eq!(runner.describe(&other).unwrap_err(), PluginFailure::Failed);
    assert_eq!(
        runner.read(&other, &request()).await.unwrap_err(),
        PluginFailure::Failed
    );
}

/// A panic is caught where the call is made, which works only while the node unwinds.
#[test]
fn the_release_profile_unwinds_so_that_a_panic_in_a_plugin_never_ends_the_node() {
    let manifest =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Cargo.toml")).unwrap();
    let aborts = manifest
        .lines()
        .any(|line| line.replace(' ', "").starts_with("panic=\"abort\""));
    assert!(!aborts, "a profile of the workspace sets panic = \"abort\"");
}

#[test]
fn a_call_may_take_twenty_seconds() {
    assert_eq!(CALL_SECONDS, 20);
    let (runner, _) = runner(&Fake::new(Does::Answers(vec![])), Some(KEY));
    assert_eq!(runner.limit, Duration::from_secs(20));
}

#[tokio::test]
async fn a_built_in_plugins_renderings_are_kept_and_one_that_fails_makes_the_whole_answer_bad() {
    let with = |ja: &str| {
        format!(
            r#"{{"parts":[{{"type":"text","text":"a"}}],"translations":{{"ja":[{{"type":"text","text":"{ja}"}}]}},"measures":[]}}"#
        )
    };
    let (runner, _) = runner(
        &Fake::new(Does::Answers(with("あ").into_bytes())),
        Some(KEY),
    );
    let read = runner.read(&entry(), &request()).await.unwrap();
    assert!(read.translations.is_some());
    let leaking = with(&format!("see {KEY}"));
    let (runner, _) = self::runner(&Fake::new(Does::Answers(leaking.into_bytes())), Some(KEY));
    assert!(matches!(
        runner.read(&entry(), &request()).await,
        Err(PluginFailure::BadAnswer(BadAnswer::KeyInAnswer))
    ));
}
