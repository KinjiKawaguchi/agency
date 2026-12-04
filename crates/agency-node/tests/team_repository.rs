//! The repository a team's delivery numbers come from, given to the owner's clients in `GET /api/me` (`TeamRef`
//! `repository`) so that a bare `#123` in the team's text can link to its issue or pull request: only when the team has
//! exactly one repository, on github.com.
mod common;

use common::{alice, body, get, id, joined_bob, Running};
use serde_json::Value;

/// The `repository` the first team of the first org has in `/api/me`, left out as `None`.
async fn repository_of_the_team(running: &Running) -> Option<String> {
    let (status, me) = body(get(running, "/api/me").send().await.unwrap()).await;
    assert_eq!(status, 200);
    let team = &me["orgs"][0]["teams"][0];
    assert!(
        team.get("repository").is_none_or(Value::is_string),
        "a repository is a text or it is left out, never null: {team}"
    );
    team["repository"].as_str().map(str::to_owned)
}

fn delivers_from(
    running: &Running,
    change: impl FnOnce(agency_core::config::HostedTeam) -> agency_core::config::HostedTeam,
) {
    running
        .node
        .update_config(|config| config.teams[0] = change(config.teams[0].clone()))
        .unwrap();
}

#[tokio::test]
async fn a_team_with_one_repository_gives_it() {
    let (alice, _) = alice().await;
    delivers_from(&alice, |team| team.with_delivery(vec!["acme/app".into()]));
    assert_eq!(
        repository_of_the_team(&alice).await.as_deref(),
        Some("acme/app")
    );
}

#[tokio::test]
async fn a_team_that_shares_its_one_repository_with_others_still_gives_it() {
    let (alice, _) = alice().await;
    delivers_from(&alice, |team| {
        team.with_delivery(vec!["acme/mono".into()])
            .with_team_value("Team", "app")
    });
    assert_eq!(
        repository_of_the_team(&alice).await.as_deref(),
        Some("acme/mono")
    );
}

#[tokio::test]
async fn a_team_with_no_repository_or_several_gives_none() {
    let (alice, _) = alice().await;
    assert_eq!(repository_of_the_team(&alice).await, None, "no delivery");

    delivers_from(&alice, |team| team.with_delivery(vec![]));
    assert_eq!(repository_of_the_team(&alice).await, None, "an empty list");

    delivers_from(&alice, |team| {
        team.with_delivery(vec!["acme/app".into(), "acme/web".into()])
    });
    assert_eq!(
        repository_of_the_team(&alice).await,
        None,
        "two repositories"
    );
}

#[tokio::test]
async fn a_repository_on_another_github_host_is_not_given() {
    // A client links to github.com; the repository of a GitHub Enterprise Server is not there.
    let (alice, _) = alice().await;
    delivers_from(&alice, |team| {
        team.with_delivery_on("github.example.com", vec!["acme/app".into()])
    });
    assert_eq!(repository_of_the_team(&alice).await, None);

    delivers_from(&alice, |team| {
        team.with_delivery_on("GitHub.com", vec!["acme/app".into()])
    });
    assert_eq!(
        repository_of_the_team(&alice).await.as_deref(),
        Some("acme/app"),
        "github.com, in any case, is no other host"
    );
}

#[tokio::test]
async fn a_team_on_another_node_gives_none() {
    let (alice, _) = alice().await;
    delivers_from(&alice, |team| team.with_delivery(vec!["acme/app".into()]));
    alice
        .node
        .update_config(|config| {
            config.teams[0].people.insert("reviewer".into(), id("bob"));
        })
        .unwrap();
    let bob = joined_bob(&alice).await;
    let (_, me) = body(get(&bob, "/api/me").send().await.unwrap()).await;
    assert_eq!(me["orgs"][0]["teams"][0]["location"], "remote");
    assert_eq!(
        repository_of_the_team(&bob).await,
        None,
        "bob's node does not know where the team delivers from"
    );
}

#[tokio::test]
async fn a_repository_that_is_not_written_owner_name_is_not_given() {
    // The node gives a client a name a client links to, so a typo in the configuration never reaches it.
    let (alice, _) = alice().await;
    for typo in [
        "acme",
        "acme/",
        "/app",
        "acme/app/extra",
        "acme/ap p",
        "../app",
        "acme/app#1",
        "",
    ] {
        delivers_from(&alice, |team| team.with_delivery(vec![typo.into()]));
        assert_eq!(repository_of_the_team(&alice).await, None, "{typo:?}");
    }
}
