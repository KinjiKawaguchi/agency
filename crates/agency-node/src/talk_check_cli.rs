//! `agency talk-check --org --team` (agency#949): the red team's checks before messages to a team's agents are turned
//! on, on the team's node (and the home node, for its own release). It reads only. What the harness is, and where, this
//! node finds itself from its configuration, and the team's runtime is only one of the things compared.
use crate::dept_cli::id;
use agency_adapters::files::DataDir;
use agency_adapters::talk_harness::SettingsEnv;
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
    // A team whose configuration names no socket has the one the harness chose: the runtime says where.
    let socket_named = hosted.runtime.env.contains_key("SCRUM_RUNTIME_SOCKET");
    let files = HarnessFiles {
        paths,
        config,
        socket_named,
    };
    let found = talk_check::run(node, &org, &team, files).await?;
    checks.extend(found.checks);
    let owner = talk_paths::owner_of(data.root())
        .with_context(|| format!("cannot read {}", data.root().display()))?;
    checks.extend(found.paths.iter().map(|one| talk_paths::check(one, owner)));
    let state = found.paths.iter().find(|one| one.what == "state");
    let package = talk_paths::package_dir(&hosted);
    if let Err(why) = &package {
        checks.push(failed("the harness's package", why.clone()));
    }
    checks.extend(talk_harness::places(
        data.root(),
        state.map(|one| Path::new(&one.path)),
        package.as_deref().ok(),
        owner,
    ));
    checks.extend(machine_checks(
        &hosted,
        config_path.as_deref(),
        home.as_deref(),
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

/// The guard in each Claude Code settings file the harness installs into.
fn machine_checks(
    hosted: &agency_core::config::HostedTeam,
    config_path: Option<&Path>,
    home: Option<&Path>,
) -> Vec<Check> {
    let config: serde_json::Value = config_path
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let env = SettingsEnv {
        settings: hosted.runtime.env.get("SCRUM_SETTINGS").map(String::as_str),
        config_dir: hosted
            .runtime
            .env
            .get("CLAUDE_CONFIG_DIR")
            .map(String::as_str),
    };
    let files = talk_harness::settings_files(&config, env, home);
    let checks: Vec<Check> = files.iter().map(|one| talk_harness::guard(one)).collect();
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

#[cfg(test)]
mod tests {
    use super::*;
    use agency_core::config::{HostedTeam, RuntimeCommand};
    use agency_proto::Id;
    use std::collections::BTreeMap;

    fn team_with(env: &[(&str, &str)]) -> HostedTeam {
        let env: BTreeMap<String, String> = env
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect();
        let runtime = RuntimeCommand::of(vec!["/bin/true".to_owned()]).with_env(env);
        HostedTeam::new(
            Id::parse("acme").unwrap(),
            Id::parse("app").unwrap(),
            Id::parse("alice").unwrap(),
            runtime,
        )
    }

    /// A Claude Code directory whose `settings.json` has the harness's guard when `with_guard`, and an empty one when not.
    fn directory(with_guard: bool) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let hooks = if with_guard {
            serde_json::json!({ "hooks": { "PreToolUse": [{ "matcher": "Bash|Edit|Write|MultiEdit|NotebookEdit", "hooks": [{ "type": "command", "command": "/opt/scrum-harness/bin/scrum hook PreToolUse" }] }] } })
        } else {
            serde_json::json!({})
        };
        std::fs::write(dir.path().join("settings.json"), hooks.to_string()).unwrap();
        dir
    }

    fn outcomes(team: &HostedTeam, home: &Path) -> Vec<(Outcome, String)> {
        machine_checks(team, None, Some(home))
            .into_iter()
            .map(|one| (one.outcome, one.what))
            .collect()
    }

    #[test]
    fn the_guard_is_looked_for_in_the_directory_the_teams_members_run_under() {
        let home = tempfile::tempdir().unwrap();
        // ~/.claude has no hooks; the members run under another directory that has them.
        std::fs::create_dir_all(home.path().join(".claude")).unwrap();
        let members = directory(true);
        let team = team_with(&[("CLAUDE_CONFIG_DIR", members.path().to_str().unwrap())]);
        let found = outcomes(&team, home.path());
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0, Outcome::Passed, "{found:?}");
        assert!(
            found[0].1.contains(members.path().to_str().unwrap()),
            "{found:?}"
        );
    }

    #[test]
    fn it_fails_and_names_the_file_when_the_members_directory_lacks_the_hooks() {
        let home = tempfile::tempdir().unwrap();
        let members = directory(false);
        let team = team_with(&[("CLAUDE_CONFIG_DIR", members.path().to_str().unwrap())]);
        let found = outcomes(&team, home.path());
        assert_eq!(found[0].0, Outcome::Failed, "{found:?}");
        assert!(found[0].1.contains("settings.json"), "{found:?}");
        assert!(
            found[0].1.contains(members.path().to_str().unwrap()),
            "{found:?}"
        );
    }

    #[test]
    fn without_a_directory_in_the_team_it_looks_at_the_default_as_before() {
        let home = tempfile::tempdir().unwrap();
        let team = team_with(&[]);
        let found = outcomes(&team, home.path());
        assert_eq!(found[0].0, Outcome::Failed, "{found:?}");
        assert!(
            found[0]
                .1
                .contains(home.path().join(".claude").to_str().unwrap()),
            "{found:?}"
        );
    }

    #[test]
    fn a_settings_file_the_team_names_wins_over_its_directory() {
        let home = tempfile::tempdir().unwrap();
        let members = directory(false);
        let named = directory(true);
        let file = named.path().join("settings.json");
        let team = team_with(&[
            ("CLAUDE_CONFIG_DIR", members.path().to_str().unwrap()),
            ("SCRUM_SETTINGS", file.to_str().unwrap()),
        ]);
        let found = outcomes(&team, home.path());
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].0, Outcome::Passed, "{found:?}");
    }
}
