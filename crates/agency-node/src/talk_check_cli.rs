//! `agency talk-check --org --team` (agency#949): the red team's checks before messages to a team's agents are turned
//! on, on the team's node (and the home node, for its own release). It reads only. What the harness is, and where, this
//! node finds itself from its configuration, and the team's runtime is only one of the things compared.
use crate::dept_cli::id;
use agency_adapters::files::DataDir;
use agency_adapters::{talk_harness, talk_paths};
use agency_core::talk_check::{self, Check, HarnessFiles, Outcome};
use agency_core::Node;
use agency_proto::org::printable;
use anyhow::{Context, Result};
use clap::Args;
use std::path::{Path, PathBuf};

/// Checks a team on this node before messages to its agents are turned on, and changes nothing
#[derive(Args)]
pub struct TalkCheck {
    #[arg(long)]
    org: String,
    #[arg(long)]
    team: String,
}

pub async fn talk_check(node: &Node, data: &DataDir, args: TalkCheck) -> Result<()> {
    let (org, team) = (id(&args.org)?, id(&args.team)?);
    let hosted = node
        .config()
        .hosted(&org, &team)
        .cloned()
        .with_context(|| format!("this node runs no team {team} of org {org}"))?;
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let (paths, mut checks) = match talk_paths::expected(&hosted, home.as_deref()) {
        Ok(paths) => (paths, vec![]),
        Err(why) => (vec![], vec![failed("the harness's paths", why)]),
    };
    let config_path = paths
        .iter()
        .find(|one| one.what == "config")
        .map(|one| PathBuf::from(&one.path));
    let config = config_path.as_deref().map_or_else(
        || Err("its place is unknown".to_owned()),
        talk_paths::read_config,
    );
    let found = talk_check::run(node, &org, &team, HarnessFiles { paths, config }).await?;
    checks.extend(found.checks);
    let owner = talk_paths::owner_of(data.root())
        .with_context(|| format!("cannot read {}", data.root().display()))?;
    checks.extend(found.paths.iter().map(|one| talk_paths::check(one, owner)));
    checks.push(talk_harness::data_dir(data.root(), owner));
    checks.push(talk_harness::above(
        "this node's data directory",
        data.root(),
        owner,
    ));
    if let Some(state) = found.paths.iter().find(|one| one.what == "state") {
        let state = Path::new(&state.path);
        checks.push(talk_harness::above(
            "the harness's state directory",
            state,
            owner,
        ));
    }
    checks.extend(machine_checks(
        &hosted,
        config_path.as_deref(),
        home.as_deref(),
        owner,
    ));
    print(&checks);
    let failures = checks
        .iter()
        .filter(|one| one.outcome == Outcome::Failed)
        .count();
    anyhow::ensure!(
        failures == 0,
        "{failures} of {} checks failed",
        checks.len()
    );
    Ok(())
}

/// The guard in each Claude Code settings file the harness installs into, and the harness's package.
fn machine_checks(
    hosted: &agency_core::config::HostedTeam,
    config_path: Option<&Path>,
    home: Option<&Path>,
    owner: u32,
) -> Vec<Check> {
    let config: serde_json::Value = config_path
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let settings = hosted.runtime.env.get("SCRUM_SETTINGS").map(String::as_str);
    let files = talk_harness::settings_files(&config, settings, home);
    let mut checks: Vec<Check> = files.iter().map(|one| talk_harness::guard(one)).collect();
    match talk_paths::package_dir(hosted) {
        Ok(package) => {
            checks.push(talk_harness::package(&package, owner));
            checks.push(talk_harness::above(
                "the harness's package",
                &package,
                owner,
            ));
        }
        Err(why) => checks.push(failed("the harness's package", why)),
    }
    checks
}

fn failed(what: &str, says: String) -> Check {
    Check {
        what: what.to_owned(),
        outcome: Outcome::Failed,
        says,
    }
}

/// Each check on a line of its own. What a check says may come from the harness's files, so it is printed as text,
/// never as what a terminal would act on.
fn print(checks: &[Check]) {
    for one in checks {
        let mark = match one.outcome {
            Outcome::Passed => "passed ",
            Outcome::Failed => "FAILED ",
            Outcome::NotHere => "not here",
            Outcome::ByHand => "by hand",
        };
        println!("{mark} {}: {}", printable(&one.what), printable(&one.says));
    }
}
