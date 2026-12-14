//! `agency talk-check` (agency#949): the red team's checks before messages to a team's agents are turned on, read on
//! the team's node and changing nothing. Each check passes, fails with what to do, or cannot be made on this node.
//! What needs the file system (the runtime's paths) is handed back for the command to look at.
use agency_proto::talk_settings::{TalkPath, TalkPathKind, TalkSettingsReport};

/// What the runtime says of messages to its agents (`TeamRuntime::talk_setup`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TalkSetup {
    /// Whether `describe` lists both `message` and `conversation`.
    pub takes_messages: bool,
    /// The runtime's `talkSettings` answer; `None` when it does not list that op.
    pub report: Option<TalkSettingsReport>,
}

/// How a check came out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Passed,
    Failed,
    /// Not something this node can check: the words say where it can be.
    NotHere,
    /// A step for the owner to take by hand, which no program can check for them.
    ByHand,
}

/// One check: what it looks at, how it came out, and what it found or what to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    pub what: String,
    pub outcome: Outcome,
    pub says: String,
}

impl Check {
    fn new(what: &str, outcome: Outcome, says: impl Into<String>) -> Self {
        Self {
            what: what.to_owned(),
            outcome,
            says: says.into(),
        }
    }
}

/// The checks, and the harness's paths as this node's configuration gives them, for the command to look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TalkCheck {
    pub checks: Vec<Check>,
    pub paths: Vec<TalkPath>,
}

use crate::config::HostedTeam;
use crate::error::{Error, Result};
use crate::local_reach::is_reached_on_this_machine_only;
use crate::node::Node;
use crate::orgs::{is_root, load};
use crate::peer_about::{peer_origins, peers_of};
use agency_proto::org::{Custody, Device, OrgDefinition, SignedOrg};
use agency_proto::runtime::RuntimeError;
use agency_proto::{Id, PublicKey};

/// The capability a node lists once it takes and forwards messages to agents.
pub const AGENT_MESSAGES: &str = "agentMessages";

/// Runs every check for `team` of `org`, which this node runs, with what the command found of the harness's files.
/// Nothing is changed.
pub async fn run(node: &Node, org: &Id, team: &Id, files: HarnessFiles) -> Result<TalkCheck> {
    let doc = load(node, org)?;
    let hosted = node
        .config()
        .hosted(org, team)
        .cloned()
        .ok_or_else(|| Error::not_found(format!("this node runs no team {team} of org {org}")))?
        .as_defined(Some(&doc.body));
    let mut checks = vec![custody(&hosted, &doc.body), kill_switch(&hosted)];
    checks.extend(by_hand());
    checks.extend(root_key(node, &doc));
    let config = node.config();
    let is_local_only = is_reached_on_this_machine_only(&config.listen, &config.url);
    checks.push(owner_device(&doc.body, &hosted.owner, is_local_only));
    let trusted = node.config().trusted_fingerprint(org).map(str::to_owned);
    let setup = node.runtime().talk_setup(&hosted).await;
    let setup_report = setup.as_ref().ok().and_then(|one| one.report.clone());
    checks.extend(runtime_checks(
        &hosted,
        &doc.body,
        trusted.as_deref(),
        setup,
        &files,
    ));
    checks.extend(versions(node, &doc.body));
    let report = setup_report;
    let paths = paths_to_check(&files, report.as_ref()).0;
    Ok(TalkCheck { checks, paths })
}

/// The rounds the red team's checklist has the owner make once on the live machines, and the guard's restarts: nothing
/// a program can do for them, so they are listed to do by hand.
pub fn by_hand() -> Vec<Check> {
    [
        ("the guard's sessions", "restart every member's session after scrum install, so each has the guard on the file tools"),
        ("one round from the phone", "send one message from the phone: the frame appears in the agent's session with the channel wording, and the reply comes back"),
        ("a held reply", "have the agent reply with a made-up token-shaped string: it shows as held, without its text"),
        ("a browser device", "send one message from a browser: it shows Not delivered with the custody reason, not silence"),
        ("an agent away", "send one message to an agent whose session is away: it shows expired after an hour, and is never delivered late"),
    ]
    .into_iter()
    .map(|(what, says)| Check::new(what, Outcome::ByHand, says))
    .collect()
}

/// The team's `talk`: the org's definition's when it sets it, else this node's, left out (hardware only) or exactly
/// `["hardware"]`.
pub fn custody(hosted: &HostedTeam, definition: &OrgDefinition) -> Check {
    let what = "the team's talk.custody";
    if let Some(set) = definition.talk_custody(&hosted.team) {
        return org_custody(what, &set);
    }
    let Some(talk) = &hosted.talk else {
        return Check::new(
            what,
            Outcome::Passed,
            "left out: only a device whose key the hardware keeps writes",
        );
    };
    if talk.custody.is_empty() {
        let says = "is empty: the owner's messages to this team are off until it lists hardware (agent messages are not: only runtime.talk.enabled false in the harness stops them)";
        return Check::new(what, Outcome::Failed, says);
    }
    if let Err(why) = hosted.talk_custody(None) {
        return Check::new(
            what,
            Outcome::Failed,
            format!("{why}; the owner's messages to this team are off until it is mended"),
        );
    }
    if talk.custody != [Custody::Hardware] {
        return Check::new(
            what,
            Outcome::Failed,
            "lists more than hardware: while agents run as this node's OS user, a browser here keeps its key where they can read it; leave talk out, or set [\"hardware\"]",
        );
    }
    Check::new(what, Outcome::Passed, "[\"hardware\"]")
}

/// The team's `talk` as the org's definition sets it, which the root key signed and checked: only a list that lets more
/// than the hardware write is a finding.
fn org_custody(what: &str, set: &[Custody]) -> Check {
    if set == [Custody::Hardware] {
        return Check::new(what, Outcome::Passed, "set by the org: [\"hardware\"]");
    }
    Check::new(
        what,
        Outcome::Failed,
        "the org lets browsers write: while agents run as this node's OS user, a browser here keeps its key where they can read it; let only the hardware write from the team's screen",
    )
}

/// How messages to this team are stopped at once: a step to try by hand, which nothing here can test.
pub fn kill_switch(hosted: &HostedTeam) -> Check {
    Check::new(
        "the way back",
        Outcome::ByHand,
        format!(
            "set runtime.talk.enabled to false in the harness: it then drops the ops and offers no talkWith, which stops the owner's messages and agent messages alike, with no restart. teams {}/{} talk.custody set to [] in this node's config.json (and a restart) stops only the owner's messages, never agent messages. Try the harness's way once before the first real message",
            hosted.org, hosted.team
        ),
    )
}

/// The root key: kept in the keychain, which asks for presence, and not this node's account key. Only the root's node
/// can say.
pub fn root_key(node: &Node, doc: &SignedOrg) -> Vec<Check> {
    let (keychain, account) = (
        "the root key, in the keychain",
        "the root key, not the account key",
    );
    if !is_root(node, doc) {
        let here = "the root key is on the root's node: run talk-check there";
        return vec![
            Check::new(keychain, Outcome::NotHere, here),
            Check::new(account, Outcome::NotHere, here),
        ];
    }
    let in_keychain = if node.root_keys().needs_presence() {
        Check::new(
            keychain,
            Outcome::Passed,
            "each signature asks for the owner's presence",
        )
    } else if node
        .root_keys()
        .asks_for(&doc.body.org, &doc.body.root.public_key)
    {
        Check::new(
            keychain,
            Outcome::Passed,
            "kept in a file under a passphrase: each signature asks for it",
        )
    } else {
        Check::new(keychain, Outcome::Failed, "kept in files, which sign without asking: set rootKeys to keychain and move the root there (agency root-rotate)")
    };
    let apart = if doc.body.root.public_key == node.key().public() {
        Check::new(account, Outcome::Failed, "the root key is this node's account key: move the root to a key of its own (agency root-rotate)")
    } else {
        Check::new(
            account,
            Outcome::Passed,
            format!("root key {}", doc.body.root.public_key.fingerprint()),
        )
    };
    vec![in_keychain, apart]
}

/// The team's owner has a device whose key the hardware keeps, with its pairing code to compare on the phone. Every
/// device of the owner is listed with where its key is kept: one that says nothing counts as a file key, and the words
/// say so and how to bring it up to date. A node that is reached from this machine only (`is_local_only`) is out of a
/// phone's reach, so the words name the app on this machine instead.
pub fn owner_device(definition: &OrgDefinition, owner: &Id, is_local_only: bool) -> Check {
    let what = "the owner's hardware device";
    let devices = definition
        .member(owner)
        .map(|person| person.devices.clone())
        .unwrap_or_default();
    let hardware: Vec<String> = devices
        .iter()
        .filter(|device| device.custody == Some(Custody::Hardware))
        .map(|device| format!("{} ({})", device.label, device.public_key.pairing_code()))
        .collect();
    let listed = listed_devices(&devices);
    if hardware.is_empty() {
        let unstated: Vec<&str> = devices
            .iter()
            .filter(|device| device.custody.is_none())
            .map(|device| device.label.as_str())
            .collect();
        let again = if unstated.is_empty() {
            String::new()
        } else {
            format!(
                "; {} states no custody, so it counts as a file key: add it again from the app, which states it",
                unstated.join(", ")
            )
        };
        return Check::new(
            what,
            Outcome::Failed,
            format!("{owner} has no device whose key the hardware keeps ({listed}): {}, and compare the pairing code in the root's prompt with {}{again}", how_to_add(is_local_only), where_to_compare(is_local_only)),
        );
    }
    Check::new(
        what,
        Outcome::Passed,
        format!(
            "{}: compare the pairing code {} (devices: {listed})",
            hardware.join(", "),
            if is_local_only {
                "in the app on this machine"
            } else {
                "on the phone"
            }
        ),
    )
}

/// How a hardware device is added: from the phone's app, or, on a node no phone can reach, from the app on this machine.
fn how_to_add(is_local_only: bool) -> &'static str {
    if is_local_only {
        "no phone can reach this node, which is reached from this machine only: add the app on this machine again, with a key the hardware keeps"
    } else {
        "add the phone again from the app"
    }
}

fn where_to_compare(is_local_only: bool) -> &'static str {
    if is_local_only {
        "the app's"
    } else {
        "the phone's"
    }
}

/// Each device with where its key is kept, in the words of the definition (`hardware`, `browser`, `file`), or that it
/// says none.
fn listed_devices(devices: &[Device]) -> String {
    if devices.is_empty() {
        return "no devices".to_owned();
    }
    let one = |device: &Device| match device.custody {
        Some(Custody::Hardware) => format!("{}: hardware", device.label),
        Some(Custody::Browser) => format!("{}: browser", device.label),
        Some(Custody::File) => format!("{}: file", device.label),
        None => format!("{}: not stated, counts as a file key", device.label),
    };
    devices.iter().map(one).collect::<Vec<_>>().join(", ")
}

/// What this node finds of the harness itself, not as the runtime says it (a runtime that answers for another could
/// report anything): where the team's configuration puts its files, and its `config.json`'s `runtime.talk`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HarnessFiles {
    /// The paths the hosted team's configuration gives the harness (its state, `talk/`, `config.json`, socket and the
    /// socket's directory), which the command looks at itself.
    pub paths: Vec<TalkPath>,
    /// `runtime.talk` of the harness's `config.json`, as a report: `Ok(None)` when it has none, and why it could not
    /// be read otherwise.
    pub config: std::result::Result<Option<TalkSettingsReport>, String>,
    /// Whether the team's configuration names the socket (`SCRUM_RUNTIME_SOCKET`): then its place is this node's to
    /// expect, and a runtime that says another fails. When it names none, the harness chooses the place (a private
    /// directory it makes, which it moves on its own rules), and the runtime's own answer is the place; the owner and
    /// mode of the socket and of its directory are checked all the same.
    pub socket_named: bool,
}

/// The paths to check: the ones this node's configuration gives, but for the socket and its directory when the
/// configuration names none, which are the place the runtime says (as long as it says an absolute socket and the
/// directory it is in). What the runtime says that is not so fails; and what it says is checked like what the node
/// expects, by its owner and its mode.
pub fn paths_to_check(
    files: &HarnessFiles,
    report: Option<&TalkSettingsReport>,
) -> (Vec<TalkPath>, Vec<Check>) {
    let kept = || (files.paths.clone(), vec![]);
    let Some(report) = report.filter(|_| !files.socket_named) else {
        return kept();
    };
    let said = |what: &str, kind: TalkPathKind| {
        report
            .paths
            .iter()
            .find(|one| one.what == what && one.kind == kind)
    };
    let (Some(socket), Some(directory)) = (
        said("socket", TalkPathKind::Socket),
        said("socketDir", TalkPathKind::Dir),
    ) else {
        return kept();
    };
    let (socket_path, directory_path) = (
        std::path::Path::new(&socket.path),
        std::path::Path::new(&directory.path),
    );
    if !socket_path.is_absolute() || !directory_path.is_absolute() {
        return kept();
    }
    if socket_path.parent() != Some(directory_path) {
        let says = format!(
            "the runtime says its socket is {} and the directory it is in {}, which is not the socket's own",
            socket.path, directory.path
        );
        let mut paths = files.paths.clone();
        paths.retain(|one| one.what != "socket" && one.what != "socketDir");
        return (
            paths,
            vec![Check::new(
                "the runtime's socket and its directory",
                Outcome::Failed,
                says,
            )],
        );
    }
    let mut paths = files.paths.clone();
    for one in &mut paths {
        match one.what.as_str() {
            "socket" => one.path.clone_from(&socket.path),
            "socketDir" => one.path.clone_from(&directory.path),
            _ => {}
        }
    }
    (paths, vec![])
}

/// What the runtime says and what its files say, against each other, the team this node runs and the root this node
/// trusts.
pub fn runtime_checks(
    hosted: &HostedTeam,
    definition: &OrgDefinition,
    trusted: Option<&str>,
    setup: std::result::Result<TalkSetup, RuntimeError>,
    files: &HarnessFiles,
) -> Vec<Check> {
    let pinned = Pins {
        hosted,
        definition,
        trusted,
    };
    let report = setup.as_ref().ok().and_then(|setup| setup.report.as_ref());
    let (paths, extra) = paths_to_check(files, report);
    let mut checks = from_the_runtime(&pinned, setup.as_ref(), &paths);
    checks.extend(extra);
    let file = match &files.config {
        Err(why) => {
            let says = format!("cannot be read: {why}");
            checks.push(Check::new(
                "the harness's config.json",
                Outcome::Failed,
                says,
            ));
            return checks;
        }
        Ok(None) => {
            let says = "has no runtime.talk that parses: the harness takes no message";
            checks.push(Check::new(
                "the harness's config.json",
                Outcome::Failed,
                says,
            ));
            return checks;
        }
        Ok(Some(file)) => file,
    };
    let answered = setup.ok().and_then(|setup| setup.report);
    let file_checks = pinned.of(file, "config.json");
    // Without the runtime's answer, nothing says the harness reads this file as it is read here (an older harness may
    // read it otherwise): a pin that holds is not yet a pass. One that does not hold fails all the same.
    checks.extend(file_checks.into_iter().map(|one| match (&answered, one.outcome) {
        (None, Outcome::Passed) => Check {
            outcome: Outcome::NotHere,
            says: format!("{}, but the runtime gives no talkSettings to say it reads the file so (update the harness)", one.says),
            ..one
        },
        _ => one,
    }));
    checks.push(agreement(answered.as_ref(), file));
    checks
}

/// What the team runtime answers: its ops, its `talkSettings` against the pins, and the paths it names against the ones
/// this node's configuration gives it.
fn from_the_runtime(
    pinned: &Pins,
    setup: std::result::Result<&TalkSetup, &RuntimeError>,
    expected: &[TalkPath],
) -> Vec<Check> {
    let setup = match setup {
        Ok(setup) => setup,
        Err(error) => {
            let says = format!(
                "the team's runtime did not answer ({}): {}",
                error.status, error.message
            );
            return vec![Check::new("the runtime", Outcome::Failed, says)];
        }
    };
    let ops = if setup.takes_messages {
        Check::new(
            "the runtime's ops",
            Outcome::Passed,
            "describe lists message and conversation",
        )
    } else {
        let says = "describe does not list message and conversation: talk is off in the runtime, or its runtime.talk does not parse";
        Check::new("the runtime's ops", Outcome::Failed, says)
    };
    let Some(report) = &setup.report else {
        // An older harness answers nothing of its setting: nothing here can pass for it, so it fails until it is updated.
        let says = "the runtime does not report talkSettings: update the harness, since nothing it reads can be confirmed until then";
        return vec![
            ops,
            Check::new("the runtime's answer", Outcome::Failed, says),
        ];
    };
    let mut checks = vec![ops];
    checks.extend(pinned.of(report, "the runtime's answer"));
    checks.extend(same_paths(&report.paths, expected));
    checks
}

/// The paths the runtime names are the ones this node's configuration gives it, each of them.
fn same_paths(reported: &[TalkPath], expected: &[TalkPath]) -> Vec<Check> {
    let one_path = |one: &TalkPath| {
        let what = format!("the runtime's {} path", one.what);
        match reported.iter().find(|said| said.what == one.what) {
            Some(said) if said.path == one.path && said.kind == one.kind => {
                Check::new(&what, Outcome::Passed, one.path.clone())
            }
            Some(said) => {
                let says = format!(
                    "the runtime says {}, and this node's configuration puts it at {}: the runtime that answered may not be this team's",
                    said.path, one.path
                );
                Check::new(&what, Outcome::Failed, says)
            }
            // A harness before `writeId` has no store of records, and says none: nothing to check, not a failure.
            None if one.what == "writes" => Check::new(
                &what,
                Outcome::NotHere,
                "the runtime does not report a store of writeId records (a harness before writeId)",
            ),
            None => Check::new(
                &what,
                Outcome::Failed,
                "the runtime does not say where it is",
            ),
        }
    };
    expected.iter().map(one_path).collect()
}

/// The runtime's answer and its `config.json` say the same.
fn agreement(answered: Option<&TalkSettingsReport>, file: &TalkSettingsReport) -> Check {
    let what = "the runtime's answer and its config.json";
    let Some(answered) = answered else {
        return Check::new(
            what,
            Outcome::NotHere,
            "the runtime gave no answer to compare",
        );
    };
    let fields = |one: &TalkSettingsReport| {
        let pins = (
            one.root_key.clone(),
            one.owner.clone(),
            one.org.clone(),
            one.team.clone(),
        );
        (one.enabled, pins, one.custody.clone())
    };
    if fields(answered) == fields(file) {
        Check::new(what, Outcome::Passed, "the same")
    } else {
        let says = "differ: the runtime that answered is not reading this team's config.json";
        Check::new(what, Outcome::Failed, says)
    }
}

/// What a `runtime.talk` must pin: the team this node runs and the root this node trusts.
struct Pins<'a> {
    hosted: &'a HostedTeam,
    definition: &'a OrgDefinition,
    trusted: Option<&'a str>,
}

impl Pins<'_> {
    /// The checks of `report`, from `source` (the runtime's answer, or `config.json`).
    fn of(&self, report: &TalkSettingsReport, source: &str) -> Vec<Check> {
        let label = |field: &str| format!("runtime.talk.{field} ({source})");
        let enabled = if report.enabled {
            Check::new(&label("enabled"), Outcome::Passed, "true")
        } else {
            Check::new(
                &label("enabled"),
                Outcome::Failed,
                "false: the runtime takes no message",
            )
        };
        let hosted = self.hosted;
        vec![
            enabled,
            self.root(report, &label("rootKey")),
            pin(&label("owner"), report.owner.as_ref(), &hosted.owner),
            pin(&label("org"), report.org.as_ref(), &hosted.org),
            pin(&label("team"), report.team.as_ref(), &hosted.team),
            custody_pin(&label("custody"), &report.custody),
        ]
    }

    /// `rootKey` is the org's current root key, and that key is the one whose fingerprint this node trusts.
    fn root(&self, report: &TalkSettingsReport, what: &str) -> Check {
        let Some(pinned) = report.root_key.as_deref() else {
            return Check::new(
                what,
                Outcome::Failed,
                "not set: set it to the org's root public key",
            );
        };
        let Ok(pinned) = PublicKey::try_from(pinned.to_owned()) else {
            return Check::new(what, Outcome::Failed, "is not a public key");
        };
        let root = &self.definition.root.public_key;
        if &pinned != root {
            let says = format!(
                "pins {}, and the org's root key is {}: set it to the current root key",
                pinned.fingerprint(),
                root.fingerprint()
            );
            return Check::new(what, Outcome::Failed, says);
        }
        if self.trusted != Some(root.fingerprint().as_str()) {
            let says = format!(
                "pins {}, which is not the fingerprint this node trusts for the org",
                root.fingerprint()
            );
            return Check::new(what, Outcome::Failed, says);
        }
        Check::new(
            what,
            Outcome::Passed,
            format!("{}, the root this node trusts", root.fingerprint()),
        )
    }
}

fn pin(what: &str, said: Option<&Id>, expected: &Id) -> Check {
    match said {
        Some(said) if said == expected => Check::new(what, Outcome::Passed, expected.to_string()),
        Some(said) => Check::new(
            what,
            Outcome::Failed,
            format!("is {said}, and this node runs it for {expected}"),
        ),
        None => Check::new(
            what,
            Outcome::Failed,
            format!("not set (or not of the right shape): set it to {expected}"),
        ),
    }
}

fn custody_pin(what: &str, custody: &[String]) -> Check {
    if custody == ["hardware"] {
        Check::new(what, Outcome::Passed, r#"["hardware"]"#)
    } else {
        Check::new(
            what,
            Outcome::Failed,
            format!(r#"is {custody:?}: leave it at ["hardware"]"#),
        )
    }
}

/// This node's release and the org's other nodes' as this node last read them, and whether each lists
/// `agentMessages`.
fn versions(node: &Node, definition: &OrgDefinition) -> Vec<Check> {
    let lists = |capabilities: &[String]| capabilities.iter().any(|one| one == AGENT_MESSAGES);
    let mine = crate::about::this_node();
    let mut checks = vec![listing(
        &format!("this node ({})", node.url()),
        &mine.node,
        lists(&mine.capabilities),
    )];
    let kept = match peers_of(node, &definition.org) {
        Ok(kept) => kept,
        Err(error) => {
            checks.push(Check::new(
                "the org's other nodes",
                Outcome::Failed,
                error.message,
            ));
            return checks;
        }
    };
    for origin in peer_origins(node, definition) {
        let what = format!("node {origin}");
        match kept.get(&origin).and_then(|peer| peer.about.as_ref()) {
            Some(about) => checks.push(listing(&what, &about.node, lists(&about.capabilities))),
            None => checks.push(Check::new(
                &what,
                Outcome::NotHere,
                "never read: run agency sync, then talk-check again",
            )),
        }
    }
    checks
}

fn listing(what: &str, release: &str, is_listed: bool) -> Check {
    if is_listed {
        Check::new(
            what,
            Outcome::Passed,
            format!("{release}, lists {AGENT_MESSAGES}"),
        )
    } else {
        Check::new(what, Outcome::Failed, format!("{release}, does not list {AGENT_MESSAGES}: it is not the release that has all of messages to agents"))
    }
}
