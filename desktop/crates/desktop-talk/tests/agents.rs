mod support;

use desktop_client::talk::{Agent, ConversationList};
use desktop_talk::{
    AgentFilter, Counts, TeamChoice, counts, filter_agents, team_choices, total_unread,
};
use proptest::prelude::*;
use support::{agent, list, unread_team};

fn three() -> Vec<Agent> {
    vec![
        agent("acme", "app", "App", "lead", "Lead"),
        agent("acme", "app", "App", "swe-1", "SWE 1"),
        agent("acme", "web", "Web", "designer", "Designer"),
    ]
}

fn names<'a>(agents: &[&'a Agent]) -> Vec<&'a str> {
    agents
        .iter()
        .map(|agent| agent.talk_with.as_str())
        .collect()
}

fn filter(query: &str, teams: &[&str]) -> AgentFilter {
    AgentFilter {
        query: query.into(),
        teams: teams.iter().map(|key| (*key).to_owned()).collect(),
    }
}

#[test]
fn nothing_typed_and_nothing_chosen_narrows_nothing() {
    let agents = three();
    assert_eq!(
        names(&filter_agents(&agents, &AgentFilter::default(), &agents)),
        ["lead", "swe-1", "designer"]
    );
    assert_eq!(
        names(&filter_agents(&agents, &filter("  ", &[]), &agents)),
        ["lead", "swe-1", "designer"]
    );
}

#[test]
fn every_word_typed_is_in_a_name_or_a_teams_name_in_any_case() {
    let agents = three();
    assert_eq!(
        names(&filter_agents(&agents, &filter("SWE", &[]), &agents)),
        ["swe-1"]
    );
    assert_eq!(
        names(&filter_agents(&agents, &filter("app lead", &[]), &agents)),
        ["lead"]
    );
    assert_eq!(
        names(&filter_agents(&agents, &filter("lead app", &[]), &agents)),
        ["lead"]
    );
    assert_eq!(
        names(&filter_agents(&agents, &filter("app", &[]), &agents)),
        ["lead", "swe-1"]
    );
    assert!(filter_agents(&agents, &filter("lead web", &[]), &agents).is_empty());
    let school = vec![agent("a", "t", "École", "x", "X")];
    assert_eq!(
        names(&filter_agents(&school, &filter("ÉCOLE", &[]), &school)),
        ["x"]
    );
}

#[test]
fn a_chosen_team_keeps_only_its_agents_and_a_team_no_longer_listed_narrows_nothing() {
    let agents = three();
    assert_eq!(
        names(&filter_agents(&agents, &filter("", &["acme/web"]), &agents)),
        ["designer"]
    );
    assert_eq!(
        names(&filter_agents(
            &agents,
            &filter("", &["acme/app", "acme/web"]),
            &agents
        )),
        ["lead", "swe-1", "designer"]
    );
    assert_eq!(
        names(&filter_agents(
            &agents,
            &filter("", &["acme/gone"]),
            &agents
        )),
        ["lead", "swe-1", "designer"]
    );
}

#[test]
fn the_teams_to_choose_from_are_those_offered_not_those_a_search_left() {
    let agents = three();
    let left = filter_agents(&agents, &filter("designer", &["acme/app"]), &agents);
    assert!(
        left.is_empty(),
        "the chosen team has no agent named designer"
    );
    let narrowed = vec![agents[2].clone()];
    assert_eq!(
        names(&filter_agents(
            &narrowed,
            &filter("", &["acme/app"]),
            &narrowed
        )),
        ["designer"],
        "not offered: it narrows nothing"
    );
    assert!(
        filter_agents(&narrowed, &filter("", &["acme/app"]), &agents).is_empty(),
        "offered: it narrows"
    );
}

#[test]
fn the_choices_are_the_teams_in_the_order_they_first_appear_and_a_shared_label_names_its_org() {
    assert_eq!(
        team_choices(&three()),
        [
            TeamChoice {
                key: "acme/app".into(),
                label: "App".into()
            },
            TeamChoice {
                key: "acme/web".into(),
                label: "Web".into()
            }
        ]
    );
    let shared = vec![
        agent("acme", "app", "App", "a", "A"),
        agent("beta", "app", "App", "b", "B"),
        agent("acme", "app", "App", "c", "C"),
    ];
    assert_eq!(
        team_choices(&shared),
        [
            TeamChoice {
                key: "acme/app".into(),
                label: "App (acme)".into()
            },
            TeamChoice {
                key: "beta/app".into(),
                label: "App (beta)".into()
            }
        ]
    );
}

#[test]
fn the_counts_are_what_the_node_said_of_the_agents_listed() {
    let mut agents = three();
    agents[1].is_awaiting_reply = true;
    agents[2].is_awaiting_reply = true;
    assert_eq!(
        counts(&agents),
        Counts {
            agents: 3,
            waiting: 2
        }
    );
    assert_eq!(
        counts(&[]),
        Counts {
            agents: 0,
            waiting: 0
        }
    );
}

fn with_unread(counts: &[Option<u32>]) -> ConversationList {
    list(
        counts
            .iter()
            .enumerate()
            .map(|(index, unread)| {
                let mut one = agent("acme", "app", "App", &format!("a{index}"), "A");
                one.unread = *unread;
                one
            })
            .collect(),
    )
}

#[test]
fn the_total_is_the_nodes_numbers_added_and_only_when_it_gave_every_one() {
    assert_eq!(
        total_unread(&with_unread(&[Some(2), Some(0), Some(5)])),
        Some(7)
    );
    assert_eq!(total_unread(&with_unread(&[Some(0)])), Some(0));
    assert_eq!(total_unread(&with_unread(&[Some(2), None])), None);
    assert_eq!(total_unread(&with_unread(&[])), None);
    let mut partial = with_unread(&[Some(2)]);
    partial.unavailable = vec![unread_team("acme", "ios")];
    assert_eq!(total_unread(&partial), None);
    assert_eq!(
        total_unread(&with_unread(&[Some(u32::MAX), Some(u32::MAX)])),
        Some(2 * u64::from(u32::MAX))
    );
}

proptest! {
    /// A total is drawn only when it is the whole: every agent has a count and every team was read.
    #[test]
    fn a_total_is_never_a_partial_sum(counts in proptest::collection::vec(proptest::option::of(0u32..1000), 0..8), is_unread_team in any::<bool>()) {
        let mut answer = with_unread(&counts);
        if is_unread_team { answer.unavailable = vec![unread_team("acme", "ios")]; }
        let is_whole = !counts.is_empty() && !is_unread_team && counts.iter().all(Option::is_some);
        let sum: u64 = counts.iter().flatten().map(|count| u64::from(*count)).sum();
        prop_assert_eq!(total_unread(&answer), is_whole.then_some(sum));
    }
}
