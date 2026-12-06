use super::*;
use crate::config::{Account, HostedTeam, RuntimeCommand};
use agency_proto::Id;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

fn node_with(teams: Vec<HostedTeam>) -> NodeConfig {
    let mut config = NodeConfig::new(
        "https://alice.example",
        "127.0.0.1:4400",
        Account {
            id: id("alice"),
            label: "Alice".into(),
        },
        "scrum",
    );
    config.teams = teams;
    config
}

fn team(name: &str, repos: &[&str], host: Option<&str>) -> HostedTeam {
    let team = HostedTeam::new(
        id("acme"),
        id(name),
        id("alice"),
        RuntimeCommand::of(vec!["scrum".into()]),
    );
    let mut team = team.with_delivery(repos.iter().map(|repo| repo.to_string()).collect());
    if let (Some(host), Some(delivery)) = (host, team.delivery.as_mut()) {
        delivery.host = Some(host.to_owned());
    }
    team
}

#[test]
fn nothing_set_is_the_default_and_is_not_written() {
    assert!(ProgressConfig::new().is_default());
    assert!(!ProgressConfig::new()
        .with_release_repo("acme/app")
        .is_default());
    let config = node_with(vec![]);
    assert!(serde_json::to_value(&config)
        .unwrap()
        .get("progress")
        .is_none());
    assert_eq!(ProgressConfig::new().request_label(), "owner-request");
    assert_eq!(
        ProgressConfig::new()
            .with_owner_request_label("ask")
            .request_label(),
        "ask"
    );
}

#[test]
fn a_setting_that_cannot_be_used_is_named() {
    assert_eq!(ProgressConfig::new().check(), Ok(()));
    let bad = |config: ProgressConfig| config.check().unwrap_err();
    assert!(
        bad(ProgressConfig::new().with_repos(vec!["nope".into()])).contains("progress.repos[0]")
    );
    assert!(
        bad(ProgressConfig::new().with_repos(vec!["a/b".into(), "A/B".into()])).contains("twice")
    );
    assert!(bad(ProgressConfig::new().with_release_repo("x")).contains("progress.releaseRepo"));
    assert!(
        bad(ProgressConfig::new().with_release_repo("acme/..")).contains("progress.releaseRepo")
    );
    assert!(
        bad(ProgressConfig::new().with_repos(vec!["../app".into()])).contains("progress.repos[0]")
    );
    assert!(
        bad(ProgressConfig::new().with_host("https://git.acme.example")).contains("progress.host")
    );
    for label in ["", "  ", "a,b", "a\nb", "a\"b", "a\\b", &"x".repeat(81)] {
        assert!(
            bad(ProgressConfig::new().with_owner_request_label(label))
                .contains("progress.ownerRequestLabel"),
            "{label:?}"
        );
    }
    let many: Vec<String> = (0..=50).map(|n| format!("acme/r{n}")).collect();
    assert!(bad(ProgressConfig::new().with_repos(many)).contains("more than"));
}

#[test]
fn the_repositories_are_the_ones_named_or_else_the_teams_each_once() {
    let config = node_with(vec![
        team("app", &["acme/app", "acme/web"], None),
        team("ops", &["ACME/App", "acme/ops"], None),
        team("gh", &["acme/inner"], Some("git.acme.example")),
    ]);
    let found = ProgressConfig::new().sites(&config);
    let seen: Vec<(Option<&str>, &str)> = found
        .iter()
        .map(|site| (site.host.as_deref(), site.repos[0].as_str()))
        .collect();
    assert_eq!(
        seen,
        [
            (None, "acme/app"),
            (None, "acme/web"),
            (None, "acme/ops"),
            (Some("git.acme.example"), "acme/inner")
        ]
    );
    let named = ProgressConfig::new()
        .with_repos(vec!["acme/only".into()])
        .with_host("git.acme.example")
        .sites(&config);
    assert_eq!(named.len(), 1);
    assert_eq!(named[0].host.as_deref(), Some("git.acme.example"));
}

#[test]
fn the_release_repository_is_the_setting_or_the_only_repository_and_else_none() {
    let one = node_with(vec![team("app", &["acme/app"], None)]);
    let site = ProgressConfig::new().release_site(&one).unwrap();
    assert_eq!(site.repos, ["acme/app"]);
    let many = node_with(vec![team("app", &["acme/app", "acme/web"], None)]);
    assert!(ProgressConfig::new().release_site(&many).is_none());
    let named = ProgressConfig::new().with_release_repo("acme/web");
    assert_eq!(named.release_site(&many).unwrap().repos, ["acme/web"]);
    assert!(ProgressConfig::new()
        .release_site(&node_with(vec![]))
        .is_none());
}
