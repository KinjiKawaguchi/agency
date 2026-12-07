//! `agency team-plan` for several teams: `--plan` for each, or what `agency plan-suggest --json` prints through `--from`,
//! all set in one version, or none.
mod common;

use common::agency_in;
use std::io::Write;
use std::path::Path;
use std::process::{Output, Stdio};

fn run(dir: &Path, args: &[&str]) -> Output {
    agency_in(dir).args(args).output().unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A node with the org `acme` and the teams `app`, `web` and `ops` (the account `alice` is its root).
fn org_with_three_teams() -> (tempfile::TempDir, std::path::PathBuf) {
    let root = tempfile::TempDir::new().unwrap();
    let dir = root.path().join("node");
    let init = run(
        &dir,
        &[
            "init",
            "--account",
            "alice",
            "--label",
            "Alice",
            "--url",
            "http://127.0.0.1:1",
            "--listen",
            "127.0.0.1:1",
        ],
    );
    assert!(init.status.success(), "{}", text(&init.stderr));
    common::allow_local_origins(&dir);
    let created = run(&dir, &["org-create", "--org", "acme", "--label", "Acme"]);
    assert!(created.status.success(), "{}", text(&created.stderr));
    for team in ["app", "web", "ops"] {
        let state = dir.with_file_name(format!("state-{team}"));
        let added = run(
            &dir,
            &[
                "team-add",
                "--org",
                "acme",
                "--team",
                team,
                "--label",
                team,
                "--state-dir",
                state.to_str().unwrap(),
            ],
        );
        assert!(added.status.success(), "{}", text(&added.stderr));
    }
    (root, dir)
}

fn versions(dir: &Path) -> usize {
    let audit = run(dir, &["audit", "--org", "acme"]);
    text(&audit.stdout)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count()
}

fn plans_in_status(dir: &Path) -> Vec<String> {
    let status = run(dir, &["status"]);
    text(&status.stdout)
        .lines()
        .filter(|line| line.contains("Plan for team"))
        .map(|line| line.trim().to_owned())
        .collect()
}

#[test]
fn several_plans_are_set_in_one_version_and_a_bad_one_sets_none() {
    let (_root, dir) = org_with_three_teams();
    let before = versions(&dir);

    let broken = run(
        &dir,
        &[
            "team-plan",
            "--org",
            "acme",
            "--plan",
            "app=60/40/0/0/0/50",
            "--plan",
            "web=60/60/0/0/0/50",
            "--plan",
            "ops=100/0/0/0/0/10",
        ],
    );
    assert!(!broken.status.success());
    assert!(
        text(&broken.stderr).contains("web") && text(&broken.stderr).contains("120"),
        "{}",
        text(&broken.stderr)
    );
    assert!(plans_in_status(&dir).is_empty(), "none was set");
    assert_eq!(versions(&dir), before, "no version was signed");

    let set = run(
        &dir,
        &[
            "team-plan",
            "--org",
            "acme",
            "--plan",
            "app=60/40/0/0/0/50",
            "--plan",
            "web=50/50/0/0/0/20",
            "--plan",
            "ops=100/0/0/0/0/10",
        ],
    );
    assert!(set.status.success(), "{}", text(&set.stderr));
    let said = text(&set.stdout);
    assert!(
        said.contains("Set the plans of 3 of 3 teams of org acme: app, web, ops"),
        "{said}"
    );
    assert_eq!(plans_in_status(&dir).len(), 3);
    assert_eq!(versions(&dir), before + 1, "one version for three plans");

    let again = run(
        &dir,
        &["team-plan", "--org", "acme", "--plan", "app=60/40/0/0/0/50"],
    );
    assert!(
        !again.status.success(),
        "every team named already has that plan"
    );
}

#[test]
fn the_json_of_plan_suggest_is_read_from_a_file_or_the_standard_input_and_a_team_without_a_plan_is_left(
) {
    let (root, dir) = org_with_three_teams();
    let suggested = serde_json::json!({
        "org": "acme", "days": 28, "marginPercent": 25, "from": "2026-11-03", "until": "2026-11-30",
        "teams": [
            {"team": "app", "costUsd": 280.0, "unclassifiedPercent": 10.0, "weeklyAverageUsd": 70.0,
             "plan": {"allocation": {"newFeature": 56, "improvement": 0, "maintenance": 28, "debt": 11, "incident": 5}, "weeklyBudgetUsd": 88}},
            {"team": "web", "costUsd": 12.0, "unclassifiedPercent": 100.0, "weeklyAverageUsd": 3.0}
        ],
        "unavailable": []
    });
    let file = root.path().join("plans.json");
    std::fs::write(&file, suggested.to_string()).unwrap();
    let from_file = run(
        &dir,
        &[
            "team-plan",
            "--org",
            "acme",
            "--from",
            file.to_str().unwrap(),
        ],
    );
    assert!(from_file.status.success(), "{}", text(&from_file.stderr));
    assert!(text(&from_file.stdout).contains("Set the plans of 1 of 1 teams of org acme: app"));
    let lines = plans_in_status(&dir);
    assert_eq!(
        lines.len(),
        1,
        "web has no plan in the input and is left as it is: {lines:?}"
    );
    assert!(
        lines[0].contains("Plan for team app") && lines[0].contains("88 USD a week"),
        "{lines:?}"
    );

    // On the standard input, and for another org than the file's: refused.
    let mut child = agency_in(&dir)
        .args(["team-plan", "--org", "other", "--from", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(suggested.to_string().as_bytes())
        .unwrap();
    let refused = child.wait_with_output().unwrap();
    assert!(!refused.status.success());
    assert!(
        text(&refused.stderr).contains("for org acme"),
        "{}",
        text(&refused.stderr)
    );
}

#[test]
fn one_team_or_several_but_not_both_and_a_file_with_no_plan_is_refused() {
    let (root, dir) = org_with_three_teams();
    let both = run(
        &dir,
        &[
            "team-plan",
            "--org",
            "acme",
            "--team",
            "app",
            "--plan",
            "app=60/40/0/0/0/50",
        ],
    );
    assert!(!both.status.success(), "a team and a --plan together");
    let nothing = root.path().join("none.json");
    std::fs::write(
        &nothing,
        r#"{"org":"acme","days":7,"marginPercent":25,"from":"2026-11-03","until":"2026-11-30","teams":[{"team":"app","costUsd":0.0,"unclassifiedPercent":0.0,"weeklyAverageUsd":0.0}]}"#,
    )
    .unwrap();
    let empty = run(
        &dir,
        &[
            "team-plan",
            "--org",
            "acme",
            "--from",
            nothing.to_str().unwrap(),
        ],
    );
    assert!(!empty.status.success());
    assert!(
        text(&empty.stderr).contains("no plan to set"),
        "{}",
        text(&empty.stderr)
    );
    // The old form is as it was.
    let one = run(
        &dir,
        &[
            "team-plan",
            "--org",
            "acme",
            "--team",
            "app",
            "--new-feature",
            "60",
            "--improvement",
            "40",
            "--maintenance",
            "0",
            "--debt",
            "0",
            "--incident",
            "0",
            "--weekly-budget-usd",
            "50",
        ],
    );
    assert!(one.status.success(), "{}", text(&one.stderr));
    assert!(text(&one.stdout).contains("Team app of org acme now has a plan"));
}
