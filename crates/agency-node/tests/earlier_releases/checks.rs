//! What the check reads of a snapshot: everything the node keeps in a data directory, through the node's
//! stores and its Client API, compared with what is on disk.
use super::{bound_readers, counters, later_files, release_book};
use super::{
    file_name, id, json_files, parse_file, recovery_start_of, sorted_entries, stem, taken_of,
    version_of,
};
use agency_adapters::files::DataDir;
use agency_adapters::memory::{ManualClock, MemoryDelivery, MemoryRootKeys, MemoryRuntime};
use agency_core::config::NodeConfig;
use agency_core::ports::{
    AppliedLog, ConfigStore, DecisionLogStore, InviteStore, OrgStore, PushStore, ReplicaStore,
};
use agency_node::Overrides;
use agency_proto::org::{verify_genesis, verify_successor, SignedOrg};
use agency_proto::{EnvelopeId, Id, Kind};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// What a node's data directory holds at its top level, as each release writes it. A name that is not
/// here fails the check, so that a snapshot of a release that writes something new is read too.
const READ_BELOW: &[&str] = &[
    "about",
    "account.key",
    "applied.json",
    // the record of applied decisions, read in later_files
    "audit",
    // read in bound_readers
    "bound-readers.json",
    "cli-device.key",
    "config.json",
    // the lock that config.json is written under: an empty file, with nothing in it to read
    "config.lock",
    // read in counters
    "conversation-reads.json",
    "decisions.json",
    // a count that earlier releases kept of an app handoff that is gone: nothing reads it, and a snapshot that
    // holds it is still a snapshot of a node that is read
    "deprecated-handoffs.json",
    "desk-refresh.json",
    // read by opening the node, which refuses a layout newer than its own
    "format",
    "invites",
    "notified.json",
    "orgs",
    "own-origins.json",
    "push-retries.json",
    // read in release_book
    "releases.json",
    "replicas",
    "runtime-releases.json",
];

/// The versions of one org kept in `orgs/<org>.history/` verify as a chain, and the current definition is
/// the last of them. A node that joined later keeps the chain from the version it joined at, and the first
/// version it kept is checked against its own root key (a snapshot that begins at a version where the root
/// rotated is signed by the previous root and is not covered). Only the names `<digits>.json` and
/// `<digits>.recovery-start.json` and `<digits>.taken.json` are known inside the history, and `orgs/*.json` and `replicas/<org>/` are
/// read as org and team ids: a file of another name there is not read.
fn check_org_chain(store: &dyn OrgStore, data: &Path, org: &Id) -> Result<SignedOrg, String> {
    let history = data.join("orgs").join(format!("{org}.history"));
    let mut chain: Vec<SignedOrg> = Vec::new();
    for path in json_files(&history) {
        if let Some(version) = recovery_start_of(&path) {
            store
                .recovery_started(org, version)
                .ok()
                .flatten()
                .ok_or_else(|| {
                    format!("the recovery start of {org} version {version} does not read")
                })?;
            continue;
        }
        if let Some(version) = taken_of(&path) {
            store
                .version_taken(org, version)
                .ok()
                .flatten()
                .ok_or_else(|| {
                    format!("the note of when {org} version {version} was taken does not read")
                })?;
            continue;
        }
        let version =
            version_of(&path).ok_or_else(|| format!("{}: not a version number", path.display()))?;
        let doc = store
            .load_org_version(org, version)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("version {version} of {org} does not read"))?;
        if doc.body.version != version {
            return Err(format!(
                "{} holds version {}",
                path.display(),
                doc.body.version
            ));
        }
        chain.push(doc);
    }
    let first = chain
        .first()
        .ok_or_else(|| format!("{org} has no history"))?;
    if first.body.version == 1 {
        verify_genesis(first).map_err(|error| format!("{org} version 1: {error}"))?;
    } else if first.signer != first.body.root.account
        || !first.verify(Kind::Org, &first.body.root.public_key)
    {
        return Err(format!(
            "the signature of {org} version {} does not match its root key",
            first.body.version
        ));
    }
    for pair in chain.windows(2) {
        verify_successor(&pair[0], &pair[1])
            .map_err(|error| format!("{org} version {}: {error}", pair[1].body.version))?;
    }
    let current = store
        .load_org(org)
        .unwrap()
        .ok_or_else(|| format!("the current definition of {org} does not read"))?;
    match chain.last() {
        Some(last) if last.digest() == current.digest() => Ok(current),
        _ => Err(format!(
            "the current definition of {org} is not the last version kept"
        )),
    }
}

/// What the node trusts for each org (`trusted` in `config.json`) is the fingerprint of the root key of the
/// org's current definition: a node that takes a rotation moves it to the new key.
fn check_trust(config: &NodeConfig, current: &[SignedOrg]) -> Result<(), String> {
    for doc in current {
        let org = &doc.body.org;
        let trusted = config
            .trusted
            .iter()
            .find(|trusted| &trusted.org == org)
            .ok_or_else(|| format!("the node trusts no root key of {org}"))?;
        if trusted.root_fingerprint != doc.body.root.public_key.fingerprint() {
            return Err(format!(
                "the root key the node trusts for {org} is not the root of its current definition"
            ));
        }
    }
    Ok(())
}

fn check_orgs(store: &dyn OrgStore, data: &Path, config: &NodeConfig) -> Result<(), String> {
    let files: Vec<PathBuf> = json_files(&data.join("orgs"));
    if files.is_empty() {
        return Err("the node holds no org".into());
    }
    let mut current = Vec::new();
    for path in files {
        current.push(check_org_chain(store, data, &id(&stem(&path))?)?);
    }
    check_trust(config, &current)
}

fn check_replicas(store: &dyn ReplicaStore, data: &Path) -> Result<(), String> {
    let replicas = data.join("replicas");
    if !replicas.is_dir() {
        return Ok(());
    }
    for org_dir in sorted_entries(&replicas) {
        for path in json_files(&org_dir) {
            let (org, team) = (id(&file_name(&org_dir))?, id(&stem(&path))?);
            let replica = store
                .load_replica(&org, &team)
                .ok()
                .flatten()
                .ok_or_else(|| format!("the replica of {org}/{team} does not read"))?;
            let view = replica
                .view
                .ok_or_else(|| format!("the replica of {org}/{team} holds no view"))?;
            if view.org != org || view.team != team {
                return Err(format!(
                    "the replica of {org}/{team} holds another team's view"
                ));
            }
        }
    }
    Ok(())
}

fn check_decisions(
    store: &(impl DecisionLogStore + AppliedLog),
    data: &Path,
) -> Result<usize, String> {
    let path = data.join("decisions.json");
    if !path.exists() {
        return Ok(0);
    }
    let written = parse_file(&path)?;
    let written = written.as_array().ok_or("decisions.json is not a list")?;
    let read = store.recent_decisions(usize::MAX).unwrap_or_default();
    if read.len() != written.len() {
        return Err(format!(
            "decisions.json holds {} records and the node reads {}",
            written.len(),
            read.len()
        ));
    }
    let applied = parse_file(&data.join("applied.json"))?;
    for id in applied
        .as_object()
        .ok_or("applied.json is not a map")?
        .keys()
    {
        let id: EnvelopeId = serde_json::from_value(Value::String(id.clone()))
            .map_err(|error| format!("applied.json: {error}"))?;
        if !store.is_applied(&id).map_err(|error| error.to_string())? {
            return Err(format!(
                "applied.json lists {}, which the node does not read",
                id.as_str()
            ));
        }
    }
    Ok(read.len())
}

fn check_invites(store: &dyn InviteStore, data: &Path) -> Result<(), String> {
    for path in json_files(&data.join("invites")) {
        store
            .load_invite(&stem(&path))
            .ok()
            .flatten()
            .ok_or_else(|| format!("the invite {} does not read", file_name(&path)))?;
    }
    Ok(())
}

fn check_push_state(store: &dyn PushStore, data: &Path) -> Result<(), String> {
    if data.join("notified.json").exists() && !matches!(store.notified(), Ok(Some(_))) {
        return Err("notified.json does not read".into());
    }
    if data.join("desk-refresh.json").exists() && !matches!(store.desk_refresh(), Ok(Some(_))) {
        return Err("desk-refresh.json does not read".into());
    }
    Ok(())
}

fn check_nothing_unread(data: &Path) -> Result<(), String> {
    let known: BTreeSet<&str> = READ_BELOW.iter().copied().collect();
    for entry in sorted_entries(data) {
        let name = file_name(&entry);
        let is_empty_dir = entry.is_dir() && sorted_entries(&entry).is_empty();
        if !known.contains(name.as_str()) && !is_empty_dir {
            return Err(format!(
                "{name} is in the data directory and has no check in this test"
            ));
        }
    }
    Ok(())
}

/// The day of the snapshot: the time of the latest org version it kept. The node reads it as its clock, so
/// that nothing it reads depends on how long ago the release was.
fn snapshot_time(data: &Path) -> Result<String, String> {
    let mut latest = String::new();
    for path in json_files(&data.join("orgs")) {
        let doc = parse_file(&path)?;
        let at = doc["body"]["at"]
            .as_str()
            .ok_or_else(|| format!("{} has no time", path.display()))?;
        latest = latest.max(at.to_owned());
    }
    Ok(latest)
}

/// Opens today's node on `data` and reads everything in it, through the node's stores and its Client API.
/// Returns how many decisions it read, or what could not be read.
pub(super) async fn read_everything(data: &Path) -> Result<usize, String> {
    check_nothing_unread(data)?;
    let store = DataDir::new(data.to_owned());
    let config = store
        .load_config()
        .map_err(|error| format!("config.json: {error}"))?;
    let opened = agency_node::open(
        store.clone(),
        Overrides {
            runtime: Some(Arc::new(MemoryRuntime::default())),
            delivery: Some(Arc::new(MemoryDelivery::default())),
            root_keys: Some(Arc::new(MemoryRootKeys::default())),
            clock: Some(Arc::new(ManualClock::at(&snapshot_time(data)?))),
            ..Overrides::default()
        },
    )
    .map_err(|error| format!("the node does not open: {error:#}"))?;
    if store
        .load_device_key()
        .map_err(|error| error.to_string())?
        .is_none()
    {
        return Err("the CLI device's key does not read".into());
    }
    check_orgs(&store, data, &config)?;
    check_replicas(&store, data)?;
    check_invites(&store, data)?;
    check_push_state(&store, data)?;
    later_files::check(&store, data)?;
    counters::check(&store, data)?;
    release_book::check(&store, data)?;
    bound_readers::check(&store, data)?;
    let decisions = check_decisions(&store, data)?;
    check_client_api(&opened, decisions).await?;
    Ok(decisions)
}

/// What a client of the node reads first, answered from the data just checked.
async fn check_client_api(opened: &agency_node::Opened, decisions: usize) -> Result<(), String> {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let app = opened.app(port).map_err(|error| error.to_string())?;
    let server = tokio::spawn(async move {
        let service = app.into_make_service_with_connect_info::<std::net::SocketAddr>();
        axum::serve(listener, service).await.unwrap()
    });
    let result = read_client_api(port, decisions).await;
    server.abort();
    result
}

async fn read_client_api(port: u16, decisions: usize) -> Result<(), String> {
    let get = |path: &'static str| async move {
        let response = reqwest::get(format!("http://127.0.0.1:{port}{path}"))
            .await
            .map_err(|error| format!("{path}: {error}"))?;
        if !response.status().is_success() {
            return Err(format!("{path} answers {}", response.status()));
        }
        response
            .json::<Value>()
            .await
            .map_err(|error| format!("{path}: {error}"))
    };
    get("/api/me").await?;
    let log = get("/api/decisions").await?;
    let entries = log["entries"].as_array().map_or(0, Vec::len);
    if entries != decisions {
        return Err(format!(
            "/api/decisions lists {entries} decisions, the files hold {decisions}"
        ));
    }
    Ok(())
}
