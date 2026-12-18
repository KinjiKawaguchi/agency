//! `agency status` and `sync`: what this node is and holds, and one pass of what it does in the background;
//! and the warnings about teams placed elsewhere, which `serve` also writes to the log.
use crate::{dept_cli, kpi_cli, peer_cli, seat_cli, seen_cli, unit_cli};
use agency_adapters::files::DataDir;
use agency_core::invites::{finish_joins, Joined};
use agency_core::outbox::{deliver_due, pending};
use agency_core::{orgs, Node};
use anyhow::Result;

pub async fn status(node: &Node, data: &DataDir) {
    let releases = agency_adapters::runtime_releases::read(data);
    let config = node.config();
    println!(
        "Account: {} ({}), key fingerprint {}",
        config.account.id,
        config.account.label,
        node.key().public().fingerprint()
    );
    println!("This node: {} (listening on {})", config.url, config.listen);
    // Read once for the lines below: a failure is said, never a shorter list.
    let orgs = node.store().read_orgs();
    match orgs
        .as_ref()
        .map_err(Clone::clone)
        .and_then(|_| agency_core::views::waiting_lines(node))
    {
        Err(error) => println!("The orgs could not be read: {error}"),
        Ok(lines) => lines.iter().for_each(|line| println!("{line}")),
    }
    let orgs = orgs.unwrap_or_default();
    for line in agency_core::read_auth::status_lines(node) {
        println!("{line}");
    }
    if let Err(error) = node.store().own_origins() {
        println!("{}", agency_core::node::own_origins_unreadable_line(&error));
    }
    for line in agency_adapters::weak_keys::lines(data.root()) {
        println!("{line}");
    }
    // A claim link that cannot be read is said by `store_files::unreadable_lines`, not counted here.
    let waiting = agency_core::claims::pending(node).map_or(0, |claims| claims.len());
    if waiting > 0 {
        println!("Claims waiting for you: {waiting} (agency claims)");
    }
    if !config.local_clients {
        println!("Local clients: refused (localClients is false); reach this node through federation or Access");
    }
    for doc in &orgs {
        let role = if orgs::is_root(node, doc) {
            "root key"
        } else if doc.body.member(&config.account.id).is_some() {
            "member"
        } else {
            "replica"
        };
        let node_accounts: Vec<&str> = doc
            .body
            .people
            .iter()
            .filter(|one| one.is_node())
            .map(|one| one.id.as_str())
            .collect();
        let hosts = if node_accounts.is_empty() {
            String::new()
        } else {
            format!(
                ", accounts that only host teams: {}",
                node_accounts.join(", ")
            )
        };
        println!(
            "Org {} ({}), version {}, {}, people: {}{hosts}, teams: {}",
            doc.body.org,
            agency_proto::org::printable(&doc.body.label),
            doc.body.version,
            role,
            doc.body.people.len() - node_accounts.len(),
            doc.body
                .teams()
                .map(|t| format!("{}@{}", t.id, t.node))
                .collect::<Vec<_>>()
                .join(", ")
        );
        if let Some(problem) = agency_core::unit_versions::sequencer_problem(node, doc) {
            println!("  Versions a unit's key signs are not marked: {problem}.");
        }
        let held = agency_core::pending_root::waiting(node)
            .unwrap_or_default()
            .into_iter()
            .filter(|one| one.org == doc.body.org)
            .count();
        if held > 0 {
            println!(
                "  {held} change(s) wait for the root key: run `agency root-sign --org {}`.",
                doc.body.org
            );
        }
        if agency_core::held_approvals::is_on(node, &doc.body.org) {
            println!(
                "  Approvals from devices are on: the root key no longer asks for presence; it signs on a device's approval."
            );
        }
        if let Some(pending) = &doc.body.root.pending {
            let at = match orgs::recovery_takes_effect(node, doc) {
                Ok(Some(at)) => agency_proto::clock::format(at),
                Ok(None) => "a time this node has no record of".to_owned(),
                Err(error) => format!("a time this node could not read ({error})"),
            };
            let what = if pending.public_key.is_some() {
                "a new root key"
            } else {
                "a new recovery key"
            };
            println!(
                "  A RECOVERY WAITS: it moves {} to {what} at {at}. If you did not start it, run `agency root-cancel-recovery --org {}` now.",
                doc.body.org, doc.body.org
            );
        }
        let lines = dept_cli::department_lines(&doc.body);
        let plans = dept_cli::plan_lines(&doc.body);
        for line in lines
            .into_iter()
            .chain(plans)
            .chain(kpi_cli::kpi_lines(&doc.body))
            .chain(seat_cli::seat_lines(&doc.body))
            .chain(peer_cli::peer_lines(node, &doc.body.org))
            .chain(lead_lines(node, &doc.body).await)
        {
            println!("{line}");
        }
    }
    for line in seen_cli::seen_lines(node) {
        println!("{line}");
    }
    for doc in &orgs {
        let devices = doc
            .body
            .member(&config.account.id)
            .map(|person| person.devices.clone())
            .unwrap_or_default();
        for device in devices {
            println!(
                "Device in {}: {} ({}), pairing code {}",
                doc.body.org,
                agency_proto::org::printable(&device.label),
                device.id,
                device.public_key.pairing_code()
            );
        }
    }
    for team in &config.teams {
        let doc = node.store().load_org(&team.org);
        let definition = doc
            .as_ref()
            .ok()
            .and_then(|doc| doc.as_ref().map(|doc| &doc.body));
        println!(
            "Team on this node: {}/{} (owner {}) runs {}; {}",
            team.org,
            team.team,
            team.clone().as_defined(definition).owner,
            team.runtime.command.join(" "),
            match &releases {
                Ok(releases) =>
                    agency_adapters::runtime_releases::say(releases, &team.org, &team.team),
                Err(error) => format!("runtime release not known: {}", error.message),
            }
        );
        if let Err(error) = &doc {
            for what in [
                "whether the owner's messages to its agents are on",
                "whether its owner and participants are the org's or this node's",
            ] {
                println!("  {}", unjudged(what, error));
            }
            continue;
        }
        if node.hosted(&team.org, &team.team).is_none() {
            println!(
                "  It is not served: the org's definition this node keeps does not place it here"
            );
        }
        if let Some(line) = team.parties_line(definition) {
            println!("  {line}");
        }
        if let Some(problem) = team.talk_problem(definition) {
            println!("  The owner's messages to its agents are off: {problem}");
        }
        if let Some(unread) = team.talk_overridden(definition) {
            println!("  {unread}; take it out of config.json");
        }
    }
    served_lines(node, &config, &releases);
    warn_misplaced(node, |line| println!("{line}"));
    warn_unknown_addressees(node, |line| println!("{line}"));
    if let Ok(parcels) = pending(node) {
        for parcel in parcels {
            println!(
                "Outbox: {} -> {} ({} attempts, {})",
                parcel.id,
                parcel.to,
                parcel.attempts,
                parcel.last_error.unwrap_or_default()
            );
        }
    }
    if let Some(line) = agency_core::plugins::breakings::closed_by_team_line(node) {
        println!("{line}");
    }
    for line in agency_node::store_files::unreadable_lines(node) {
        println!("{line}");
    }
}

/// The teams the org's definition places on this node that `config.json` has no entry for: each one served, with the
/// runtime it runs, and each one not served, with why (`served_teams`).
fn served_lines(
    node: &Node,
    config: &agency_core::config::NodeConfig,
    releases: &agency_core::Result<
        std::collections::BTreeMap<String, agency_adapters::runtime_releases::Reported>,
    >,
) {
    let served = node.served_teams();
    let defined_only = served
        .teams
        .iter()
        .filter(|team| config.hosted(&team.org, &team.team).is_none());
    for team in defined_only {
        println!(
            "Team on this node: {}/{} (owner {}) runs {}; {}",
            team.org,
            team.team,
            team.owner,
            team.runtime.command.join(" "),
            match releases {
                Ok(releases) =>
                    agency_adapters::runtime_releases::say(releases, &team.org, &team.team),
                Err(error) => format!("runtime release not known: {}", error.message),
            }
        );
        println!("  It is served from the org's definition, with the runtime of config.json");
    }
    for unserved in &served.unserved {
        println!("{}", unserved.line());
    }
}

/// Where a hosted team's runtime differs from who the org names for the unit, for an org written in units. The chart
/// holds the comparison; a runtime that does not answer in time says nothing here.
async fn lead_lines(node: &Node, body: &agency_proto::OrgDefinition) -> Vec<String> {
    let has_team_here = body.is_in_units()
        && body
            .teams()
            .any(|team| node.hosted(&body.org, &team.id).is_some());
    if !has_team_here {
        return vec![];
    }
    let asked = agency_core::org_chart::org_chart(node, &body.org);
    match tokio::time::timeout(std::time::Duration::from_secs(10), asked).await {
        Ok(Ok(chart)) => unit_cli::lead_lines(&chart),
        _ => vec![],
    }
}

/// Says which teams run here while their org places them elsewhere, and how to fix it.
pub fn warn_misplaced(node: &Node, write: impl Fn(String)) {
    let misplaced = match orgs::misplaced_teams(node) {
        Ok(misplaced) => misplaced,
        Err(error) => return write(unjudged("where the teams run here", &error)),
    };
    for misplaced in misplaced {
        let Some(place) = misplaced.place else {
            write(format!(
                "team {}/{} is in this node's config.json, but org {} does not list it, so it is not served; if the org removed it, remove it from config.json",
                misplaced.org, misplaced.team, misplaced.org
            ));
            continue;
        };
        let moved = match node.team_moved_to(&misplaced.org, &misplaced.team) {
            Ok(moved) => moved,
            Err(error) => {
                write(format!(
                    "team {}/{}: whether it moved away could not be told, the history of org {} could not be read: {error}; move that file out of the data directory, or put a good copy back",
                    misplaced.org, misplaced.team, misplaced.org
                ));
                continue;
            }
        };
        if let Some(moved_to) = moved {
            write(format!(
                "team {}/{} moved to {moved_to}: this node takes no decision, message or agent-message notice for it any more (it answers 409 teamMovedAway); if the move was a mistake, run on the root key's node: agency team-move --org {} --team {} --node {}; otherwise remove the team from config.json",
                misplaced.org,
                misplaced.team,
                misplaced.org,
                misplaced.team,
                node.url()
            ));
            continue;
        }
        write(format!(
            "team {}/{} runs on this node ({}), but the org places it at {place}; other nodes look for it there. On the root key's node, run: agency team-move --org {} --team {} --node {}",
            misplaced.org,
            misplaced.team,
            node.url(),
            misplaced.org,
            misplaced.team,
            node.url()
        ));
    }
}

/// Says which entries of a team's `people` name no member, seat, or external party of its org, so that a
/// request addressed to one is not left for no one. It is a warning: a typo here must not stop a node.
pub fn warn_unknown_addressees(node: &Node, write: impl Fn(String)) {
    let (unknown, owned, silent) = match (
        orgs::unknown_addressees(node),
        orgs::teams_owned_by_node_accounts(node),
        orgs::addressees_that_sign_nothing(node),
    ) {
        (Ok(unknown), Ok(owned), Ok(silent)) => (unknown, owned, silent),
        (Err(error), ..) | (_, Err(error), _) | (.., Err(error)) => {
            return write(unjudged("whom the teams' people entries name", &error));
        }
    };
    for unknown in unknown {
        write(format!(
            "team {}/{}: the people entry \"{}\" names {}, who is not a member, seat, or external party of org {}, so a request addressed to {} is answered by no one",
            unknown.org, unknown.team, unknown.name, unknown.id, unknown.org, unknown.name
        ));
    }
    for (org, team, owner) in owned {
        write(format!(
            "team {org}/{team}: its owner {owner} is an account of org {org} that only hosts teams, which signs no decision, so the requests that go to the owner are answered by no one"
        ));
    }
    for silent in silent {
        write(format!(
            "team {}/{}: the people entry \"{}\" names {}, an agent or an account of org {} that only hosts teams, which signs no decision, so a request addressed to {} goes to the team's owner",
            silent.org, silent.team, silent.name, silent.id, silent.org, silent.name
        ));
    }
}

/// Re-reads the replicas, asks again for held joins, and tries the outbox once.
pub async fn sync(node: &Node) -> Result<()> {
    agency_core::views::refresh_now(node).await?;
    for joined in finish_joins(node).await? {
        if let Joined::Member(doc) = joined {
            println!("Joined org {} (version {})", doc.body.org, doc.body.version);
        }
    }
    let outcomes = deliver_due(node).await?;
    println!(
        "Re-read the replicas and tried {} outbox deliveries",
        outcomes.len()
    );
    Ok(())
}

/// The warning that `what` could not be judged, since an org's definition could not be read.
fn unjudged(what: &str, error: &agency_core::Error) -> String {
    format!("{what} could not be told: {error}; move that file out of the data directory, or put a good copy back")
}
