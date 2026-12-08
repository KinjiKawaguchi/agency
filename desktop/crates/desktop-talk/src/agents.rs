use desktop_client::talk::{Agent, ConversationList};
use std::collections::BTreeSet;

/// What narrows the list of agents: words in a name or a team's name, and the teams chosen. Nothing chosen narrows
/// nothing.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AgentFilter {
    pub query: String,
    /// The keys of the chosen teams (`team_key`).
    pub teams: BTreeSet<String>,
}

/// A team of an agent, apart from another org's team of the same name.
fn team_key(agent: &Agent) -> String {
    format!("{}/{}", agent.org, agent.team)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TeamChoice {
    pub key: String,
    pub label: String,
}

/// The teams the agents are in, in the order they first appear; a label that two teams share is told apart by its org.
pub fn team_choices(agents: &[Agent]) -> Vec<TeamChoice> {
    let mut firsts: Vec<&Agent> = Vec::new();
    for agent in agents {
        if !firsts.iter().any(|seen| team_key(seen) == team_key(agent)) {
            firsts.push(agent);
        }
    }
    firsts
        .iter()
        .map(|agent| {
            let is_shared = firsts.iter().any(|other| {
                team_key(other) != team_key(agent) && other.team_label == agent.team_label
            });
            TeamChoice {
                key: team_key(agent),
                label: if is_shared {
                    format!("{} ({})", agent.team_label, agent.org)
                } else {
                    agent.team_label.clone()
                },
            }
        })
        .collect()
}

/// The agents the filter leaves, in their order. `offered` is the list the teams are chosen from: a search narrows the
/// rows but not the teams to choose from. A name or a team's name holds every word typed (in any case); the team is
/// one of those chosen that the list still has. A team that no agent of the list is in any more (its node could not be
/// read this time) cannot be chosen, so it narrows nothing.
pub fn filter_agents<'a>(
    agents: &'a [Agent],
    filter: &AgentFilter,
    offered: &[Agent],
) -> Vec<&'a Agent> {
    let query = filter.query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    let teams: BTreeSet<String> = team_choices(offered)
        .into_iter()
        .map(|choice| choice.key)
        .filter(|key| filter.teams.contains(key))
        .collect();
    agents
        .iter()
        .filter(|agent| teams.is_empty() || teams.contains(&team_key(agent)))
        .filter(|agent| {
            let haystack = format!("{} {}", agent.label, agent.team_label).to_lowercase();
            words.iter().all(|word| haystack.contains(word))
        })
        .collect()
}

/// How many agents, and how many of them wait for a reply: numbers the node gave about the agents it listed.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Counts {
    pub agents: usize,
    pub waiting: usize,
}

pub fn counts<'a>(agents: impl IntoIterator<Item = &'a Agent>) -> Counts {
    agents.into_iter().fold(
        Counts {
            agents: 0,
            waiting: 0,
        },
        |counts, agent| Counts {
            agents: counts.agents + 1,
            waiting: counts.waiting + usize::from(agent.is_awaiting_reply),
        },
    )
}

/// The replies not read in the whole list, as the node counts them: the sum over every agent listed (not over what a
/// search or a chosen team leaves), and only when the node gave a number for every one of them (0 is a number) and
/// every team was read. A partial sum is a lower bound, which must not look like the total.
pub fn total_unread(list: &ConversationList) -> Option<u64> {
    if !list.unavailable.is_empty() || list.agents.is_empty() {
        return None;
    }
    list.agents
        .iter()
        .map(|agent| agent.unread.map(u64::from))
        .sum()
}
