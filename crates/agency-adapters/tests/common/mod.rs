//! What the runtime tests share: a fake agency-runtime/1 runtime (a shell script that records each request and
//! answers with the response file prepared for that op), the samples it answers with, and a decision to send it.
//! Each test file uses a part of it.
#![allow(dead_code)]
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_proto::{EnvelopeKind, Id, Payload, RuntimeDecision};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

pub const SAMPLE: &str = include_str!("../../../../testdata/teamview.sample.json");
pub const USAGE: &str = include_str!("../../../../testdata/tokenusage.sample.json");
pub const PARTICIPANTS: &str = include_str!("../../../../testdata/participantmetrics.sample.json");
pub const ACTIVITY: &str = include_str!("../../../../testdata/activity.sample.json");
pub const TICKETS: &str = include_str!("../../../../testdata/tickets.sample.json");

/// The fake runtime's script. A response, or a text on stderr (`Fake::say_on_stderr`), holding `@WRITE_ID@` says back the `writeId` of the request it answers. It is run as `sh runtime.sh`, never executed itself: a program that was just
/// written cannot be executed while any process still holds it open for writing (`ETXTBSY`, "Text file
/// busy"), and another test's `fork` can hold that descriptor for a moment, which failed a test now and then.
/// A file that only `sh` reads has no such wait, and the shell it starts is never written by a test.
pub const FAKE: &str = r#"input=$(cat)
op=$(printf '%s' "$input" | sed -n 's/.*"op":"\([a-zA-Z]*\)".*/\1/p')
wid=$(printf '%s' "$input" | sed -n 's/.*"writeId":"\([a-z0-9-]*\)".*/\1/p')
printf '%s' "$input" > "$FAKE_DIR/last-$op.json"
printf '%s\n' "$input" >> "$FAKE_DIR/inputs-$op"
echo "$op" >> "$FAKE_DIR/calls"
runs=$(grep -cx "$op" "$FAKE_DIR/calls")
if [ -n "$wid" ] && [ -f "$FAKE_DIR/wid-$wid" ]; then
  echo "$op" >> "$FAKE_DIR/replayed"
  cat "$FAKE_DIR/wid-$wid"
  exit 0
fi
answer=$(cat "$FAKE_DIR/$op.json")
if [ "$runs" -ge 2 ] && [ -f "$FAKE_DIR/$op.from-second.json" ]; then answer=$(cat "$FAKE_DIR/$op.from-second.json"); fi
answer=$(printf '%s' "$answer" | sed "s/@WRITE_ID@/$wid/g")
if [ -f "$FAKE_DIR/$op.delay-once" ]; then
  wait_for=$(cat "$FAKE_DIR/$op.delay-once"); rm -f "$FAKE_DIR/$op.delay-once"
else
  wait_for=$(cat "$FAKE_DIR/$op.delay" 2>/dev/null || echo 0)
fi
land() {
  echo "$op" >> "$FAKE_DIR/done"
  if [ -n "$wid" ]; then printf '%s' "$answer" > "$FAKE_DIR/wid-$wid"; fi
}
early=0
if [ -f "$FAKE_DIR/$op.land-first" ]; then early=1; rm -f "$FAKE_DIR/$op.land-first"; fi
if [ "$early" = 1 ]; then land; fi
if [ "$wait_for" = hold ]; then
  while [ -d "$FAKE_DIR" ]; do sleep 0.1; done
  exit 1
fi
sleep "$wait_for"
if [ "$early" = 0 ]; then land; fi
if [ -f "$FAKE_DIR/$op.stderr" ]; then sed "s/@WRITE_ID@/$wid/g" "$FAKE_DIR/$op.stderr" >&2; fi
printf '%s' "$answer"
exit "$(cat "$FAKE_DIR/$op.exit" 2>/dev/null || echo 0)"
"#;

pub fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

pub struct Fake {
    dir: TempDir,
}

impl Fake {
    pub fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let script = dir.path().join("runtime.sh");
        fs::write(&script, FAKE).unwrap();
        let fake = Self { dir };
        fake.answer("describe", r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide"],"label":"App"}}"#, 0);
        fake.answer("view", &format!(r#"{{"result":{SAMPLE}}}"#), 0);
        fake.answer("decide", r#"{"result":{}}"#, 0);
        fake
    }

    /// Makes the runtime write `text` on its stderr when it runs `op`, `@WRITE_ID@` in it being the `writeId` of the request.
    pub fn say_on_stderr(&self, op: &str, text: &str) {
        fs::write(self.dir.path().join(format!("{op}.stderr")), text).unwrap();
    }

    /// Makes the runtime take `seconds` (a number, maybe fractional) to answer `op`.
    pub fn delay(&self, op: &str, seconds: &str) {
        fs::write(self.dir.path().join(format!("{op}.delay")), seconds).unwrap();
    }

    /// Makes the runtime take `seconds` to answer the next run of `op` only (a run that is killed first never finishes).
    pub fn delay_once(&self, op: &str, seconds: &str) {
        fs::write(self.dir.path().join(format!("{op}.delay-once")), seconds).unwrap();
    }

    /// Holds every run of `op` until the node kills it (or the fake is dropped): a run that never answers, however long
    /// the node waits, so that a stall does not depend on how fast the machine is.
    pub fn hold(&self, op: &str) {
        self.delay(op, "hold");
    }

    /// Holds the next run of `op` only, as `hold` does.
    pub fn hold_once(&self, op: &str) {
        self.delay_once(op, "hold");
    }

    /// Makes the runtime answer `op` with `response` from its second run on: what a runtime has that changed between two
    /// looks, told apart by the count of runs and not by the time between them.
    pub fn answer_from_the_second_run(&self, op: &str, response: &str) {
        fs::write(
            self.dir.path().join(format!("{op}.from-second.json")),
            response,
        )
        .unwrap();
    }

    /// Makes the next run of `op` take the write at once, and answer late (after `delay-once`): what a runtime server does
    /// that keeps handling a write after the node gave up on it.
    pub fn land_first(&self, op: &str) {
        fs::write(self.dir.path().join(format!("{op}.land-first")), "1").unwrap();
    }

    /// How many runs of `op` were answered from the record of their `writeId`, and what each was sent.
    pub fn replayed(&self, op: &str) -> usize {
        self.read("replayed")
            .lines()
            .filter(|line| *line == op)
            .count()
    }

    pub fn inputs(&self, op: &str) -> Vec<Value> {
        self.read(&format!("inputs-{op}"))
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    /// How many runs of `op` were started, and how many finished (a killed run is started and never finished).
    pub fn started(&self, op: &str) -> usize {
        self.read("calls")
            .lines()
            .filter(|line| *line == op)
            .count()
    }

    pub fn finished(&self, op: &str) -> usize {
        self.read("done").lines().filter(|line| *line == op).count()
    }

    pub fn answer(&self, op: &str, response: &str, exit: u8) {
        fs::write(self.dir.path().join(format!("{op}.json")), response).unwrap();
        fs::write(self.dir.path().join(format!("{op}.exit")), exit.to_string()).unwrap();
    }

    pub fn team(&self, team: &str) -> HostedTeam {
        let env = BTreeMap::from([("FAKE_DIR".to_owned(), self.dir.path().display().to_string())]);
        let script = self.dir.path().join("runtime.sh");
        let runtime = RuntimeCommand::of(vec!["/bin/sh".to_owned(), script.display().to_string()])
            .with_env(env);
        HostedTeam::new(id("acme"), id(team), id("alice"), runtime)
    }

    pub fn read(&self, name: &str) -> String {
        fs::read_to_string(self.dir.path().join(name)).unwrap_or_default()
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }
}

pub fn decision(text: &str) -> RuntimeDecision {
    RuntimeDecision {
        kind: EnvelopeKind::Answer,
        target: "r-20261124-110000-a1b2".into(),
        by: id("bob"),
        by_participant: None,
        on_behalf_of: None,
        payload: Payload {
            text: text.into(),
            choice: Some("a".into()),
            seen: None,
        },
    }
}

pub fn activity_fake(truncated: bool) -> Fake {
    let fake = Fake::new();
    fake.answer(
        "describe",
        r#"{"result":{"runtimes":["agency-runtime/1"],"ops":["describe","view","decide","activity"],"label":"App"}}"#,
        0,
    );
    let answer = ACTIVITY.replace(
        "\"truncated\": false",
        &format!("\"truncated\": {truncated}"),
    );
    fake.answer("activity", &format!(r#"{{"result":{answer}}}"#), 0);
    fake
}

pub fn at(raw: &str) -> agency_proto::Timestamp {
    agency_proto::Timestamp::parse(raw).unwrap()
}
