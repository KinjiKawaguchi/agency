//! A ChatGPT plan's usage windows, asked of `codex app-server` (JSON-RPC on its standard input and
//! output, method `account/rateLimits/read`). Codex holds the login and sends its own requests, so
//! this reads no token. It starts one app server for each read and ends it afterwards. The answer's
//! `accountId` names the plan's account (agency#1087): it is kept only as its hash (`subscription`), and
//! only when it is a UUID, so that nothing a person could guess (an email, a name) is ever kept, even hashed.
use super::schedule::Failure;
use super::UsageSource;
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::funding::subscription_hash;
use async_trait::async_trait;
use serde_json::{json, Map, Value};
use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

/// How long a read waits for the answer.
pub const ANSWER_WITHIN: Duration = Duration::from_secs(30);
const REQUEST_ID: u64 = 2;

pub struct CodexUsage {
    command: PathBuf,
    /// Arguments that come before `app-server`; none for `codex` itself. The tests run a script
    /// through `/bin/sh`, since a script that was just written can still be held open for writing by
    /// a process that another test forked, and the system then refuses to run it.
    leading_args: Vec<PathBuf>,
    codex_home: Option<PathBuf>,
    answer_within: Duration,
}

impl CodexUsage {
    pub fn new(command: PathBuf, codex_home: Option<PathBuf>, answer_within: Duration) -> Self {
        Self {
            command,
            leading_args: vec![],
            codex_home,
            answer_within,
        }
    }

    fn app_server(&self) -> Command {
        let mut command = Command::new(&self.command);
        command.args(&self.leading_args).arg("app-server");
        if let Some(home) = &self.codex_home {
            command.env("CODEX_HOME", home);
        }
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true);
        command
    }

    async fn ask(&self) -> Result<Value, Failure> {
        let mut child = self.app_server().spawn().map_err(|error| {
            Failure::Unavailable(format!("cannot start codex: {}", error.kind()))
        })?;
        let mut stdin = child.stdin.take().ok_or(Failure::Malformed)?;
        let stdout = child.stdout.take().ok_or(Failure::Malformed)?;
        let requests = [
            json!({"id": 1, "method": "initialize", "params": {"clientInfo": {"name": "agency-usage", "title": null, "version": env!("CARGO_PKG_VERSION")}}}),
            json!({"method": "initialized"}),
            json!({"id": REQUEST_ID, "method": "account/rateLimits/read"}),
        ];
        // A program that ends before it reads its requests makes this write fail; its output then ends
        // without an answer, which is what is reported.
        for request in requests {
            let line = format!("{request}\n");
            if stdin.write_all(line.as_bytes()).await.is_err() {
                break;
            }
        }
        let answer = answer(BufReader::new(stdout)).await;
        drop(stdin);
        let _ = child.kill().await;
        answer
    }
}

fn unavailable(error: std::io::Error) -> Failure {
    Failure::Unavailable(format!("codex: {}", error.kind()))
}

/// The response to the rate limits request: the app server also sends notifications of its own and
/// answers the other requests, which are skipped.
async fn answer(stdout: BufReader<tokio::process::ChildStdout>) -> Result<Value, Failure> {
    let mut lines = stdout.lines();
    while let Some(line) = lines.next_line().await.map_err(unavailable)? {
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if message["id"].as_u64() == Some(REQUEST_ID) {
            return Ok(message);
        }
    }
    Err(Failure::Unavailable("codex ended without an answer".into()))
}

/// A window of the plan as the usage file holds it, by how long it is: 5 hours or 7 days.
fn window(raw: &Value) -> Option<(&'static str, Value)> {
    let name = match raw["windowDurationMins"].as_u64()? {
        300 => "five_hour",
        10_080 => "seven_day",
        _ => return None,
    };
    let used = raw["usedPercent"].as_f64()?;
    let resets_at = OffsetDateTime::from_unix_timestamp(raw["resetsAt"].as_i64()?).ok()?;
    Some((
        name,
        json!({"utilization": used, "resets_at": clock::format(resets_at)}),
    ))
}

/// Whether `id` is a UUID as the backend writes one: 36 characters, hex digits in groups of 8, 4, 4, 4 and 12,
/// joined by `-`. A random id of that shape cannot be found again by guessing names.
fn is_uuid(id: &str) -> bool {
    id.len() == 36
        && id.bytes().enumerate().all(|(at, byte)| {
            if [8, 13, 18, 23].contains(&at) {
                byte == b'-'
            } else {
                byte.is_ascii_hexdigit()
            }
        })
}

/// The hash of the answer's `accountId` (`subscription_hash`), lower-cased, when it is a UUID. Anything else, an
/// email or a name included, gives none, and the usage is kept all the same.
fn subscription(response: &Value) -> Option<String> {
    let id = response["result"]["accountId"].as_str()?;
    is_uuid(id).then(|| subscription_hash("codex", &id.to_ascii_lowercase()))
}

fn windows(response: &Value) -> Result<Value, Failure> {
    if let Some(message) = response["error"]["message"].as_str() {
        return Err(if message.contains("authentication required") {
            Failure::NoLogin(
                "run `codex login` with this CODEX_HOME and sign in with ChatGPT".into(),
            )
        } else {
            Failure::Unavailable("codex refused the request".into())
        });
    }
    let limits = &response["result"]["rateLimits"];
    if !limits.is_object() {
        return Err(Failure::Malformed);
    }
    let found: Map<String, Value> = ["primary", "secondary"]
        .iter()
        .filter_map(|position| window(&limits[*position]))
        .map(|(name, value)| (name.to_owned(), value))
        .collect();
    if found.is_empty() {
        return Err(Failure::NoWindows);
    }
    Ok(Value::Object(found))
}

#[async_trait]
impl UsageSource for CodexUsage {
    async fn read(&self) -> Result<Value, Failure> {
        let response = tokio::time::timeout(self.answer_within, self.ask())
            .await
            .map_err(|_| Failure::Unavailable("codex did not answer in time".into()))??;
        let found = windows(&response)?;
        Ok(super::with_subscription(found, subscription(&response)))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// A `codex` that runs `body` (a shell script) instead of an app server, as `sh <script> app-server`.
    fn fake_codex(dir: &std::path::Path, body: &str) -> CodexUsage {
        let script = dir.join("codex.sh");
        std::fs::write(&script, format!("{body}\n")).unwrap();
        let home = Some(dir.join("home"));
        let mut usage = CodexUsage::new("/bin/sh".into(), home, Duration::from_secs(60));
        usage.leading_args = vec![script];
        usage
    }

    /// Answers the initialize request, sends a notification of its own, then answers the rate limits
    /// request with `answer`. It checks that it is asked for an app server and for the right home.
    fn app_server(answer: &str) -> String {
        format!(
            r#"[ "$1" = app-server ] || exit 9
case "$CODEX_HOME" in */home) ;; *) exit 8 ;; esac
read init
echo '{{"id":1,"result":{{"userAgent":"x"}}}}'
echo '{{"method":"remoteControl/status/changed","params":{{"status":"disabled"}}}}'
read initialized
read limits
echo '{answer}'
sleep 30"#
        )
    }

    const PLAN: &str = r#"{"id":2,"result":{"rateLimits":{"limitId":"codex","planType":"plus","primary":{"usedPercent":12,"windowDurationMins":300,"resetsAt":1795532400},"secondary":{"usedPercent":57,"windowDurationMins":10080,"resetsAt":1796000000},"credits":{"balance":"9"}}}}"#;

    #[tokio::test]
    async fn reads_both_windows_and_nothing_else() {
        let dir = tempfile::tempdir().unwrap();
        let usage = fake_codex(dir.path(), &app_server(PLAN));
        assert_eq!(
            usage.read().await,
            Ok(json!({
                "five_hour": {"utilization": 12.0, "resets_at": "2026-11-24T15:00:00Z"},
                "seven_day": {"utilization": 57.0, "resets_at": "2026-11-30T00:53:20Z"},
            }))
        );
    }

    /// `PLAN` with `accountId` set to `id`.
    fn plan_of(id: Value) -> String {
        let mut plan: Value = serde_json::from_str(PLAN).unwrap();
        plan["result"]["accountId"] = id;
        plan.to_string()
    }

    #[tokio::test]
    async fn keeps_the_hash_of_a_uuid_account_id_and_nothing_of_any_other() {
        let dir = tempfile::tempdir().unwrap();
        let id = "0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9";
        let usage = fake_codex(dir.path(), &app_server(&plan_of(json!(id))));
        let read = usage.read().await.unwrap();
        assert_eq!(read["subscription"], json!(subscription_hash("codex", id)));
        assert!(read.to_string().find(id).is_none(), "never the id itself");
        assert_eq!(read["five_hour"]["utilization"], 12.0);

        let shouted = fake_codex(dir.path(), &app_server(&plan_of(json!(id.to_uppercase()))));
        assert_eq!(
            shouted.read().await.unwrap()["subscription"],
            json!(subscription_hash("codex", id)),
            "lower-cased before hashing, so one account has one hash"
        );

        for other in [
            json!("alice@example.com"),
            json!("alice"),
            json!("acme-ops"),
            json!("0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f"),
            json!("0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8f9a"),
            json!("0a1b2c3d4-e5f-6071-8293-a4b5c6d7e8f9"),
            json!("0a1b2c3d-4e5f-6071-8293-a4b5c6d7e8g9"),
            json!("0a1b2c3d_4e5f-6071-8293-a4b5c6d7e8f9"),
            json!("0a1b2c3d4e5f607182930a4b5c6d7e8f9012"),
            json!(""),
            Value::Null,
        ] {
            let usage = fake_codex(dir.path(), &app_server(&plan_of(other.clone())));
            let read = usage.read().await.unwrap();
            assert!(read.get("subscription").is_none(), "{other}: {read}");
            assert_eq!(
                read["seven_day"]["utilization"], 57.0,
                "the usage is kept all the same"
            );
        }
    }

    #[tokio::test]
    async fn names_a_window_by_its_length_and_not_by_its_place() {
        let dir = tempfile::tempdir().unwrap();
        let weekly_only = r#"{"id":2,"result":{"rateLimits":{"primary":{"usedPercent":3,"windowDurationMins":10080,"resetsAt":1796000000},"secondary":null}}}"#;
        let usage = fake_codex(dir.path(), &app_server(weekly_only));
        let read = usage.read().await.unwrap();
        assert_eq!(
            read.as_object().unwrap().keys().collect::<Vec<_>>(),
            ["seven_day"]
        );
    }

    #[tokio::test]
    async fn tells_the_failures_apart() {
        let dir = tempfile::tempdir().unwrap();
        let failure = |body: String| {
            let usage = fake_codex(dir.path(), &body);
            async move { usage.read().await.unwrap_err() }
        };
        let signed_out = r#"{"error":{"code":-32600,"message":"codex account authentication required to read rate limits"},"id":2}"#;
        assert!(matches!(
            failure(app_server(signed_out)).await,
            Failure::NoLogin(_)
        ));
        let no_windows = r#"{"id":2,"result":{"rateLimits":{"primary":null,"secondary":null}}}"#;
        assert_eq!(failure(app_server(no_windows)).await, Failure::NoWindows);
        let other = r#"{"id":2,"result":{"something":1}}"#;
        assert_eq!(failure(app_server(other)).await, Failure::Malformed);
        assert_eq!(
            failure("exit 0".into()).await,
            Failure::Unavailable("codex ended without an answer".into())
        );
    }

    #[tokio::test]
    async fn gives_up_on_an_app_server_that_does_not_answer() {
        let dir = tempfile::tempdir().unwrap();
        let mut usage = fake_codex(dir.path(), "sleep 30");
        usage.answer_within = Duration::from_millis(300);
        assert_eq!(
            usage.read().await,
            Err(Failure::Unavailable("codex did not answer in time".into()))
        );
        usage.command = dir.path().join("missing");
        assert_eq!(
            usage.read().await,
            Err(Failure::Unavailable(
                "cannot start codex: entity not found".into()
            ))
        );
    }
}
