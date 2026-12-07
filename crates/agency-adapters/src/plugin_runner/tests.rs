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

/// What a wait on an event may take, far above what a machine running other suites needs: a broken limit shows as a
/// call that is not over for the 30 s its commands sleep, or never, and not as a slow one.
const EVENT_WAIT: Duration = Duration::from_secs(10);

/// Ends within a timeout of `seconds`, the grace (0.5 s) and `EVENT_WAIT`.
fn assert_ended_within_timeout(started: Instant, seconds: u32) {
    let took = started.elapsed();
    let most = Duration::from_secs(u64::from(seconds)) + Duration::from_millis(500) + EVENT_WAIT;
    assert!(took < most, "took {took:?}, at most {most:?}");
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

/// Whether the process whose id the command wrote to `file` in its working directory has ended (within 2 s).
fn is_gone(bench: &Bench, plugin: &str, file: &str) -> bool {
    let text = std::fs::read_to_string(bench.working(plugin).join(file)).unwrap();
    let pid = rustix::process::Pid::from_raw(text.trim().parse().unwrap()).unwrap();
    // The process ends with the call: it is waited for, up to 20 s (less than the 30 s it sleeps), not guessed at.
    (0..400).any(|_| {
        let is_gone = rustix::process::test_kill_process(pid).is_err();
        if !is_gone {
            std::thread::sleep(Duration::from_millis(50));
        }
        is_gone
    })
}

#[tokio::test]
async fn a_child_left_holding_stdout_ends_when_the_command_exits_and_the_answer_is_read() {
    let bench = bench();
    // Both ignore TERM, so that only the group's KILL ends them.
    let script = "trap '' TERM\nsleep 30 &\necho $! > child\nprintf '%s' '{\"parts\":[],\"measures\":[]}'\nexit 0\n";
    let plugin = bench.plugin("leaver", script, &[]);
    let started = Instant::now();
    let read = bench.runner.read(&plugin, &read_request()).await;
    assert_eq!(read.unwrap(), serde_json::from_str(ANSWER).unwrap());
    assert!(
        started.elapsed() < Duration::from_millis(900),
        "not timed out"
    );
    assert!(
        is_gone(&bench, "leaver", "child"),
        "the child left behind is still there"
    );
}

/// Processes that leave the call's group and session: at once (`setsid`), as an orphan whose parent has exited, and
/// the child of one, which is handed to the reaper only when its parent is killed. The command goes on only once each
/// has left (`left`: it leads a group of its own), so that none ends with the command's group instead.
#[cfg(target_os = "linux")]
const ESCAPES: &str =
    "left() { while [ \"$(cut -d' ' -f5 /proc/$1/stat)\" != \"$1\" ]; do sleep 0.02; done; }\n\
    setsid sleep 30 </dev/null >/dev/null 2>&1 &\necho $! > escaped\nleft $!\n\
    sh -c 'setsid sleep 30 </dev/null >/dev/null 2>&1 & echo $! > orphaned'\nleft $(cat orphaned)\n\
    setsid sh -c 'sleep 30 & echo $! > deep; wait' </dev/null >/dev/null 2>&1 &\nleft $!\n\
    while [ ! -s deep ]; do sleep 0.05; done\n";

/// The timeout of the command that hangs after its escapes: long enough for them on a machine running other suites.
#[cfg(target_os = "linux")]
const HANGER_TIMEOUT_SECONDS: u32 = 8;

#[cfg(target_os = "linux")]
const ESCAPED: [&str; 3] = ["escaped", "orphaned", "deep"];

#[cfg(target_os = "linux")]
#[tokio::test]
async fn on_linux_a_process_that_left_the_group_and_session_ends_with_the_call() {
    let bench = bench();
    let answers = format!("{ESCAPES}printf '%s' '{ANSWER}'\nexit 0\n");
    // The command answers once every process has left the group, and that is the end of the call: the timeout is
    // far above what the escapes take, so that a loaded machine does not make a timeout the answer.
    let plugin = bench
        .plugin("escaper", &answers, &[])
        .with_timeout_seconds(30);
    let read = bench.runner.read(&plugin, &read_request()).await;
    assert_eq!(read.unwrap(), serde_json::from_str(ANSWER).unwrap());
    for file in ESCAPED {
        assert!(is_gone(&bench, "escaper", file), "{file} is still there");
    }
    // It ignores TERM, so that it ends only with the reaper's KILL after its grace.
    let hangs = format!("{ESCAPES}trap '' TERM\nexec sleep 30\n");
    let plugin = bench
        .plugin("hanger", &hangs, &[])
        .with_timeout_seconds(HANGER_TIMEOUT_SECONDS);
    let started = Instant::now();
    let read = bench.runner.read(&plugin, &read_request()).await;
    assert_eq!(read.unwrap_err(), PluginFailure::TimedOut);
    assert_ended_within_timeout(started, HANGER_TIMEOUT_SECONDS);
    for file in ESCAPED {
        assert!(is_gone(&bench, "hanger", file), "{file} is still there");
    }
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn on_linux_a_command_that_kills_its_group_or_its_reaper_ends_and_leaves_nothing_of_its_group(
) {
    let bench = bench();
    // Its own group, once the process it started has left it: the reaper is not in it, so it still ends that one.
    let script = "setsid sleep 30 </dev/null >/dev/null 2>&1 &\n\
        escaped=$!\necho $escaped > escaped\n\
        while [ \"$(cut -d' ' -f5 /proc/$escaped/stat)\" != \"$escaped\" ]; do sleep 0.02; done\n\
        kill -KILL 0\n";
    let plugin = bench.plugin("grouper", script, &[]);
    let read = bench.runner.read(&plugin, &read_request()).await;
    assert_eq!(read.unwrap_err(), PluginFailure::Failed);
    assert!(
        is_gone(&bench, "grouper", "escaped"),
        "escaped is still there"
    );
    // Its reaper (its parent): the command is killed with it, rather than left holding stdout.
    let script = "echo $$ > me\nkill -KILL $PPID\nexec sleep 30\n";
    let plugin = bench.plugin("parricide", script, &[]);
    let started = Instant::now();
    let read = bench.runner.read(&plugin, &read_request()).await;
    assert_eq!(read.unwrap_err(), PluginFailure::Failed);
    assert!(
        started.elapsed() < Duration::from_millis(900),
        "not timed out"
    );
    assert!(
        is_gone(&bench, "parricide", "me"),
        "the command is still there"
    );
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn on_linux_the_runner_signals_its_reaper_only_before_the_reaper_is_reaped() {
    use super::process::signals_sent::taken;
    let bench = bench();
    let _ = taken();
    // The reaper has exited and been reaped when the call stops it: a signal now could reach another process.
    for (id, script) in [
        ("answers", format!("printf '%s' '{ANSWER}'\n")),
        ("fails", "exit 3\n".to_owned()),
    ] {
        let plugin = bench.plugin(id, &script, &[]);
        let _ = bench.runner.read(&plugin, &read_request()).await;
        let sent = taken();
        assert!(sent.is_empty(), "{id}: {sent:?}");
    }
    // Timed out, with TERM ignored: TERM reaches the reaper while it is there, and nothing after its reap.
    let plugin = bench.plugin("stubborn", "trap '' TERM\nexec sleep 30\n", &[]);
    let read = bench.runner.read(&plugin, &read_request()).await;
    assert_eq!(read.unwrap_err(), PluginFailure::TimedOut);
    let sent = taken();
    assert!(!sent.is_empty(), "TERM was sent");
    assert!(
        sent.iter().all(|(_, _, was_reaped)| !was_reaped),
        "{sent:?}"
    );
}

/// Set on the copy of the test binary that runs inside the namespaces.
#[cfg(target_os = "linux")]
const IN_NAMESPACE: &str = "AGENCY_TEST_IN_PID_NAMESPACE";

/// The command: a grandchild that writes its number as `/proc` gives it (the parent namespace's), so that it is left
/// to the reaper when the command exits; the command exits once the test says its sibling is in place.
#[cfg(target_os = "linux")]
const LEAVES_A_NUMBER: &str = "sh -c 'read -r z _ < /proc/self/stat; echo \"$z\" > z.tmp; mv z.tmp z; exec sleep 30' </dev/null >/dev/null 2>&1 &\n\
    while [ ! -e ready ]; do sleep 0.02; done\n";

/// Runs the inner test in a new user and pid namespace that keeps the parent's `/proc` (no `--mount-proc`).
#[cfg(target_os = "linux")]
#[test]
fn on_linux_a_proc_of_another_pid_namespace_never_has_the_sweep_kill_a_process_that_is_not_the_reapers(
) {
    let probe = std::process::Command::new("unshare")
        .args(["-U", "-r", "-p", "-f", "true"])
        .stderr(std::process::Stdio::null())
        .status();
    if !probe.is_ok_and(|status| status.success()) {
        eprintln!("not run: no unprivileged user and pid namespace here");
        return;
    }
    let status = std::process::Command::new("unshare")
        .args(["-U", "-r", "-p", "-f", "--kill-child"])
        .arg(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "plugin_runner::tests::inside_a_pid_namespace_with_the_parents_proc",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env(IN_NAMESPACE, "1")
        .status()
        .unwrap();
    assert!(status.success(), "the run inside the namespace failed");
}

#[cfg(target_os = "linux")]
#[tokio::test]
#[ignore = "run only by the test above, inside the namespaces"]
async fn inside_a_pid_namespace_with_the_parents_proc() {
    assert!(
        std::env::var_os(IN_NAMESPACE).is_some(),
        "run it through the test above"
    );
    // The setup is the one meant: `/proc/self` names this process by another number than its own.
    let seen: u32 = std::fs::read_link("/proc/self")
        .unwrap()
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    assert_ne!(
        seen,
        std::process::id(),
        "`/proc` is this namespace's: the setup did not hold"
    );

    let bench = bench();
    let answers = format!("{LEAVES_A_NUMBER}printf '%s' '{ANSWER}'\nexit 0\n");
    let plugin = bench
        .plugin("stranger", &answers, &[])
        .with_timeout_seconds(5);
    let working = bench.working("stranger");

    // Beside the call: once the grandchild's number `z` is written, start a process of this namespace (a sibling of
    // the reaper, never its child) whose number here is `z`, then let the command exit.
    let placing = {
        let working = working.clone();
        tokio::task::spawn_blocking(move || {
            let file = working.join("z");
            let started = Instant::now();
            while !file.exists() {
                if started.elapsed() > Duration::from_secs(4) {
                    // The command was not run: nothing to place.
                    return None;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            let z: i32 = std::fs::read_to_string(&file)
                .unwrap()
                .trim()
                .parse()
                .unwrap();
            std::fs::write("/proc/sys/kernel/ns_last_pid", (z - 1).to_string()).unwrap();
            let sibling = std::process::Command::new("sleep")
                .arg("30")
                .spawn()
                .unwrap();
            assert_eq!(
                sibling.id() as i32,
                z,
                "the sibling did not get the number (a fork in between)"
            );
            std::fs::write(working.join("ready"), "").unwrap();
            Some(sibling)
        })
    };
    let read = bench.runner.read(&plugin, &read_request()).await;
    let sibling = placing.await.unwrap();

    match sibling {
        // Where the command runs, the sweep leaves alone the sibling that has, in this namespace, the number `z`.
        Some(mut sibling) => {
            std::thread::sleep(Duration::from_millis(200));
            let ended = sibling.try_wait().unwrap();
            let _ = sibling.kill();
            let _ = sibling.wait();
            assert_eq!(
                ended, None,
                "the sweep killed a process that is not the reaper's child"
            );
            assert_eq!(read.unwrap(), serde_json::from_str(ANSWER).unwrap());
        }
        // A `/proc` of another pid namespace means no run, as no subreaper does.
        None => assert_eq!(read.unwrap_err(), PluginFailure::Failed),
    }
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn on_linux_the_command_starts_with_no_signal_blocked() {
    let bench = bench();
    // No shell: a shell unblocks the signals itself when it starts.
    let argv = [
        "/usr/bin/awk",
        "/^SigBlk/ { print $2 > \"blocked\" }",
        "/proc/self/status",
    ];
    let plugin = PluginConfig::command(
        Id::parse("masked").unwrap(),
        "Masked",
        "Its signal mask",
        argv.into_iter().map(str::to_owned).collect(),
    )
    .with_timeout_seconds(1);
    let _ = bench.runner.read(&plugin, &read_request()).await;
    let blocked = std::fs::read_to_string(bench.working("masked").join("blocked")).unwrap();
    assert_eq!(blocked.trim(), "0000000000000000");
}

#[tokio::test]
async fn a_command_that_writes_past_the_file_size_limit_fails_and_leaves_no_core() {
    let bench = bench();
    let past = limits::MAX_FILE_BYTES;
    let script = format!(
        "ulimit -c > core-limit\nulimit -Hc >> core-limit\n\
         dd if=/dev/zero of=big bs=1 count=1 seek={past} 2>/dev/null || exit 1\n\
         printf '%s' '{ANSWER}'\n"
    );
    // The call's bound is not what is tested: on a loaded machine the shell and `dd` take seconds to start.
    let plugin = bench
        .plugin("writer", &script, &[])
        .with_timeout_seconds(30);
    let read = bench.runner.read(&plugin, &read_request()).await;
    assert_eq!(read.unwrap_err(), PluginFailure::Failed);
    let core = std::fs::read_to_string(bench.working("writer").join("core-limit")).unwrap();
    assert_eq!(core, "0\n0\n", "soft and hard");
    let within = format!("dd if=/dev/zero of=big bs=1 count=1 seek={} 2>/dev/null || exit 1\nprintf '%s' '{ANSWER}'\n", past - 1);
    let plugin = bench.plugin("fits", &within, &[]).with_timeout_seconds(30);
    let read = bench.runner.read(&plugin, &read_request()).await;
    assert_eq!(
        read.unwrap(),
        serde_json::from_str(ANSWER).unwrap(),
        "a file of the limit is written"
    );
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn on_linux_a_command_that_maps_past_the_address_space_limit_fails() {
    let bench = bench();
    let mapping = |bytes: u64| {
        format!(
            "python3 -c 'import mmap; mmap.mmap(-1, {bytes})' 2>/dev/null || exit 1\nprintf '%s' '{ANSWER}'\n"
        )
    };
    // The call's bound is not what is tested: on a loaded machine `python3` takes seconds to start.
    let past = bench
        .plugin("mapper", &mapping(limits::MAX_ADDRESS_SPACE_BYTES), &[])
        .with_timeout_seconds(30);
    let read = bench.runner.read(&past, &read_request()).await;
    assert_eq!(read.unwrap_err(), PluginFailure::Failed);
    let within = bench
        .plugin("small", &mapping(64 * 1024 * 1024), &[])
        .with_timeout_seconds(30);
    let read = bench.runner.read(&within, &read_request()).await;
    assert_eq!(read.unwrap(), serde_json::from_str(ANSWER).unwrap());
}

/// How long a call whose command runs out of its second and does not stop may take to return: the second, the reaper's
/// grace, and a wide margin for a loaded machine.
const RETURNS_WITHIN: std::time::Duration = std::time::Duration::from_secs(20);

/// The number a command wrote to `file`, once it is there.
fn written_pid(file: &Path) -> Option<rustix::process::Pid> {
    let number: i32 = std::fs::read_to_string(file).ok()?.trim().parse().ok()?;
    rustix::process::Pid::from_raw(number)
}

/// Runs `call` on a thread and a runtime of its own, and gives what it returns within `bound`; otherwise kills the
/// process whose number is in `started` (so that nothing the test started outlives it) and fails. A call that blocks
/// the thread it runs on (a spawn that does not return) also stops every timer of a runtime on that thread, so the
/// bound is kept from another thread, and the test ends by itself whatever the code under it does.
fn within<T: Send + 'static>(
    bound: std::time::Duration,
    started: &Path,
    call: impl std::future::Future<Output = T> + Send + 'static,
) -> T {
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        let _ = sender.send(runtime.block_on(call));
    });
    receiver.recv_timeout(bound).unwrap_or_else(|_| {
        if let Some(pid) = written_pid(started) {
            let _ = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
        }
        panic!("the call did not return within {bound:?}")
    })
}

#[test]
fn a_timed_out_command_is_reaped_before_the_call_returns() {
    let bench = Arc::new(bench());
    // The process the node started, which writes its number: on Linux the reaper (the command's parent), which the
    // command stops, so that only the node's KILL after the reaper's grace ends it; elsewhere the command, which
    // ignores TERM, so that only the group's KILL ends it.
    #[cfg(target_os = "linux")]
    let script = "echo $PPID > started\nkill -STOP $PPID\nexec sleep 30\n";
    #[cfg(not(target_os = "linux"))]
    let script = "trap '' TERM\necho $$ > started\nexec sleep 30\n";
    let plugin = bench.plugin("stubborn", script, &[]);
    let file = bench.working("stubborn").join("started");
    let read = within(RETURNS_WITHIN, &file, {
        let bench = Arc::clone(&bench);
        async move { bench.runner.read(&plugin, &read_request()).await }
    });
    assert_eq!(read.unwrap_err(), PluginFailure::TimedOut);
    let started = written_pid(&file).unwrap();
    // Asked at once: a process killed and not yet reaped is still in the process table, so a slot is given back only
    // after the reap.
    assert!(
        rustix::process::test_kill_process(started).is_err(),
        "the process the node started is not reaped when the call returns"
    );
}

#[tokio::test]
async fn an_endless_writer_is_a_bad_answer_before_its_timeout() {
    let bench = bench();
    // A timeout far above what reading the limit takes: the writer is refused for its size, and that it is no timeout
    // is the answer itself.
    let plugin = bench
        .plugin("endless", "exec yes\n", &[])
        .with_timeout_seconds(30);
    let read = bench.runner.read(&plugin, &read_request()).await;
    assert_eq!(
        read.unwrap_err(),
        PluginFailure::BadAnswer(BadAnswer::TooLarge)
    );
}

#[tokio::test]
async fn standard_error_is_drained_and_never_logged_or_kept() {
    let bench = bench();
    let script = format!(
        "awk 'BEGIN {{ for (i = 0; i < 16384; i++) printf \"%064d\\n\", 0 }}' >&2\necho stderr-marker-5150 >&2\nprintf '%s' '{ANSWER}'\n"
    );
    // A timeout far above what writing a megabyte takes: a writer that is not drained shows as a call that is not over
    // for the whole timeout.
    let plugin = bench.plugin("noisy", &script, &[]).with_timeout_seconds(30);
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

#[cfg(target_os = "linux")]
mod node_gone;

#[tokio::test]
async fn a_commands_answer_with_translations_is_a_bad_answer_and_its_parts_are_never_translated() {
    let bench = bench();
    let script = "printf '%s' '{\"parts\":[{\"type\":\"text\",\"text\":\"a\"}],\"translations\":{\"ja\":[{\"type\":\"text\",\"text\":\"b\"}]},\"measures\":[]}'\n";
    let plugin = bench.keyed("translating", script, "DEPS_TOKEN");
    assert!(matches!(
        bench.runner.read(&plugin, &read_request()).await,
        Err(PluginFailure::BadAnswer(BadAnswer::Malformed(_)))
    ));
}
