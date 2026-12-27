//! A load test of federation (agency#529, agency#1068): how long one pass of a node's background work takes as the
//! number of orgs, team nodes and teams grows, what a team node that never answers costs, and what a node that hosts
//! many teams spends answering the org's other nodes. It is ignored by default; run it with
//! `scripts/load/federation.sh`, which prints the tables. `docs/scale.md` keeps the numbers and the machine they
//! came from.
//!
//! Every node runs in this process on the loopback, with memory runtimes, and is reached over HTTP as in
//! production. The home node is the root of every org (`alice`); each other node joins the orgs and hosts its teams
//! in each. A pass is what the node's loop does: `refresh` (every remote team's view, each peer's `about`, the
//! definitions), the push pass, and the outbox. A team node answers a view that did not change since the reader's
//! last read with no body (`viewUnchanged`), so a pass is measured both when nothing changed and when every team's
//! view did.
mod common;

use agency_adapters::memory::MemoryRuntimeState;
use agency_core::config::{HostedTeam, RuntimeCommand};
use agency_core::decisions::Decided;
use agency_core::devices::DeviceSigner;
use agency_core::invites::{invite, join, Joined};
use agency_core::orgs;
use agency_core::outbox::deliver_due;
use agency_core::push::notify_waiting;
use agency_core::signed_decisions::decide_with_device;
use agency_core::views::refresh;
use agency_proto::org::TeamPlace;
use agency_proto::{EnvelopeKind, Id, Payload, Role};
use common::{alice, device, id, memory_runtime, node, Running};
use std::net::TcpListener;
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Requests in every team's view, so that a view has the size of a busy team's.
const REQUESTS_PER_TEAM: usize = 20;
/// Passes measured in each state, after a first pass that is not counted; the median of them is reported.
const PASSES: usize = 3;

/// One configuration of the home node's reads: orgs, team nodes besides the home node (the same nodes in every
/// org), teams each node hosts in each org, and teams on a node that never answers.
struct Shape {
    orgs: usize,
    nodes: usize,
    teams: usize,
    silent_teams: usize,
}

/// What one configuration measured. Times are medians.
struct Measured {
    remote_teams: usize,
    unchanged: Duration,
    changed: Duration,
    push: Duration,
    outbox: Duration,
    cpu: Option<Duration>,
    view_bytes: u64,
    decision: Duration,
    home_bytes: u64,
}

/// CPU time used by this process so far (user and system), on Linux; `None` elsewhere. Every node runs in this
/// process, so this counts the team nodes answering as well as the home node reading.
fn cpu_time() -> Option<Duration> {
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    let after_name = &stat[stat.rfind(')')? + 2..];
    let fields: Vec<&str> = after_name.split_whitespace().collect();
    let ticks: u64 = fields.get(11)?.parse::<u64>().ok()? + fields.get(12)?.parse::<u64>().ok()?;
    Some(Duration::from_millis(ticks * 10))
}

fn size_of(path: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(path) else {
        return std::fs::metadata(path).map_or(0, |one| one.len());
    };
    entries.flatten().map(|entry| size_of(&entry.path())).sum()
}

/// A listener that takes connections and never answers: every request to it waits for the reader's timeout.
fn silent_node() -> (String, TcpListener) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    let accepting = listener.try_clone().unwrap();
    std::thread::spawn(move || {
        let mut held = vec![];
        for stream in accepting.incoming().flatten() {
            held.push(stream);
        }
    });
    (origin, listener)
}

/// The id of org `index`: the first is alice's `acme`.
fn org_id(index: usize) -> Id {
    if index == 0 {
        id("acme")
    } else {
        id(&format!("acme{index}"))
    }
}

/// Fills a runtime with the requests every team's view shows.
fn busy(memory: &Mutex<MemoryRuntimeState>) {
    let mut state = memory.lock().unwrap();
    for request in 0..REQUESTS_PER_TEAM {
        state.requests.push((
            format!("q-{request}"),
            format!("Question {request} about the release plan?"),
        ));
    }
}

/// A new request in a runtime: every team's view on that node changes.
fn change(memory: &Mutex<MemoryRuntimeState>, pass: usize) {
    memory
        .lock()
        .unwrap()
        .requests
        .push((format!("new-{pass}"), format!("A new question {pass}?")));
}

/// A team node that joined every org of alice's in `orgs`.
async fn member_of(
    alice: &Running,
    name: &str,
    orgs: &[Id],
) -> (Running, Arc<Mutex<MemoryRuntimeState>>) {
    let (runtime, memory) = memory_runtime();
    busy(&memory);
    let member = node(name, runtime).await;
    for org in orgs {
        let link = invite(&alice.node, org, None, Role::Member).unwrap();
        let joined = join(&member.node, &link, |_| true).await.unwrap();
        assert!(matches!(joined, Joined::Member(_)), "{joined:?}");
    }
    (member, memory)
}

/// Makes `host` run `teams` of `org` and returns where they are, for the org's definition.
fn host_teams(host: &Running, org: &Id, teams: Vec<Id>, owner: &Id) -> Vec<TeamPlace> {
    host.node
        .update_config(|config| {
            for team in &teams {
                let runtime = RuntimeCommand::of(vec!["/nonexistent".into()]);
                config.teams.push(HostedTeam::new(
                    org.clone(),
                    team.clone(),
                    owner.clone(),
                    runtime,
                ));
            }
        })
        .unwrap();
    teams
        .into_iter()
        .map(|team| TeamPlace::new(team.clone(), team.to_string(), host.url()))
        .collect()
}

/// Puts `places` in `org` and lets its nodes catch up, as their own loops would.
async fn place(alice: &Running, members: &[&Running], org: &Id, places: Vec<TeamPlace>) {
    orgs::amend(&alice.node, org, |body| {
        body.teams_mut().extend(places);
        Ok(())
    })
    .unwrap();
    deliver_due(&alice.node).await.unwrap();
    for member in members {
        refresh(&member.node).await.unwrap();
    }
}

/// The orgs with their team nodes: `alice` (root of each, the home node measured) and the others.
type Org = (
    Running,
    Vec<(Running, Arc<Mutex<MemoryRuntimeState>>)>,
    Option<TcpListener>,
);

async fn orgs_of(shape: &Shape) -> Org {
    let (alice, _) = alice().await;
    let orgs: Vec<Id> = (0..shape.orgs).map(org_id).collect();
    // Each org also has a team on alice's node, as acme has `app`: a member's node that hosts no team yet catches up
    // on the org's versions by reading them from a node that runs a team of it.
    for org in &orgs[1..] {
        orgs::create(&alice.node, org.clone(), org.to_string()).unwrap();
        let place = host_teams(&alice, org, vec![id("app")], &id("alice"));
        orgs::amend(&alice.node, org, |body| {
            body.teams_mut().extend(place);
            Ok(())
        })
        .unwrap();
    }
    let mut members = vec![];
    for index in 0..shape.nodes {
        members.push(member_of(&alice, &format!("n{index}"), &orgs).await);
    }
    let silent = (shape.silent_teams > 0).then(silent_node);
    for (number, org) in orgs.iter().enumerate() {
        let mut places = vec![];
        for (index, (member, _)) in members.iter().enumerate() {
            let teams = (0..shape.teams)
                .map(|team| id(&format!("t{number}x{index}x{team}")))
                .collect();
            places.extend(host_teams(member, org, teams, &id("alice")));
        }
        if let (Some((origin, _)), 0) = (&silent, number) {
            places.extend((0..shape.silent_teams).map(|team| {
                let team = id(&format!("s{team}"));
                TeamPlace::new(team.clone(), team.to_string(), origin.clone())
            }));
        }
        let nodes: Vec<&Running> = members.iter().map(|(member, _)| member).collect();
        place(&alice, &nodes, org, places).await;
    }
    (alice, members, silent.map(|(_, listener)| listener))
}

/// The places of every team in the orgs `reader` holds, with the replica it kept of each.
fn replicas(reader: &Running) -> Vec<(TeamPlace, Option<agency_core::views::Replica>)> {
    let store = reader.node.store();
    store
        .read_orgs()
        .unwrap()
        .iter()
        .flat_map(|doc| {
            doc.body
                .teams()
                .map(|place| {
                    let replica = store.load_replica(&doc.body.org, &place.id).unwrap();
                    (place.clone(), replica)
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Teams on an answering node (`t…`) that `reader` holds no view of, or failed to read in its last pass.
fn unread(reader: &Running) -> usize {
    replicas(reader)
        .into_iter()
        .filter(|(place, _)| place.id.as_str().starts_with('t'))
        .filter(|(_, replica)| {
            replica
                .as_ref()
                .is_none_or(|replica| replica.error.is_some() || replica.view.is_none())
        })
        .count()
}

/// The first failure among the teams `reader` did not read, for the message of a failed pass.
fn first_failure(reader: &Running) -> Option<String> {
    replicas(reader)
        .into_iter()
        .filter(|(place, _)| place.id.as_str().starts_with('t'))
        .find_map(|(place, replica)| match replica {
            None => Some(format!("{}: no replica", place.id)),
            Some(replica) => replica.error.map(|error| format!("{}: {error}", place.id)),
        })
}

/// The size of the views `reader` holds: what one pass reads when every view changed.
fn view_bytes(reader: &Running) -> u64 {
    replicas(reader)
        .into_iter()
        .filter_map(|(_, replica)| replica?.view)
        .map(|view| serde_json::to_vec(&view).map_or(0, |bytes| bytes.len() as u64))
        .sum()
}

async fn timed<F: std::future::Future>(work: F) -> Duration {
    let started = Instant::now();
    work.await;
    started.elapsed()
}

fn median(mut times: Vec<Duration>) -> Duration {
    times.sort();
    times[times.len() / 2]
}

/// Moves every node's clock on by the loop's time between passes, so each pass's signed reads carry their own
/// time and none is refused as a copy of the last pass's.
fn next_pass(clocks: &[&Running]) {
    for running in clocks {
        running
            .clock
            .advance(agency_proto::clock::Duration::seconds(30));
    }
}

/// One decision sent from the home node to the first team node and applied there.
async fn decide(alice: &Running, members: &[&Running]) -> Duration {
    let key = device(alice).await;
    // The version with the new device reaches the team nodes first, as it would before anyone decides with it.
    deliver_due(&alice.node).await.unwrap();
    for member in members {
        refresh(&member.node).await.unwrap();
    }
    let signer = key.public().device_id();
    timed(async {
        let decided = decide_with_device(
            &alice.node,
            DeviceSigner {
                id: &signer,
                key: &key,
            },
            &id("acme"),
            &id("t0x0x0"),
            EnvelopeKind::Answer,
            "q-0".into(),
            Payload {
                text: "ok".into(),
                choice: None,
                seen: None,
            },
        )
        .await
        .unwrap();
        assert_eq!(decided, Decided::Delivered);
    })
    .await
}

/// Passes of the home node: the first is not counted, then `PASSES` with nothing changed and `PASSES` after
/// every team's view changed. Returns the unchanged and changed refresh times, push, outbox, and CPU of a
/// changed pass.
async fn home_passes(
    alice: &Running,
    members: &[(Running, Arc<Mutex<MemoryRuntimeState>>)],
) -> (Duration, Duration, Duration, Duration, Option<Duration>) {
    let mut clocks = vec![alice];
    clocks.extend(members.iter().map(|(member, _)| member));
    let (mut unchanged, mut changed, mut pushes, mut outboxes, mut cpu) =
        (vec![], vec![], vec![], vec![], None);
    for pass in 0..=2 * PASSES {
        next_pass(&clocks);
        let is_changed = pass > PASSES;
        if is_changed {
            members.iter().for_each(|(_, memory)| change(memory, pass));
        }
        let before = cpu_time();
        let refreshed = timed(async { refresh(&alice.node).await.unwrap() }).await;
        let after = cpu_time();
        let pushed = timed(async { notify_waiting(&alice.node).await.unwrap() }).await;
        let delivered = timed(async { deliver_due(&alice.node).await.unwrap() }).await;
        if pass == 0 {
            continue;
        }
        assert_eq!(
            unread(alice),
            0,
            "pass {pass}: every answering team was read ({:?})",
            first_failure(alice)
        );
        if is_changed {
            changed.push(refreshed);
            cpu = before.zip(after).map(|(before, after)| after - before);
        } else {
            unchanged.push(refreshed);
            pushes.push(pushed);
            outboxes.push(delivered);
        }
    }
    let medians = (median(unchanged), median(changed), median(pushes));
    (medians.0, medians.1, medians.2, median(outboxes), cpu)
}

async fn measure(shape: &Shape) -> Measured {
    let (alice, members, _silent) = orgs_of(shape).await;
    let (unchanged, changed, push, outbox, cpu) = home_passes(&alice, &members).await;
    let view_bytes = view_bytes(&alice);
    let nodes: Vec<&Running> = members.iter().map(|(member, _)| member).collect();
    let decision = decide(&alice, &nodes).await;
    drop(nodes);
    drop(members);
    Measured {
        remote_teams: shape.orgs * shape.nodes * shape.teams + shape.silent_teams,
        unchanged,
        changed,
        push,
        outbox,
        cpu,
        view_bytes,
        decision,
        home_bytes: size_of(&alice.data_dir()),
    }
}

fn ms(time: Duration) -> String {
    format!("{:.0}", time.as_secs_f64() * 1000.0)
}

fn row(shape: &Shape, measured: &Measured) -> String {
    format!(
        "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |",
        shape.orgs,
        shape.nodes,
        shape.teams,
        shape.silent_teams,
        measured.remote_teams,
        ms(measured.unchanged),
        ms(measured.changed),
        ms(measured.push),
        ms(measured.outbox),
        measured.cpu.map_or("n/a".to_owned(), ms),
        measured.view_bytes / 1024,
        ms(measured.decision),
        measured.home_bytes / 1024,
    )
}

/// One node hosting `teams` teams of one org, read by `readers` other nodes of the org.
struct Hosting {
    readers: usize,
    teams: usize,
}

/// Every reader's refresh at once, as each one's own loop would run it, and the slowest of them.
async fn all_readers_refresh(readers: &[Running]) -> Duration {
    timed(async {
        let refreshes = readers.iter().map(|reader| refresh(&reader.node));
        for refreshed in futures_util::future::join_all(refreshes).await {
            refreshed.unwrap();
        }
    })
    .await
}

/// The hosting node's passes: the first is not counted, then `PASSES` with nothing changed and `PASSES` after
/// every hosted view changed. Returns the unchanged and changed times and the CPU of a changed pass.
async fn hosting_passes(
    alice: &Running,
    memory: &Mutex<MemoryRuntimeState>,
    readers: &[Running],
) -> (Duration, Duration, Option<Duration>) {
    let mut clocks = vec![alice];
    clocks.extend(readers);
    let (mut unchanged, mut changed, mut cpu) = (vec![], vec![], None);
    for pass in 0..=2 * PASSES {
        next_pass(&clocks);
        let is_changed = pass > PASSES;
        if is_changed {
            change(memory, pass);
        }
        let before = cpu_time();
        let took = all_readers_refresh(readers).await;
        let after = cpu_time();
        if pass == 0 {
            continue;
        }
        for reader in readers {
            assert_eq!(
                unread(reader),
                0,
                "pass {pass}: every hosted team was read ({:?})",
                first_failure(reader)
            );
        }
        if is_changed {
            changed.push(took);
            cpu = before.zip(after).map(|(before, after)| after - before);
        } else {
            unchanged.push(took);
        }
    }
    (median(unchanged), median(changed), cpu)
}

async fn measure_hosting(shape: &Hosting) -> String {
    let (alice, memory) = alice().await;
    busy(&memory);
    let teams = (0..shape.teams)
        .map(|team| id(&format!("t{team}")))
        .collect();
    let mut readers = vec![];
    for index in 0..shape.readers {
        readers.push(
            member_of(&alice, &format!("r{index}"), &[id("acme")])
                .await
                .0,
        );
    }
    let places = host_teams(&alice, &id("acme"), teams, &id("alice"));
    let nodes: Vec<&Running> = readers.iter().collect();
    place(&alice, &nodes, &id("acme"), places).await;
    let (unchanged, changed, cpu) = hosting_passes(&alice, &memory, &readers).await;
    let bytes: u64 = readers.iter().map(view_bytes).sum();
    format!(
        "| {} | {} | {} | {} | {} | {} | {} |",
        shape.readers,
        shape.teams + 1,
        shape.readers * (shape.teams + 1),
        ms(unchanged),
        ms(changed),
        cpu.map_or("n/a".to_owned(), ms),
        bytes / 1024,
    )
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "a load test: run it with scripts/load/federation.sh"]
async fn federation_load() {
    let shapes = [
        (1, 2, 10, 0),
        (1, 5, 50, 0),
        (1, 10, 200, 0),
        (1, 2, 10, 5),
        (1, 50, 4, 0),
        (10, 5, 4, 0),
        (10, 10, 20, 0),
    ]
    .map(|(orgs, nodes, teams, silent_teams)| Shape {
        orgs,
        nodes,
        teams,
        silent_teams,
    });
    println!("| orgs | team nodes | teams each per org | silent teams | remote teams | refresh ms, nothing changed | refresh ms, every view changed | push ms | outbox ms | CPU ms per changed pass | views KiB per changed pass | decision ms | home data KiB |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|");
    for shape in &shapes {
        let measured = measure(shape).await;
        println!("{}", row(shape, &measured));
    }
    println!();
    println!("| reader nodes | hosted teams | reads per pass | all readers' refresh ms, nothing changed | all readers' refresh ms, every view changed | CPU ms per changed pass | views KiB per changed pass |");
    println!("|---|---|---|---|---|---|---|");
    for (readers, teams) in [(10, 199), (50, 199)] {
        println!("{}", measure_hosting(&Hosting { readers, teams }).await);
    }
}
