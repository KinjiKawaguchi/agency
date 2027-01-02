//! Team runtimes run as commands over agency-runtime/1 (docs/protocol.md). The node never reads or writes
//! a runtime's files; it runs the team's configured command once per call, without a shell.
use crate::activity_window::Window;
use crate::metrics::{Recorder, SeriesKey};
use crate::runtime_releases::ReleaseLog;
use crate::swr::{ReadCounts, Run, Swr};
use crate::Log;
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::ports::{NodeWriteError, TeamRuntime};
use agency_core::talk_check::TalkSetup;
use agency_core::views::{check_view, LeftOutSaid};
use agency_proto::activity::{Activity, MAX_LIMIT};
use agency_proto::agent_message::{RuntimeMessageFromAgent, AGENT_MESSAGE_OP};
use agency_proto::agent_tools::{
    AgentClose, AgentReply, AgentTalkReply, Ask, Asked, TalkReplied, ASK_OP, CLOSE_OP,
    MOVE_TICKET_OP, REPLY_OP, TALK_REPLY_OP,
};
use agency_proto::clock;
use agency_proto::conversation::{
    ConversationFeed, HandedDefinition, RuntimeMessage, MAX_FEED_LIMIT,
};
use agency_proto::create_ticket::{NewTicket, TicketCreated, CREATE_TICKET_OP};
use agency_proto::figures::KpiFigure;
use agency_proto::metrics::SeriesKind;
use agency_proto::org::SignedOrg;
use agency_proto::participant_metrics::ParticipantMetrics;
use agency_proto::prioritize::{PriorityChoice, PRIORITIZE_OP};
use agency_proto::runtime::{
    Decided, Describe, RuntimeError, WriteId, ACTIVITY_OP, MEMBERS_OP, PARTICIPANT_METRICS_OP,
    TICKETS_OP, TOKEN_USAGE_OP,
};
use agency_proto::runtime_members::RuntimeMembers;
use agency_proto::talk_settings::TALK_SETTINGS_OP;
use agency_proto::team_settings::{ApplySettings, SettingsApplied, APPLY_SETTINGS_OP};
use agency_proto::ticket_change::{TaskChange, SET_STATUS_OP};
use agency_proto::tickets::Tickets;
use agency_proto::view::{LeftOut, Request, WorkStatus};
use agency_proto::{
    Id, RuntimeCall, RuntimeDecision, RuntimeRequest, RuntimeResponse, TeamView, Timestamp,
    TokenUsage, RUNTIME_VERSION,
};
use async_trait::async_trait;
use serde::de::{DeserializeOwned, IgnoredAny};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long one run of a team's runtime command is waited for.
pub const TIMEOUT: Duration = Duration::from_secs(20);

/// The message of a run that was not answered within `timeout`.
fn stalled(timeout: Duration) -> RuntimeError {
    let seconds = timeout.as_secs_f64();
    let said = if seconds.fract() == 0.0 {
        format!("{seconds:.0}")
    } else {
        format!("{seconds}")
    };
    unavailable(format!("{} {said} seconds", RuntimeError::STALL_PREFIX))
}

fn unavailable(message: impl Into<String>) -> RuntimeError {
    RuntimeError {
        status: 503,
        message: message.into(),
    }
}

/// The failure of a call whose process ran and ended without a response, with what is known of it.
fn no_response(known: impl std::fmt::Display) -> RuntimeError {
    unavailable(format!("{}{known}", RuntimeError::NO_RESPONSE_PREFIX))
}

/// The failure of a call whose answer came and is not taken, with what is wrong with it.
fn untaken(wrong: impl std::fmt::Display) -> RuntimeError {
    unavailable(format!("{}: it {wrong}", RuntimeError::UNTAKEN_PREFIX))
}

/// Runs the command once: one request on stdin, one response on stdout.
async fn call<T: DeserializeOwned>(
    runtime: &RuntimeCommand,
    request: &RuntimeRequest,
) -> Result<T, RuntimeError> {
    call_within(runtime, request, TIMEOUT).await
}

/// `call`, waiting at most `timeout` for the run.
async fn call_within<T: DeserializeOwned>(
    runtime: &RuntimeCommand,
    request: &RuntimeRequest,
    timeout: Duration,
) -> Result<T, RuntimeError> {
    match run_once::<T>(runtime, request, timeout, None).await {
        Ok(RuntimeResponse::Result(result)) => Ok(result),
        Ok(RuntimeResponse::Error(error)) => Err(error),
        Err(RunFailed::BeforeSpawn(error) | RunFailed::AfterSpawn(error)) => Err(error),
    }
}

/// `call` of an op that changes a team's work: with the node's proof when `prover` is given (the runtime asked for it).
async fn call_changing_work<T: DeserializeOwned>(
    runtime: &RuntimeCommand,
    request: &RuntimeRequest,
    prover: Option<&NodeProver>,
) -> Result<T, RuntimeError> {
    let Some(prover) = prover else {
        return call(runtime, request).await;
    };
    let input = prover.input(request)?;
    match run_input::<T>(runtime, input, TIMEOUT, None).await {
        Ok(RuntimeResponse::Result(result)) => Ok(result),
        Ok(RuntimeResponse::Error(error)) => Err(error),
        Err(RunFailed::BeforeSpawn(error) | RunFailed::AfterSpawn(error)) => Err(error),
    }
}

/// `call_within` of a call already written as bytes (a proved one).
async fn call_input_within<T: DeserializeOwned>(
    runtime: &RuntimeCommand,
    input: Vec<u8>,
    timeout: Duration,
) -> Result<T, RuntimeError> {
    match run_input::<T>(runtime, input, timeout, None).await {
        Ok(RuntimeResponse::Result(result)) => Ok(result),
        Ok(RuntimeResponse::Error(error)) => Err(error),
        Err(RunFailed::BeforeSpawn(error) | RunFailed::AfterSpawn(error)) => Err(error),
    }
}

/// How a run failed before the runtime answered: before its process existed, so that nothing was sent, or after,
/// when it may have done the write all the same.
enum RunFailed {
    BeforeSpawn(RuntimeError),
    AfterSpawn(RuntimeError),
}

/// Runs the command once, waiting at most `timeout`: the runtime's response, its error included, or the node's own
/// failure, by whether the process existed (`RunFailed`).
///
/// `hidden` is a secret of the node that the request carries (a `writeId`): what the runtime wrote on its stderr is
/// scrubbed of it before it is cut into the failure's message, so that a copy the cut would leave in pieces is not kept.
async fn run_once<T: DeserializeOwned>(
    runtime: &RuntimeCommand,
    request: &RuntimeRequest,
    timeout: Duration,
    hidden: Option<&str>,
) -> Result<RuntimeResponse<T>, RunFailed> {
    let input = serde_json::to_vec(request)
        .map_err(|error| RunFailed::BeforeSpawn(unavailable(error.to_string())))?;
    run_input(runtime, input, timeout, hidden).await
}

/// `run_once` of the exact bytes the runtime is to be given.
async fn run_input<T: DeserializeOwned>(
    runtime: &RuntimeCommand,
    input: Vec<u8>,
    timeout: Duration,
    hidden: Option<&str>,
) -> Result<RuntimeResponse<T>, RunFailed> {
    let child = spawned(runtime, input).map_err(RunFailed::BeforeSpawn)?;
    answer_of(child, timeout, hidden)
        .await
        .map_err(RunFailed::AfterSpawn)
}

/// `text` with every copy of `secret` (when there is one) replaced by `[writeId]`: the one place a secret is taken out of
/// words the node logs or gives its caller.
fn scrubbed(text: &str, secret: Option<&str>) -> String {
    match secret {
        Some(secret) if !secret.is_empty() => text.replace(secret, "[writeId]"),
        _ => text.to_owned(),
    }
}

/// The runtime's process, started with the request's input ready: nothing is sent yet.
fn spawned(
    runtime: &RuntimeCommand,
    input: Vec<u8>,
) -> Result<(tokio::process::Child, Vec<u8>), RuntimeError> {
    let (program, args) = runtime
        .command
        .split_first()
        .ok_or_else(|| unavailable("the team runtime has no command"))?;
    let mut command = tokio::process::Command::new(program);
    command
        .args(args)
        .envs(&runtime.env)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let child = command
        .spawn()
        .map_err(|error| unavailable(format!("cannot start the team runtime: {error}")))?;
    Ok((child, input))
}

/// What the started process answers: its response, or the node's failure to have one.
async fn answer_of<T: DeserializeOwned>(
    (mut child, input): (tokio::process::Child, Vec<u8>),
    timeout: Duration,
    hidden: Option<&str>,
) -> Result<RuntimeResponse<T>, RuntimeError> {
    use tokio::io::AsyncWriteExt;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(&input)
            .await
            .map_err(|error| no_response(format!(": cannot write to it: {error}")))?;
    }
    let output = tokio::time::timeout(timeout, child.wait_with_output())
        .await
        .map_err(|_| stalled(timeout))?
        .map_err(|error| no_response(format!(": it failed: {error}")))?;
    serde_json::from_slice::<RuntimeResponse<T>>(&output.stdout).map_err(|_| {
        let stderr: String = scrubbed(&String::from_utf8_lossy(&output.stderr), hidden)
            .trim()
            .chars()
            .take(300)
            .collect();
        // A response whose result is not what the op gives is an answer all the same.
        if serde_json::from_slice::<RuntimeResponse<IgnoredAny>>(&output.stdout).is_ok() {
            return untaken(format!(
                "wrote a result the node cannot read ({}): {stderr}",
                output.status
            ));
        }
        no_response(format!(" ({}): {stderr}", output.status))
    })
}

/// Whether a failure says that a command was not found: the runtime's own command, or one that it runs
/// (Node says `spawnSync gh ENOENT`, a shell says `command not found`). The usual cause is a `PATH` of
/// the launchd agent or the systemd unit that lacks the command's directory.
fn names_a_missing_command(failure: &str) -> bool {
    ["ENOENT", "No such file or directory", "command not found"]
        .iter()
        .any(|sign| failure.contains(sign))
}

/// How long a team's view is reused. Every page, push pass, decision check, and signed read from
/// another node asks for the view, and each run of the command is a new process.
pub const VIEW_KEPT: Duration = Duration::from_secs(5);
/// How long a team's token usage is reused; it changes slowly.
pub const USAGE_KEPT: Duration = Duration::from_secs(60);
/// How long a team's activity read is reused. Every open activity page reads every team of the org
/// every few seconds, and a read that cannot share one run starts a process each.
pub const ACTIVITY_KEPT: Duration = Duration::from_secs(10);
/// A shared activity read starts this long before the first reader's `since`, so readers whose `since`
/// differ a little (the default is an hour before each read) can share it.
const ACTIVITY_MARGIN_MINUTES: i64 = 5;
/// How long a team's tickets are served as they are. The runtime reads its board and several
/// repositories to answer, and a board changes slowly.
pub const TICKETS_KEPT: Duration = Duration::from_secs(60);
/// How long old tickets are still served at once while they are refreshed, and how long a runtime that
/// fails is covered by its last good answer.
pub const TICKETS_STALE: Duration = Duration::from_secs(300);

type Team = (Id, Id);
type Slot<T> = Arc<tokio::sync::Mutex<Option<(Instant, u32, Result<T, RuntimeError>)>>>;

/// One run of a team's command at a time per kind of call, whose answer is reused for a while.
/// Callers that arrive while it runs wait for it and share its answer, so readers, however many,
/// start at most one process per team and kind at a time.
struct Shared<T> {
    slots: Mutex<HashMap<Team, Slot<T>>>,
    kept: Duration,
}

impl<T: Clone> Shared<T> {
    fn new(kept: Duration) -> Self {
        Self {
            slots: Mutex::default(),
            kept,
        }
    }

    fn slot(&self, team: &HostedTeam) -> Slot<T> {
        let mut slots = self
            .slots
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let key = (team.org.clone(), team.team.clone());
        slots.entry(key).or_default().clone()
    }

    /// The answer for `team` and `variant` (the range of a usage read; 0 otherwise): the one kept, if
    /// it is recent and for the same variant, or a new one from `run`.
    async fn get(
        &self,
        team: &HostedTeam,
        variant: u32,
        run: impl std::future::Future<Output = Result<T, RuntimeError>>,
    ) -> Result<T, RuntimeError> {
        let slot = self.slot(team);
        let mut kept = slot.lock().await;
        if let Some((at, kept_variant, answer)) = kept.as_ref() {
            if *kept_variant == variant && at.elapsed() < self.kept {
                return answer.clone();
            }
        }
        let answer = run.await;
        *kept = Some((Instant::now(), variant, answer.clone()));
        answer
    }
}

/// How long an answer that is old but not too old is still served at once, while a refresh runs in the
/// background. A read waits for the command only with nothing younger in memory (the first read of a team,
/// or after the runtime has been failing for this long).
pub const MAX_STALE: Duration = Duration::from_secs(60);

/// The time a team's figures are as of, and the figures.
type OfferedFigures = (String, Vec<KpiFigure>);

/// What the node offered for a team of the teams below it that need members.
type OfferedNeeds = Vec<agency_proto::needs::NeedsBelow>;

/// What the node offered for a team of the tickets the live sessions of the org's other teams work on.
type OfferedElsewhere = agency_proto::elsewhere::HandedElsewhere;

/// What the node says with a team's `view` beyond the call itself: each part is the node's word.
#[derive(Default)]
struct NodeWord {
    as_of: Option<String>,
    figures: Option<Vec<KpiFigure>>,
    below: Option<OfferedNeeds>,
    elsewhere: Option<OfferedElsewhere>,
}

/// The two members of `view` that say the tickets worked on elsewhere: the list, and, only when it was cut, how many it left out.
fn wire_of(
    elsewhere: Option<OfferedElsewhere>,
) -> (
    Option<Vec<agency_proto::elsewhere::TicketElsewhere>>,
    Option<u32>,
) {
    match elsewhere {
        Some(handed) => (
            Some(handed.tickets),
            (handed.left_out > 0).then_some(handed.left_out),
        ),
        None => (None, None),
    }
}

/// What a runtime keeps and shares between calls. `CommandRuntime` holds it in an `Arc` so that a refresh in
/// the background can own it.
struct Inner {
    described: Descriptions,
    /// The latest definition the node offered for each org, handed to the runtime with its `view` (agency#2834).
    definitions: Mutex<HashMap<Id, Arc<SignedOrg>>>,
    /// The figures the node offered for each team, and the time of the offer, handed to the runtime with its `view` when it lists `figures`.
    figures: Mutex<HashMap<(Id, Id), OfferedFigures>>,
    /// What the node offered for each team of the teams below it that need members, handed to the runtime with its `view` when it lists `needsMembersBelow`.
    needs_below: Mutex<HashMap<(Id, Id), OfferedNeeds>>,
    /// What the node offered for each team of the tickets worked on elsewhere, handed to the runtime with its `view` when it lists `ticketsElsewhere`.
    elsewhere: Mutex<HashMap<(Id, Id), OfferedElsewhere>>,
    views: Swr<TeamView>,
    usage: Shared<TokenUsage>,
    /// Participant metrics, kept for each range and time zone like usage.
    participants: Shared<ParticipantMetrics>,
    /// A window of a team's activity, cut for each reader (see `Window`).
    activity: Swr<Window>,
    /// A team's tickets, checked and printable.
    tickets: Swr<Tickets>,
    /// Each team's last failure, or `None` after it last answered. Teams not called yet are absent.
    health: Mutex<HashMap<(Id, Id), Option<String>>>,
    /// The lines of the log that say a request's explanation was left out, said once each.
    warned: LeftOutSaid,
    log: Log,
    /// Where the calls to the team's command are timed (the `call` series `runtime decide`).
    recorder: Option<Recorder>,
    /// Where the release each runtime says it is, in `describe`, is noted for `agency status`.
    releases: Option<ReleaseLog>,
    /// How an agent's write is waited for, and tried again when the runtime does not answer (`agent_ops`).
    stall: StallPolicy,
    /// What makes the node's proof on a call that changes a team's work, for a runtime that asks for it (`node_proof`).
    prover: Option<NodeProver>,
}

/// How an agent's write (`ask`, `reply`, `close`, `talkReply`) is waited for when the machine the runtime runs on stalls:
/// the first run for `first`; then, after `wait`, one look at what the runtime has (for at most `look`) to see whether the
/// write was taken after all. A runtime that answers the same `writeId` once is then sent the write again for `again`,
/// and looked at once more; any other is not run again and is looked at once more after `later`. The whole is under the
/// 45 seconds a tool of an agent waits for the node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StallPolicy {
    pub first: Duration,
    pub wait: Duration,
    pub look: Duration,
    /// The second run, for a runtime that answers the same `writeId` once.
    pub again: Duration,
    /// How long a runtime that does not is waited for before the last look: its server may still land the write.
    pub later: Duration,
}

impl Default for StallPolicy {
    fn default() -> Self {
        Self {
            first: TIMEOUT,
            wait: Duration::from_secs(2),
            look: Duration::from_secs(5),
            again: Duration::from_secs(10),
            later: Duration::from_secs(8),
        }
    }
}

/// Runs each hosted team's command. Remembers the description of each team that described
/// agency-runtime/1, serves views and activity from memory and refreshes them in the background (see
/// `Swr`), shares and reuses usage (see `Shared`), and logs when a team's runtime starts failing, fails
/// differently, or answers again.
pub struct CommandRuntime {
    inner: Arc<Inner>,
}

impl Default for CommandRuntime {
    fn default() -> Self {
        Self::with_log(Box::new(|line| eprintln!("{line}")))
    }
}

fn request(team: &HostedTeam, call: RuntimeCall) -> RuntimeRequest {
    RuntimeRequest::new(team.org.clone(), team.team.clone(), call)
}

impl CommandRuntime {
    pub fn with_log(log: Log) -> Self {
        let inner = Inner {
            described: Descriptions::default(),
            definitions: Mutex::default(),
            figures: Mutex::default(),
            needs_below: Mutex::default(),
            elsewhere: Mutex::default(),
            views: Swr::new(VIEW_KEPT, MAX_STALE),
            usage: Shared::new(USAGE_KEPT),
            participants: Shared::new(USAGE_KEPT),
            activity: Swr::new(ACTIVITY_KEPT, MAX_STALE),
            tickets: Swr::new(TICKETS_KEPT, TICKETS_STALE),
            health: Mutex::default(),
            warned: LeftOutSaid::default(),
            log,
            recorder: None,
            releases: None,
            stall: StallPolicy::default(),
            prover: None,
        };
        Self {
            inner: Arc::new(inner),
        }
    }

    /// The state, for a setting made before the runtime is used (nothing else holds it yet).
    fn configuring(&mut self) -> &mut Inner {
        Arc::get_mut(&mut self.inner).expect("a runtime is set up before it is used")
    }

    /// Times each delivery of a decision to the team's command into `recorder`, as the `call` series
    /// `runtime decide`: `ok` when the runtime answered (a 4xx refusal is an answer), `timeout` when it
    /// did not answer in time, `error` otherwise.
    pub fn recording(mut self, recorder: Recorder) -> Self {
        self.configuring().recorder = Some(recorder);
        self
    }

    /// How an agent's write is waited for and tried again when the runtime stalls (`StallPolicy::default` unless set).
    pub fn stalling(mut self, policy: StallPolicy) -> Self {
        self.configuring().stall = policy;
        self
    }

    /// When each team's runtime is described again (`DescribeAgain::default` unless set).
    pub fn describing_again(mut self, again: DescribeAgain) -> Self {
        self.configuring().described.again = again;
        self
    }

    /// Notes into `releases` the release that each team's runtime says it is when `describe` is read.
    pub fn reporting_releases(mut self, releases: ReleaseLog) -> Self {
        self.configuring().releases = Some(releases);
        self
    }

    /// Proves each call of `prioritize`, `moveTicket` and `createTicket` to a runtime that lists `nodeProof` in
    /// `describe`'s `features`, with `prover`'s key. A runtime that does not list it is sent no proof.
    pub fn proving(mut self, prover: NodeProver) -> Self {
        self.configuring().prover = Some(prover);
        self
    }

    /// How long a view is served as it is, and how long usage is reused (`VIEW_KEPT` and `USAGE_KEPT`
    /// unless set here).
    pub fn keeping(mut self, view: Duration, usage: Duration) -> Self {
        let inner = self.configuring();
        inner.views = Swr::new(view, MAX_STALE);
        inner.usage = Shared::new(usage);
        inner.participants = Shared::new(usage);
        self
    }

    /// How long an activity read is served as it is (`ACTIVITY_KEPT` unless set here).
    pub fn keeping_activity(mut self, activity: Duration) -> Self {
        self.configuring().activity = Swr::new(activity, MAX_STALE);
        self
    }

    /// How long tickets are served as they are, and how long old ones are still served while they are
    /// refreshed (`TICKETS_KEPT` and `TICKETS_STALE` unless set here).
    pub fn keeping_tickets(mut self, fresh: Duration, stale: Duration) -> Self {
        self.configuring().tickets = Swr::new(fresh, stale);
        self
    }

    /// How long an old answer is still served while it is refreshed (`MAX_STALE` unless set here).
    pub fn serving_stale_for(mut self, max_stale: Duration) -> Self {
        let inner = self.configuring();
        inner.views = Swr::new(inner.views.fresh(), max_stale);
        inner.activity = Swr::new(inner.activity.fresh(), max_stale);
        self
    }

    /// How many view reads were served young, old (and refreshed), and cold (they waited for a run).
    pub fn view_reads(&self) -> ReadCounts {
        self.inner.views.counts()
    }

    /// The same for activity reads.
    pub fn activity_reads(&self) -> ReadCounts {
        self.inner.activity.counts()
    }

    /// The same for tickets reads.
    pub fn tickets_reads(&self) -> ReadCounts {
        self.inner.tickets.counts()
    }
}

impl Inner {
    fn record_call<T>(&self, name: &str, started: Instant, result: &Result<T, RuntimeError>) {
        let Some(recorder) = &self.recorder else {
            return;
        };
        let status = match result {
            Ok(_) => "ok",
            Err(error) if error.is_stall() => "timeout",
            Err(error) if error.status >= 500 => "error",
            Err(_) => "ok",
        };
        recorder.record(
            SeriesKey::new(SeriesKind::Call, name, status),
            started.elapsed(),
        );
    }

    /// Says once, in the node's log, that a request's explanation was left out of the team's view, and why. The view is
    /// read again and again, so a request is named once for as long as the node runs.
    fn note_left_out(&self, team: &HostedTeam, left_out: &[LeftOut]) {
        for line in self.warned.new_lines(&team.org, &team.team, left_out) {
            (self.log)(&format!("agency: {line}"));
        }
    }

    /// The definition handed with `view`: the latest one offered for the org, as long as it is that org's.
    ///
    /// It is passed with every `view` (about 9 KB, every 30 seconds for a team). When a definition grows past 100 KB,
    /// pass it only when its version changes (agency#2834).
    fn definition_for(&self, org: &Id) -> Option<Box<HandedDefinition>> {
        let held = self.definitions.lock().ok()?;
        let definition = held
            .get(org)
            .filter(|definition| &definition.body.org == org)?;
        Some(Box::new(HandedDefinition(SignedOrg::clone(definition))))
    }

    /// The figures handed with `view`: the ones last offered for the team, and only to a runtime that lists `figures`.
    fn figures_for(
        &self,
        team: &HostedTeam,
        described: &Describe,
    ) -> (Option<String>, Option<Vec<KpiFigure>>) {
        if !described.takes_figures() {
            return (None, None);
        }
        let held = self.figures.lock().ok();
        match held
            .as_ref()
            .and_then(|held| held.get(&(team.org.clone(), team.team.clone())))
        {
            Some((as_of, figures)) => (Some(as_of.clone()), Some(figures.clone())),
            None => (None, None),
        }
    }

    /// The teams below that need members, handed with `view`: the ones last offered for the team, and only to a runtime that lists
    /// `needsMembersBelow`. Nothing when none was offered or the list is empty.
    fn needs_below_for(&self, team: &HostedTeam, described: &Describe) -> Option<OfferedNeeds> {
        if !described.takes_needs_below() {
            return None;
        }
        let held = self.needs_below.lock().ok()?;
        held.get(&(team.org.clone(), team.team.clone()))
            .filter(|below| !below.is_empty())
            .cloned()
    }

    /// The tickets worked on elsewhere, handed with `view`: the ones last offered for the team, and only to a runtime that lists
    /// `ticketsElsewhere`. Nothing when none was offered or the list is empty.
    fn elsewhere_for(&self, team: &HostedTeam, described: &Describe) -> Option<OfferedElsewhere> {
        if !described.takes_tickets_elsewhere() {
            return None;
        }
        let held = self.elsewhere.lock().ok()?;
        held.get(&(team.org.clone(), team.team.clone()))
            .filter(|elsewhere| !elsewhere.tickets.is_empty())
            .cloned()
    }

    /// One run of the team's view, checked.
    async fn run_view(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        self.run_view_within(team, TIMEOUT).await
    }

    /// `run_view`, waiting at most `timeout` for the run.
    async fn run_view_within(
        &self,
        team: &HostedTeam,
        timeout: Duration,
    ) -> Result<TeamView, RuntimeError> {
        let result = async {
            let described = self.ensure_described(team, |_| true).await?;
            let (as_of, figures) = self.figures_for(team, &described);
            let word = NodeWord {
                as_of,
                figures,
                below: self.needs_below_for(team, &described),
                elsewhere: self.elsewhere_for(team, &described),
            };
            let call_with = |word: NodeWord| {
                let (tickets_elsewhere, tickets_elsewhere_left_out) = wire_of(word.elsewhere);
                request(
                    team,
                    RuntimeCall::View {
                        team_turn: true,
                        definition: self.definition_for(&team.org),
                        as_of: word.as_of,
                        figures: word.figures,
                        needs_members_below: word.below,
                        tickets_elsewhere,
                        tickets_elsewhere_left_out,
                    },
                )
            };
            // Every view to a runtime that asks for a proof carries one, a view with none of the node's word too: the runtime takes
            // a list, or that there is none, from a proved call alone, so that a list that has emptied is dropped at this view. A
            // view that cannot be proved is sent without the node's word: the team's view does not wait on a number or on a list.
            let view: TeamView = match self.prover_for(&described) {
                Some(prover) => match prover.input(&call_with(word)) {
                    Ok(input) => call_input_within(&team.runtime, input, timeout).await?,
                    Err(_) => {
                        call_within(&team.runtime, &call_with(NodeWord::default()), timeout).await?
                    }
                },
                None => call_within(&team.runtime, &call_with(word), timeout).await?,
            };
            let (view, left_out) = check_view(view, &team.org, &team.team).map_err(untaken)?;
            self.note_left_out(team, &left_out);
            Ok(view)
        }
        .await;
        self.observe(team, &result);
        result
    }

    /// One run of the team's `activity` op, if the runtime lists it: 404 without running the command
    /// otherwise.
    async fn read_activity(
        &self,
        team: &HostedTeam,
        since: &Timestamp,
        limit: u32,
    ) -> Result<Activity, RuntimeError> {
        if !self.lists_op(team, ACTIVITY_OP).await? {
            return Err(RuntimeError {
                status: 404,
                message: "the team runtime does not report activity".into(),
            });
        }
        let call_with = RuntimeCall::Activity {
            since: since.clone(),
            limit,
        };
        let result = call(&team.runtime, &request(team, call_with)).await;
        self.observe(team, &result);
        result
    }

    /// Whether `describe` lists the message ops, and the runtime's `talkSettings` when it lists that op: never cached,
    /// since `agency talk-check` asks it once, as it is now.
    async fn run_talk_setup(&self, team: &HostedTeam) -> Result<TalkSetup, RuntimeError> {
        let run = async {
            let described = self
                .ensure_described(team, Describe::takes_messages)
                .await?;
            let report = if described.supports(TALK_SETTINGS_OP) {
                Some(call(&team.runtime, &request(team, RuntimeCall::TalkSettings)).await?)
            } else {
                None
            };
            Ok(TalkSetup {
                takes_messages: described.takes_messages(),
                report,
            })
        };
        let result = run.await;
        self.observe(team, &result);
        result
    }

    /// One run of the team's `tickets` op, if the runtime lists it (404 without running the command
    /// otherwise): checked as the team's own answer and made printable before it is kept.
    async fn run_tickets(&self, team: &HostedTeam) -> Result<Tickets, RuntimeError> {
        if !self.lists_op(team, TICKETS_OP).await? {
            return Err(RuntimeError {
                status: 404,
                message: "the team runtime does not report tickets".into(),
            });
        }
        let run = async {
            let tickets: Tickets =
                call(&team.runtime, &request(team, RuntimeCall::Tickets)).await?;
            tickets
                .check(&team.org, &team.team)
                .map_err(|message| unavailable(format!("the team runtime {message}")))?;
            Ok(tickets.settled().printable())
        };
        let result = run.await;
        self.observe(team, &result);
        result
    }

    /// Notes how a call went and logs a change: a failure (the command could not run, did not answer
    /// in time, or answered 5xx) that is new or differs from the last, or the first answer after one.
    /// A runtime's 4xx is an answer: it refuses a request, it does not fail. Every view, decision, and
    /// usage read goes through here, so the log says when a team stops working without a line per call.
    /// Only a call that ran the team's command is noted: the 404 of an op the runtime does not list is
    /// made up here, so it is returned before this is reached.
    fn observe<T>(&self, team: &HostedTeam, result: &Result<T, RuntimeError>) {
        let failure = match result {
            Err(error) if error.status >= 500 => Some(error.message.clone()),
            _ => None,
        };
        let Ok(mut health) = self.health.lock() else {
            return;
        };
        let key = (team.org.clone(), team.team.clone());
        let before = health.insert(key, failure.clone());
        let name = format!("{}/{}", team.org, team.team);
        match (before, failure) {
            (Some(Some(was)), Some(now)) if was == now => {}
            (_, Some(now)) => {
                (self.log)(&format!(
                    "agency: team {name}: the team runtime fails: {now}"
                ));
                if names_a_missing_command(&now) {
                    (self.log)(&format!(
                        "agency: team {name}: a command the team runtime runs was not found: put its directory on the PATH of the launchd agent or the systemd unit (docs/install.md, \"Run it with launchd\")"
                    ));
                }
            }
            (Some(Some(_)), None) => (self.log)(&format!(
                "agency: team {name}: the team runtime answers again"
            )),
            _ => {}
        }
    }
}

/// `view` without the requests whose turn is the team's: what every reader but an agent's tools reads, so that an
/// answered request leaves the owner's inbox, the desk and the push as it did before runtimes listed both turns.
fn addressees_turn(view: TeamView) -> TeamView {
    TeamView {
        requests: view
            .requests
            .into_iter()
            .filter(Request::waits_for_addressee)
            .collect(),
        ..view
    }
}

fn view_run(inner: &Arc<Inner>, team: &HostedTeam) -> Run<TeamView> {
    let (inner, team) = (inner.clone(), team.clone());
    Arc::new(move || {
        let (inner, team) = (inner.clone(), team.clone());
        Box::pin(async move { inner.run_view(&team).await })
    })
}

fn tickets_run(inner: &Arc<Inner>, team: &HostedTeam) -> Run<Tickets> {
    let (inner, team) = (inner.clone(), team.clone());
    Arc::new(move || {
        let (inner, team) = (inner.clone(), team.clone());
        Box::pin(async move { inner.run_tickets(&team).await })
    })
}

/// A run of the window of a team's activity that starts at `start`, at the largest limit.
fn window_run(inner: &Arc<Inner>, team: &HostedTeam, start: clock::OffsetDateTime) -> Run<Window> {
    let (inner, team) = (inner.clone(), team.clone());
    Arc::new(move || {
        let (inner, team) = (inner.clone(), team.clone());
        Box::pin(async move {
            let since = Timestamp::parse(&clock::format(start)).map_err(|error| RuntimeError {
                status: 500,
                message: error.to_string(),
            })?;
            let activity = inner.read_activity(&team, &since, MAX_LIMIT).await?;
            Ok(Window {
                since: start,
                activity,
            })
        })
    })
}

mod agent_ops;
mod described;
mod node_ops;
mod node_proof;
use agent_ops::Written;
pub use described::DescribeAgain;
use described::{listing, Descriptions};
pub use node_proof::NodeProver;

#[async_trait]
impl TeamRuntime for CommandRuntime {
    fn offer_definition(&self, definition: Arc<SignedOrg>) {
        let org = definition.body.org.clone();
        if let Ok(mut held) = self.inner.definitions.lock() {
            held.insert(org, definition);
        }
    }

    fn offer_figures(&self, team: &HostedTeam, as_of: String, figures: Vec<KpiFigure>) {
        if let Ok(mut held) = self.inner.figures.lock() {
            held.insert((team.org.clone(), team.team.clone()), (as_of, figures));
        }
    }

    fn offer_needs_below(&self, team: &HostedTeam, below: Vec<agency_proto::needs::NeedsBelow>) {
        if let Ok(mut held) = self.inner.needs_below.lock() {
            held.insert((team.org.clone(), team.team.clone()), below);
        }
    }

    async fn takes_needs_below(&self, team: &HostedTeam) -> bool {
        match self.inner.ensure_described(team, |_| true).await {
            Ok(described) => described.takes_needs_below(),
            Err(_) => false,
        }
    }

    fn offer_tickets_elsewhere(&self, team: &HostedTeam, elsewhere: OfferedElsewhere) {
        if let Ok(mut held) = self.inner.elsewhere.lock() {
            held.insert((team.org.clone(), team.team.clone()), elsewhere);
        }
    }

    async fn takes_tickets_elsewhere(&self, team: &HostedTeam) -> bool {
        match self.inner.ensure_described(team, |_| true).await {
            Ok(described) => described.takes_tickets_elsewhere(),
            Err(_) => false,
        }
    }

    /// The team's TeamView, from memory when there is a usable one (see `Swr`). A view of another team is
    /// refused.
    async fn view(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        self.view_with_team_turn(team).await.map(addressees_turn)
    }

    /// The view as the runtime answered it, asked with `teamTurn`: the one kept, which `view` cuts to the
    /// addressee's turn for every other reader.
    async fn view_with_team_turn(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        self.inner
            .views
            .get(team, view_run(&self.inner, team))
            .await
    }

    async fn view_anew(&self, team: &HostedTeam) -> Result<TeamView, RuntimeError> {
        self.inner
            .views
            .get_anew(team, view_run(&self.inner, team))
            .await
    }

    async fn decide(
        &self,
        team: &HostedTeam,
        decision: RuntimeDecision,
    ) -> Result<(), RuntimeError> {
        if !decision.kind.answers_a_request() {
            // Every other kind has an op of its own; a harness reads `decide` only for answers and judgments.
            return Err(RuntimeError {
                status: 400,
                message: "only an answer or a judgement is a decision of `decide`".into(),
            });
        }
        let started = Instant::now();
        let result = async {
            self.inner.ensure_described(team, |_| true).await?;
            let _: Decided = call(
                &team.runtime,
                &request(team, RuntimeCall::Decide { decision }),
            )
            .await?;
            Ok(())
        }
        .await;
        self.inner
            .views
            .invalidate_and_refresh(team, view_run(&self.inner, team));
        self.inner.observe(team, &result);
        self.inner.record_call("runtime decide", started, &result);
        result
    }

    /// Called only if the runtime listed `tokenUsage` in `describe`; otherwise 404.
    async fn token_usage(&self, team: &HostedTeam, days: u32) -> Result<TokenUsage, RuntimeError> {
        // Noted where the command ran, not where an answer is read: a kept one is not a run.
        let run = async {
            if !self.inner.lists_op(team, TOKEN_USAGE_OP).await? {
                return Err(RuntimeError {
                    status: 404,
                    message: "the team runtime does not report token usage".into(),
                });
            }
            let result = call(
                &team.runtime,
                &request(team, RuntimeCall::TokenUsage { days }),
            )
            .await;
            self.inner.observe(team, &result);
            result
        };
        self.inner.usage.get(team, days, run).await
    }

    /// Called only if the runtime listed `members` in `describe`; otherwise 404. Who runs now is not kept: each read
    /// asks the runtime.
    async fn members(&self, team: &HostedTeam) -> Result<RuntimeMembers, RuntimeError> {
        if !self.inner.lists_op(team, MEMBERS_OP).await? {
            return Err(RuntimeError {
                status: 404,
                message: "the team runtime does not report its members".into(),
            });
        }
        let result = call(&team.runtime, &request(team, RuntimeCall::Members)).await;
        self.inner.observe(team, &result);
        result
    }

    /// Called only if the runtime lists `applySettings` in `describe`; otherwise 404 without running the command. The
    /// answer is not kept: the node hands settings only when they change, and keeps what the harness said itself.
    async fn apply_settings(
        &self,
        team: &HostedTeam,
        settings: ApplySettings,
    ) -> Result<SettingsApplied, RuntimeError> {
        if !self.inner.lists_op(team, APPLY_SETTINGS_OP).await? {
            return Err(agency_core::ports::not_offered(APPLY_SETTINGS_OP));
        }
        let call_with = RuntimeCall::ApplySettings(Box::new(settings));
        let result = call(&team.runtime, &request(team, call_with)).await;
        self.inner.observe(team, &result);
        result
    }

    /// Called only if the runtime listed `participantMetrics` in `describe`; otherwise 404. Kept for each
    /// range and time zone, like usage.
    async fn participant_metrics(
        &self,
        team: &HostedTeam,
        days: u32,
        utc_offset_minutes: i32,
    ) -> Result<ParticipantMetrics, RuntimeError> {
        let run = async {
            if !self.inner.lists_op(team, PARTICIPANT_METRICS_OP).await? {
                return Err(RuntimeError {
                    status: 404,
                    message: "the team runtime does not report participant metrics".into(),
                });
            }
            let asked = RuntimeCall::ParticipantMetrics {
                days,
                utc_offset_minutes: Some(utc_offset_minutes),
            };
            let result = call(&team.runtime, &request(team, asked)).await;
            self.inner.observe(team, &result);
            result
        };
        // The range and the time zone make one key: a time zone is at most 1560 minutes wide.
        let variant = days * 2048 + u32::try_from(utc_offset_minutes + 720).unwrap_or(0);
        self.inner.participants.get(team, variant, run).await
    }

    /// Called only if the runtime listed `activity` in `describe`; otherwise 404. Readers share one window
    /// of the team's activity, served from memory and refreshed in the background, each cut to its own
    /// `since` and `limit`.
    async fn activity(
        &self,
        team: &HostedTeam,
        since: &Timestamp,
        limit: u32,
    ) -> Result<Activity, RuntimeError> {
        let Some(wanted) = clock::parse(since.as_str()) else {
            return self.inner.read_activity(team, since, limit).await;
        };
        let start = wanted - clock::Duration::minutes(ACTIVITY_MARGIN_MINUTES);
        let window = self
            .inner
            .activity
            .get(team, window_run(&self.inner, team, start))
            .await?;
        match window.answer(since, limit) {
            Some(answer) => Ok(answer),
            None => self.inner.read_activity(team, since, limit).await,
        }
    }

    /// Called only if the runtime listed `prioritize` in `describe`; otherwise 404 without running the command.
    /// The team's kept tickets are dropped and read again, whatever the answer, as `decide` does for views.
    async fn prioritize(
        &self,
        team: &HostedTeam,
        target: &str,
        priority: PriorityChoice,
        by: &Id,
        by_participant: Option<&str>,
    ) -> Result<(), RuntimeError> {
        let started = Instant::now();
        let result = async {
            let described = self.inner.described(team, listing(PRIORITIZE_OP)).await?;
            if !described.supports(PRIORITIZE_OP) {
                return Err(RuntimeError {
                    status: 404,
                    message: "the team runtime does not take priorities".into(),
                });
            }
            let call_with = RuntimeCall::Prioritize {
                target: target.to_owned(),
                priority,
                by: by.clone(),
                by_participant: by_participant.map(str::to_owned),
            };
            let sent = call_changing_work::<Decided>(
                &team.runtime,
                &request(team, call_with),
                self.inner.prover_for(&described),
            )
            .await
            .map(|_| ());
            self.inner.observe(team, &sent);
            sent
        }
        .await;
        self.inner
            .tickets
            .invalidate_and_refresh(team, tickets_run(&self.inner, team));
        self.inner
            .record_call("runtime prioritize", started, &result);
        result
    }

    /// Called only if the runtime listed the change's op in `describe`; otherwise 404 without running the command.
    /// The team's kept tickets and view are dropped and read again, whatever the answer, so that the tickets
    /// answer and the work answer both show the change.
    async fn change_task(&self, team: &HostedTeam, change: TaskChange) -> Result<(), RuntimeError> {
        let started = Instant::now();
        let op = change.op();
        let result = async {
            let described = self.inner.described(team, listing(op)).await?;
            if !described.supports(op) {
                return Err(agency_core::ports::not_offered(op));
            }
            let sent = call_changing_work::<Decided>(
                &team.runtime,
                &request(team, RuntimeCall::from(change)),
                self.inner.prover_for(&described),
            )
            .await
            .map(|_| ());
            self.inner.observe(team, &sent);
            sent
        }
        .await;
        self.inner
            .tickets
            .invalidate_and_refresh(team, tickets_run(&self.inner, team));
        self.inner
            .views
            .invalidate_and_refresh(team, view_run(&self.inner, team));
        let call = if op == SET_STATUS_OP {
            "runtime setStatus"
        } else {
            "runtime assign"
        };
        self.inner.record_call(call, started, &result);
        result
    }

    /// Called only if the runtime listed `moveTicket` in `describe`; otherwise 404 without running the command. The
    /// team's kept tickets are dropped and read again, whatever the answer, as for `prioritize`.
    async fn move_ticket(
        &self,
        team: &HostedTeam,
        from: &str,
        target: &str,
        status: WorkStatus,
    ) -> Result<(), RuntimeError> {
        let started = Instant::now();
        let result = async {
            let described = self.inner.described(team, listing(MOVE_TICKET_OP)).await?;
            if !described.supports(MOVE_TICKET_OP) {
                return Err(agency_core::ports::not_offered(MOVE_TICKET_OP));
            }
            let call_with = RuntimeCall::MoveTicket {
                target: target.to_owned(),
                status,
                from: from.to_owned(),
            };
            let sent = call_changing_work::<Decided>(
                &team.runtime,
                &request(team, call_with),
                self.inner.prover_for(&described),
            )
            .await
            .map(|_| ());
            self.inner.observe(team, &sent);
            sent
        }
        .await;
        self.inner
            .tickets
            .invalidate_and_refresh(team, tickets_run(&self.inner, team));
        self.inner
            .record_call("runtime moveTicket", started, &result);
        result
    }

    /// Called only if the runtime listed `createTicket` in `describe`; otherwise 404 without running the command.
    /// The team's kept tickets are dropped and read again, whatever the answer, as for `prioritize`. The reference
    /// it answers is checked as a ticket's `ref` is: a runtime's answer that is not one is no success.
    async fn create_ticket(
        &self,
        team: &HostedTeam,
        ticket: NewTicket,
    ) -> Result<TicketCreated, RuntimeError> {
        let started = Instant::now();
        let result = async {
            let described = self
                .inner
                .described(team, listing(CREATE_TICKET_OP))
                .await?;
            if !described.supports(CREATE_TICKET_OP) {
                return Err(RuntimeError {
                    status: 404,
                    message: "the team runtime does not take new tickets".into(),
                });
            }
            let sent = call_changing_work::<TicketCreated>(
                &team.runtime,
                &request(team, RuntimeCall::CreateTicket(ticket)),
                self.inner.prover_for(&described),
            )
            .await;
            self.inner.observe(team, &sent);
            let created = sent?;
            if !is_usable_ref(&created.reference) {
                return Err(RuntimeError {
                    status: 503,
                    message: "the team runtime answered with a ref that is not usable".into(),
                });
            }
            Ok(created)
        }
        .await;
        self.inner
            .tickets
            .invalidate_and_refresh(team, tickets_run(&self.inner, team));
        self.inner
            .record_call("runtime createTicket", started, &result);
        result
    }

    /// Called only if the runtime listed `ask` in `describe`; otherwise 404 without running the command.
    async fn ask(&self, team: &HostedTeam, from: &str, ask: Ask) -> Result<Asked, RuntimeError> {
        let written = Written::Ask {
            from: from.to_owned(),
            title: ask.title.clone(),
            context: ask.context.clone(),
        };
        let call_with = RuntimeCall::Ask {
            from: from.to_owned(),
            ask,
            write_id: None,
        };
        self.agent_write(team, ASK_OP, call_with, Some(written))
            .await
    }

    /// Called only if the runtime listed `reply` in `describe`; otherwise 404 without running the command.
    async fn reply(
        &self,
        team: &HostedTeam,
        from: &str,
        reply: AgentReply,
    ) -> Result<(), RuntimeError> {
        let written = Written::Reply {
            request: reply.request.clone(),
            from: from.to_owned(),
            text: reply.text.clone(),
        };
        let call_with = RuntimeCall::Reply {
            request: reply.request,
            from: from.to_owned(),
            text: reply.text,
            write_id: None,
        };
        self.agent_write::<Decided>(team, REPLY_OP, call_with, Some(written))
            .await
            .map(|_| ())
    }

    /// Called only if the runtime listed `close` in `describe`; otherwise 404 without running the command.
    async fn close(
        &self,
        team: &HostedTeam,
        from: &str,
        close: AgentClose,
    ) -> Result<(), RuntimeError> {
        let written = Written::Close {
            request: close.request.clone(),
        };
        let call_with = RuntimeCall::Close {
            request: close.request,
            from: from.to_owned(),
            note: close.note,
            write_id: None,
        };
        self.agent_write::<Decided>(team, CLOSE_OP, call_with, Some(written))
            .await
            .map(|_| ())
    }

    async fn described(&self, team: &HostedTeam) -> Result<Describe, RuntimeError> {
        let wants = |one: &Describe| one.supports(ASK_OP) && one.supports(CLOSE_OP);
        self.inner.described(team, wants).await
    }

    async fn described_now(&self, team: &HostedTeam) -> Result<Describe, RuntimeError> {
        self.inner.described_now(team).await
    }

    async fn node_ask(
        &self,
        team: &HostedTeam,
        from: &str,
        ask: Ask,
        write_id: Option<WriteId>,
    ) -> Result<Asked, NodeWriteError> {
        let call_with = RuntimeCall::Ask {
            from: from.to_owned(),
            ask,
            write_id: None,
        };
        self.node_write(team, ASK_OP, call_with, write_id).await
    }

    async fn node_close(
        &self,
        team: &HostedTeam,
        from: &str,
        close: AgentClose,
        write_id: Option<WriteId>,
    ) -> Result<(), NodeWriteError> {
        let call_with = RuntimeCall::Close {
            request: close.request,
            from: from.to_owned(),
            note: close.note,
            write_id: None,
        };
        self.node_write::<Decided>(team, CLOSE_OP, call_with, write_id)
            .await
            .map(|_| ())
    }

    /// Called only if the runtime listed `talkReply` in `describe`; otherwise 404 without running the command.
    async fn talk_reply(
        &self,
        team: &HostedTeam,
        from: &str,
        reply: AgentTalkReply,
    ) -> Result<TalkReplied, RuntimeError> {
        let written = Written::TalkReply {
            in_reply_to: reply.in_reply_to.clone(),
            text: reply.text.clone(),
        };
        let call_with = RuntimeCall::TalkReply {
            in_reply_to: reply.in_reply_to,
            from: from.to_owned(),
            text: reply.text,
            write_id: None,
        };
        self.agent_write(team, TALK_REPLY_OP, call_with, Some(written))
            .await
    }

    /// Called only if the runtime listed `agentMessage` in `describe`; otherwise 404 without running the command.
    async fn agent_message(
        &self,
        team: &HostedTeam,
        message: RuntimeMessageFromAgent,
    ) -> Result<(), RuntimeError> {
        let call_with = RuntimeCall::AgentMessage(Box::new(message));
        // A message to another agent is queued and told again by the node, so it is never run twice by a retry here.
        self.agent_write::<Decided>(team, AGENT_MESSAGE_OP, call_with, None)
            .await
            .map(|_| ())
    }

    /// Asked at each call, for `agency talk-check`: a `talkSettings` answer only when `describe` lists the op.
    async fn talk_setup(&self, team: &HostedTeam) -> Result<TalkSetup, RuntimeError> {
        self.inner.run_talk_setup(team).await
    }

    /// Called only if the runtime listed `tickets` in `describe`; otherwise 404. Served from memory and
    /// refreshed in the background (see `Swr`); an answer of another team or beyond the limits is refused.
    async fn tickets(&self, team: &HostedTeam) -> Result<Tickets, RuntimeError> {
        self.inner
            .tickets
            .get(team, tickets_run(&self.inner, team))
            .await
    }

    /// Called only if the runtime lists both `message` and `conversation` in `describe`; otherwise 404 without
    /// running the command. The node's timing wrapper (`metrics::calls`) times it, as it times `tickets`.
    async fn message(
        &self,
        team: &HostedTeam,
        message: RuntimeMessage,
    ) -> Result<(), RuntimeError> {
        self.takes_messages(team).await.map_err(not_given)?;
        let result = async {
            let call_with = RuntimeCall::Message(Box::new(message));
            let _: Decided = call(&team.runtime, &request(team, call_with)).await?;
            Ok(())
        }
        .await;
        self.inner.observe(team, &result);
        result
    }

    /// Called only if the runtime lists both ops; otherwise 404. The answer is checked before anything of it is
    /// passed on: one that fails is a 503, whole, with no word of the runtime's text.
    async fn conversation(
        &self,
        team: &HostedTeam,
        after: Option<String>,
        limit: u32,
        wait_seconds: u32,
    ) -> Result<ConversationFeed, RuntimeError> {
        self.takes_messages(team).await?;
        let result = async {
            // The limit the call is made with is the one the answer is checked against.
            let limit = limit.clamp(1, MAX_FEED_LIMIT);
            let call_with = RuntimeCall::conversation(after, limit, wait_seconds);
            let feed: ConversationFeed = call(&team.runtime, &request(team, call_with)).await?;
            // The reason names the runtime's own ids and kinds, so it is not passed on: a caller is told only that
            // the answer was malformed.
            feed.check(&team.org, &team.team, limit)
                .map_err(|_| RuntimeError {
                    status: 503,
                    message: MALFORMED_CONVERSATION.into(),
                })?;
            Ok(feed)
        }
        .await;
        self.inner.observe(team, &result);
        result
    }
}

/// What a caller is told of a `conversation` answer that does not check out: nothing of the runtime's words.
pub const MALFORMED_CONVERSATION: &str = "the team runtime answered a malformed conversation";

impl CommandRuntime {
    /// Whether the team's runtime takes messages; a 404 that names it when it does not.
    async fn takes_messages(&self, team: &HostedTeam) -> Result<(), RuntimeError> {
        if self
            .inner
            .described(team, Describe::takes_messages)
            .await?
            .takes_messages()
        {
            return Ok(());
        }
        Err(RuntimeError {
            status: 404,
            message: "the team runtime takes no messages".into(),
        })
    }
}

/// The failure of the question before a call: the call itself was not made, however the question ended.
fn not_given(error: RuntimeError) -> RuntimeError {
    match error.may_have_acted() {
        true => unavailable(format!("the message was not given: {}", error.message)),
        false => error,
    }
}

/// Whether a reference a runtime gave for a ticket it made is one a ticket may have (docs/protocol.md, "Item
/// references"): 1 to 200 characters, and none that hides or reorders text.
fn is_usable_ref(reference: &str) -> bool {
    !reference.is_empty()
        && reference.chars().count() <= agency_proto::view::limits::NAME
        && !agency_proto::org::has_hidden(reference)
}
