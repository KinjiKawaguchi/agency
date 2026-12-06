//! The runner with real commands (`/bin/sh` scripts written for each test): what a command sees, how a call that
//! never ends or never stops writing is ended, what is never logged or kept, and how many run at once.
use super::*;
use agency_core::config::PluginKeyConfig;
use agency_proto::explanation::Part;
use agency_proto::plugin::SettingValue;
use agency_proto::{Id, Timestamp};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const KEY: &str = "deps-key-0123456789";
const ANSWER: &str = r#"{"parts":[],"measures":[]}"#;

struct Bench {
    root: tempfile::TempDir,
    lines: Arc<Mutex<Vec<String>>>,
    runner: CommandPlugins,
}

fn bench_with(variables: Vec<(&'static str, &'static str)>) -> Bench {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("node")).unwrap();
    let lines = Arc::new(Mutex::new(Vec::new()));
    let log = {
        let lines = Arc::clone(&lines);
        Box::new(move |line: &str| lines.lock().unwrap().push(line.to_owned()))
    };
    let path = std::env::var("PATH").ok();
    let environment: Environment = Box::new(move |name| {
        variables
            .iter()
            .find(|(variable, _)| *variable == name)
            .map(|(_, value)| (*value).to_owned())
            .or_else(|| (name == "PATH").then(|| path.clone()).flatten())
    });
    let runner = CommandPlugins::new(&root.path().join("node"), log).with_environment(environment);
    Bench {
        root,
        lines,
        runner,
    }
}

fn bench() -> Bench {
    bench_with(vec![
        ("DEPS_TOKEN", KEY),
        ("SHORT_TOKEN", "1234567"),
        ("EIGHT_TOKEN", "12345678"),
    ])
}

impl Bench {
    /// An entry whose command is `/bin/sh` running `script`, followed by `args`.
    fn plugin(&self, id: &str, script: &str, args: &[&str]) -> PluginConfig {
        let path = self.root.path().join(format!("{id}.sh"));
        std::fs::write(&path, script).unwrap();
        let argv = ["/bin/sh", path.to_str().unwrap()]
            .into_iter()
            .chain(args.iter().copied())
            .map(str::to_owned)
            .collect();
        PluginConfig::command(Id::parse(id).unwrap(), "Deps", "Dependencies", argv)
            .with_timeout_seconds(1)
    }

    fn keyed(&self, id: &str, script: &str, env: &str) -> PluginConfig {
        self.plugin(id, script, &[])
            .with_keys(vec![PluginKeyConfig::new("Token", env)])
    }

    /// The plugin's working directory.
    fn working(&self, id: &str) -> PathBuf {
        self.root.path().join("node/plugins").join(id)
    }

    fn log(&self) -> String {
        self.lines.lock().unwrap().join("\n")
    }

    /// Whether any file under the bench's root, the scripts aside, holds `text`.
    fn kept_anywhere(&self, text: &str) -> bool {
        files(&self.root.path().join("node"))
            .iter()
            .any(|file| std::fs::read(file).is_ok_and(|bytes| contains(&bytes, text.as_bytes())))
    }
}

fn files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return vec![];
    };
    entries
        .flatten()
        .flat_map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                files(&path)
            } else {
                vec![path]
            }
        })
        .collect()
}

fn contains(bytes: &[u8], text: &[u8]) -> bool {
    bytes.windows(text.len()).any(|window| window == text)
}

fn source_text(answer: &ReadAnswer) -> String {
    match &answer.parts[..] {
        [Part::Source { text }] => text.clone(),
        parts => panic!("one source part, not {parts:?}"),
    }
}

fn read_request() -> ReadRequest {
    let settings = [
        (
            "repos".to_owned(),
            SettingValue::Lines(vec!["acme/app".into()]),
        ),
        ("tries".to_owned(), SettingValue::Integer(3)),
    ];
    ReadRequest::new(
        Id::parse("acme").unwrap(),
        Id::parse("app").unwrap(),
        settings.into_iter().collect(),
        Timestamp::parse("2026-11-24T12:00:00Z").unwrap(),
    )
}

/// Answers a source part with the names of the variables it sees and the descriptors it has above 2.
const SEES: &str = r#"names=$(env | sed 's/=.*//' | sort | tr '\n' ' ')
fds=$(ls /dev/fd 2>/dev/null | sort -n | tr '\n' ' ')
printf '{"parts":[{"type":"source","text":"%s| %s"}],"measures":[]}' "$names" "$fds"
"#;

#[tokio::test]
async fn a_command_sees_path_and_its_keys_and_no_other_variable_or_descriptor() {
    let bench = bench();
    let plugin = bench.keyed("deps", SEES, "DEPS_TOKEN");
    // A descriptor the node's process holds open without close-on-exec, as one handed down by whatever started it. It
    // is 100 or above, so that it is never the number `ls` opens for itself (3) when the lower ones are free.
    // SAFETY: a copy of the test's own standard input; it is closed below and is never read or written.
    let inherited = unsafe { libc::fcntl(0, libc::F_DUPFD, 100) };
    assert!(
        inherited >= 100,
        "a descriptor of 100 or above: {inherited}"
    );
    let answer = bench.runner.read(&plugin, &read_request()).await.unwrap();
    // SAFETY: the copy made above, closed once.
    unsafe { libc::close(inherited) };
    let text = source_text(&answer);
    let (names, fds) = text.split_once('|').unwrap();
    let mut names: Vec<&str> = names.split_whitespace().collect();
    names.retain(|name| !["PWD", "SHLVL", "_", "OLDPWD"].contains(name));
    assert_eq!(names, ["DEPS_TOKEN", "PATH"], "{text}");
    let fds: Vec<&str> = fds.split_whitespace().collect();
    assert!(
        !fds.contains(&inherited.to_string().as_str()),
        "the command got descriptor {inherited}: {text}"
    );
    if cfg!(target_os = "linux") {
        // `ls` lists its own descriptors: 0 to 2, and the one it opened to list them. (On macOS `ls` and `sh` hold
        // more of their own, so only the inherited one is looked for.)
        assert_eq!(fds, ["0", "1", "2", "3"], "{text}");
    }
}

#[tokio::test]
async fn the_settings_org_and_unit_of_a_request_reach_the_command_on_stdin_only() {
    let bench = bench();
    // Its argv and its whole environment, names and values, and then what it reads on stdin.
    let script = format!(
        "printf '%s\\n' \"$0\" \"$@\" > seen\nenv >> seen\ncat > stdin\nprintf '%s' '{ANSWER}'\n"
    );
    let plugin = bench.plugin("deps", &script, &["--fixed"]);
    let settings = [
        (
            "repos".to_owned(),
            SettingValue::Lines(vec!["linesmarker".into()]),
        ),
        ("level".to_owned(), SettingValue::Text("textmarker".into())),
        ("tries".to_owned(), SettingValue::Integer(731_904_266)),
    ];
    let request = ReadRequest::new(
        Id::parse("orgmarker").unwrap(),
        Id::parse("unitmarker").unwrap(),
        settings.into_iter().collect(),
        Timestamp::parse("2026-11-24T12:00:00Z").unwrap(),
    );
    let answer = bench.runner.read(&plugin, &request).await.unwrap();
    assert_eq!(answer, serde_json::from_str(ANSWER).unwrap());
    let seen = std::fs::read_to_string(bench.working("deps").join("seen")).unwrap();
    let stdin = std::fs::read_to_string(bench.working("deps").join("stdin")).unwrap();
    assert!(seen.contains("--fixed"), "the argv of the entry: {seen}");
    for marker in [
        "orgmarker",
        "unitmarker",
        "linesmarker",
        "textmarker",
        "731904266",
    ] {
        assert!(
            stdin.contains(marker),
            "{marker} is in the request: {stdin}"
        );
        assert!(
            !seen.contains(marker),
            "{marker} reached the argv or the environment: {seen}"
        );
    }
}

#[tokio::test]
async fn a_key_unset_or_too_short_means_no_run_for_read_and_describe_alike() {
    let bench = bench();
    let ran = "touch ran\nprintf '%s' '{\"parts\":[],\"measures\":[]}'\n";
    for env in ["UNSET_TOKEN", "SHORT_TOKEN"] {
        let plugin = bench.keyed("deps", ran, env);
        let read = bench.runner.read(&plugin, &read_request()).await;
        assert_eq!(read.unwrap_err(), PluginFailure::KeyMissing);
        assert_eq!(
            bench.runner.describe(&plugin).await.unwrap_err(),
            PluginFailure::KeyMissing
        );
        assert!(
            !bench.working("deps").join("ran").exists(),
            "{env}: never run"
        );
    }
    assert!(bench
        .log()
        .contains("plugin deps gave no answer: keyMissing"));
    assert!(!bench.log().contains("1234567"));
    let eight = bench.keyed("eight", ran, "EIGHT_TOKEN");
    bench.runner.read(&eight, &read_request()).await.unwrap();
    assert!(
        bench.working("eight").join("ran").exists(),
        "a key of 8 is given"
    );
}

#[tokio::test]
async fn the_requests_on_stdin_are_those_of_the_vectors_and_hold_no_key() {
    let bench = bench();
    let script = "cat > request.json\nprintf '%s' '{\"plugins\":[\"agency-plugin/1\"],\"settings\":[],\"rules\":[],\"parts\":[],\"measures\":[]}'\n";
    let plugin = bench.keyed("deps", script, "DEPS_TOKEN");
    let vectors: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/vectors.json"),
        )
        .unwrap(),
    )
    .unwrap();
    bench.runner.describe(&plugin).await.unwrap();
    let written = std::fs::read_to_string(bench.working("deps").join("request.json")).unwrap();
    assert_eq!(
        written,
        vectors["plugins"]["describeRequest"].as_str().unwrap()
    );
    bench.runner.read(&plugin, &read_request()).await.unwrap();
    let written = std::fs::read_to_string(bench.working("deps").join("request.json")).unwrap();
    assert_eq!(written, vectors["plugins"]["readRequest"].as_str().unwrap());
    assert!(!written.contains(KEY));
}

/// Ends within the timeout (1 s), the grace (0.5 s) and a margin for a slow machine.
fn assert_on_time(started: Instant) {
    let took = started.elapsed();
    assert!(took < Duration::from_millis(3_500), "took {took:?}");
}

#[tokio::test]
async fn a_command_that_never_reads_stdin_or_never_closes_stdout_is_timed_out_on_time() {
    let bench = bench();
    for (id, script) in [
        ("sleeper", "exec sleep 30\n"),
        ("half", "printf '{'\nexec sleep 30\n"),
    ] {
        let plugin = bench.plugin(id, script, &[]);
        let started = Instant::now();
        let read = bench.runner.read(&plugin, &read_request()).await;
        assert_eq!(read.unwrap_err(), PluginFailure::TimedOut, "{id}");
        assert_on_time(started);
    }
    assert!(bench
        .log()
        .contains("plugin sleeper gave no answer: timedOut"));
    let graceful = bench.plugin(
        "graceful",
        "trap 'touch termed; exit 0' TERM\nsleep 30\n",
        &[],
    );
    let read = bench.runner.read(&graceful, &read_request()).await;
    assert_eq!(read.unwrap_err(), PluginFailure::TimedOut);
    assert!(
        bench.working("graceful").join("termed").exists(),
        "TERM comes first"
    );
}

#[tokio::test]
async fn a_child_left_holding_stdout_is_timed_out_on_time_and_nothing_of_its_group_remains() {
    let bench = bench();
    // Both ignore TERM, so that only the group's KILL ends them.
    let script = "trap '' TERM\nsleep 30 &\necho $! > child\nprintf '%s' '{\"parts\":[],\"measures\":[]}'\nexit 0\n";
    let plugin = bench.plugin("leaver", script, &[]);
    let started = Instant::now();
    let read = bench.runner.read(&plugin, &read_request()).await;
    assert_eq!(read.unwrap_err(), PluginFailure::TimedOut);
    assert_on_time(started);
    let child: i32 = std::fs::read_to_string(bench.working("leaver").join("child"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let child = rustix::process::Pid::from_raw(child).unwrap();
    let gone = (0..40).any(|_| {
        let is_gone = rustix::process::test_kill_process(child).is_err();
        if !is_gone {
            std::thread::sleep(Duration::from_millis(50));
        }
        is_gone
    });
    assert!(gone, "the child left behind is still there");
}

#[tokio::test]
async fn a_timed_out_command_is_reaped_before_the_call_returns() {
    let bench = bench();
    // It ignores TERM, so that it is still there when the grace ends and only the group's KILL ends it.
    let script = "trap '' TERM\necho $$ > leader\nexec sleep 30\n";
    let plugin = bench.plugin("stubborn", script, &[]);
    let read = bench.runner.read(&plugin, &read_request()).await;
    assert_eq!(read.unwrap_err(), PluginFailure::TimedOut);
    let leader: i32 = std::fs::read_to_string(bench.working("stubborn").join("leader"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    // Asked at once: a command killed and not yet reaped is still in the process table, so a slot is given back only
    // after the reap.
    let leader = rustix::process::Pid::from_raw(leader).unwrap();
    assert!(
        rustix::process::test_kill_process(leader).is_err(),
        "the command is not reaped when the call returns"
    );
}

#[tokio::test]
async fn an_endless_writer_is_a_bad_answer_before_its_timeout() {
    let bench = bench();
    let plugin = bench.plugin("endless", "exec yes\n", &[]);
    let started = Instant::now();
    let read = bench.runner.read(&plugin, &read_request()).await;
    assert_eq!(
        read.unwrap_err(),
        PluginFailure::BadAnswer(BadAnswer::TooLarge)
    );
    assert_on_time(started);
}

#[tokio::test]
async fn standard_error_is_drained_and_never_logged_or_kept() {
    let bench = bench();
    let script = format!(
        "awk 'BEGIN {{ for (i = 0; i < 16384; i++) printf \"%064d\\n\", 0 }}' >&2\necho stderr-marker-5150 >&2\nprintf '%s' '{ANSWER}'\n"
    );
    let plugin = bench.plugin("noisy", &script, &[]);
    let answer = bench.runner.read(&plugin, &read_request()).await.unwrap();
    assert!(answer.parts.is_empty());
    let failing = "echo stderr-marker-5150 >&2\nexit 3\n";
    let plugin = bench.plugin("failing", failing, &[]);
    assert_eq!(
        bench
            .runner
            .read(&plugin, &read_request())
            .await
            .unwrap_err(),
        PluginFailure::Failed
    );
    assert!(!bench.log().contains("stderr-marker"));
    assert!(!bench.kept_anywhere("stderr-marker"));
}

#[tokio::test]
async fn an_error_message_and_a_failed_calls_stdout_are_never_logged() {
    let bench = bench();
    let script = "printf '%s' '{\"error\":{\"message\":\"error-marker-4242\"}}'\nexit 1\n";
    let plugin = bench.plugin("erring", script, &[]);
    assert_eq!(
        bench
            .runner
            .read(&plugin, &read_request())
            .await
            .unwrap_err(),
        PluginFailure::Failed
    );
    assert!(bench.log().contains("plugin erring gave no answer: failed"));
    assert!(!bench.log().contains("error-marker"));
    assert!(!bench.kept_anywhere("error-marker"));
}

#[tokio::test]
async fn an_echoed_key_plain_or_escaped_is_a_bad_answer_and_only_the_plugin_and_reason_are_logged()
{
    let bench = bench();
    let escaped: String = KEY
        .chars()
        .map(|c| format!("\\u{:04x}", c as u32))
        .collect();
    for (id, text) in [("plain", KEY.to_owned()), ("escaped", escaped)] {
        let script = format!(
            "printf '%s' '{{\"parts\":[{{\"type\":\"source\",\"text\":\"see {text}\"}}],\"measures\":[]}}'\n"
        );
        let plugin = bench.keyed(id, &script, "DEPS_TOKEN");
        assert_eq!(
            bench
                .runner
                .read(&plugin, &read_request())
                .await
                .unwrap_err(),
            PluginFailure::BadAnswer(BadAnswer::KeyInAnswer),
            "{id}"
        );
        let describe = format!(
            "printf '%s' '{{\"plugins\":[\"agency-plugin/1\"],\"version\":\"{text}\",\"settings\":[],\"rules\":[]}}'\n"
        );
        let plugin = bench.keyed(id, &describe, "DEPS_TOKEN");
        assert_eq!(
            bench.runner.describe(&plugin).await.unwrap_err(),
            PluginFailure::BadAnswer(BadAnswer::KeyInAnswer),
            "{id}"
        );
    }
    let log = bench.log();
    assert!(log.contains("plugin plain gave no answer: badAnswer: it held the value of a key"));
    assert!(log.contains("plugin escaped gave no answer: badAnswer"));
    assert!(!log.contains(KEY) && !log.contains("0123456789"));
    assert!(!bench.kept_anywhere(KEY));
}

#[tokio::test]
async fn a_key_value_is_never_printed_and_a_spawn_error_carries_no_environment() {
    let secret = Secret(KEY.to_owned());
    assert_eq!(format!("{secret:?}"), "Secret(hidden)");
    let bench = bench();
    let plugin = PluginConfig::command(
        Id::parse("missing").unwrap(),
        "Missing",
        "Nothing",
        vec!["/nonexistent/plugin".into()],
    )
    .with_keys(vec![PluginKeyConfig::new("Token", "DEPS_TOKEN")]);
    assert_eq!(
        bench.runner.describe(&plugin).await.unwrap_err(),
        PluginFailure::Failed
    );
    assert!(bench
        .log()
        .contains("plugin missing gave no answer: failed"));
    assert!(!bench.log().contains(KEY));
}

#[tokio::test]
async fn a_symlink_in_place_of_the_working_directory_is_refused_and_nothing_runs() {
    let bench = bench();
    let elsewhere = bench.root.path().join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    std::fs::create_dir_all(bench.root.path().join("node/plugins")).unwrap();
    std::os::unix::fs::symlink(&elsewhere, bench.working("linked")).unwrap();
    let plugin = bench.plugin("linked", "touch ran\n", &[]);
    assert_eq!(
        bench
            .runner
            .read(&plugin, &read_request())
            .await
            .unwrap_err(),
        PluginFailure::Failed
    );
    assert!(!elsewhere.join("ran").exists());
}

/// Notes its start and its end in the file `$1`, as `+ <id>` and `- <id>`, sleeping between.
/// Notes its start, waits until the file `$1.go` is there, notes its end and answers.
const GATED: &str = "echo \"+ $2\" >> \"$1\"\nwhile [ ! -e \"$1.go\" ]; do sleep 0.02; done\necho \"- $2\" >> \"$1\"\nprintf '%s' '{\"parts\":[],\"measures\":[]}'\n";

/// How many calls have noted their start in `notes`.
fn started(notes: &str) -> usize {
    std::fs::read_to_string(notes)
        .unwrap_or_default()
        .lines()
        .filter(|line| line.starts_with('+'))
        .count()
}

#[tokio::test]
async fn five_slow_plugins_run_four_at_once_and_never_two_calls_of_one() {
    let bench = Arc::new(bench());
    let notes = bench.root.path().join("notes");
    let notes = notes.to_str().unwrap().to_owned();
    let calls: Vec<_> = ["p1", "p2", "p3", "p4", "p5"]
        .into_iter()
        .flat_map(|id| [id, id])
        .map(|id| {
            let bench = Arc::clone(&bench);
            // The deadline is the default's, not the bench's second: the first calls wait at the gate.
            let plugin = bench
                .plugin(id, GATED, &[&notes, id])
                .with_timeout_seconds(20);
            tokio::spawn(async move { bench.runner.read(&plugin, &read_request()).await })
        })
        .collect();
    // The calls that hold the slots wait at the gate, so `MAX_CALLS` of them start however slow the machine is, and
    // no other can start until the gate opens.
    let filled = Instant::now() + Duration::from_secs(15);
    while started(&notes) < slots::MAX_CALLS && Instant::now() < filled {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(started(&notes), slots::MAX_CALLS, "no more than the slots");
    std::fs::write(format!("{notes}.go"), "").unwrap();
    for call in calls {
        call.await.unwrap().unwrap();
    }
    let mut running: Vec<String> = Vec::new();
    let mut most = 0;
    for line in std::fs::read_to_string(&notes).unwrap().lines() {
        let (sign, id) = line.split_once(' ').unwrap();
        if sign == "+" {
            assert!(
                !running.iter().any(|other| other == id),
                "two calls of {id}"
            );
            running.push(id.to_owned());
            most = most.max(running.len());
        } else {
            running.retain(|other| other != id);
        }
    }
    assert_eq!(most, slots::MAX_CALLS);
}
