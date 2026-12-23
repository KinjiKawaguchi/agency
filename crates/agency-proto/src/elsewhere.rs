//! The tickets the live sessions of the org's other teams work on (docs/protocol.md, "Tickets worked on elsewhere"). A team's
//! harness leaves out of some findings an item that a running session of any team works on, and it knows only the sessions of
//! its own machine. The node holds the views of the org's teams, where each live agent lists what it holds, so it hands the
//! harness those tickets with the team whose agent holds each and the time of the view it read them from.
use crate::ids::Id;
use crate::view::{PersonKind, PersonState, TeamView};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use ts_rs::TS;

/// What a runtime lists in `Describe::features` when it takes `ticketsElsewhere` with `view`. The node sends none to a runtime
/// that does not list it.
pub const TICKETS_ELSEWHERE_FEATURE: &str = "ticketsElsewhere";

/// The most entries a `ticketsElsewhere` lists.
pub const MOST_ELSEWHERE: usize = 500;

/// A ticket a live session of another team works on, as the node's view of that team says.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct TicketElsewhere {
    /// The team whose agent holds it.
    pub team: Id,
    /// The ticket's item reference, `<repo>#<n>`.
    pub ticket: String,
    /// When the node received the view this is read from, to the second in UTC.
    pub as_of: String,
}

/// What a node hands a team's runtime of the tickets worked on elsewhere: at most `MOST_ELSEWHERE` of them, and how many more
/// there were.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HandedElsewhere {
    pub tickets: Vec<TicketElsewhere>,
    /// The entries that did not fit: 0 when the list is whole.
    pub left_out: u32,
}

/// Whether an item reference names a ticket: `<repo>#<n>`, a repository's name (ASCII letters, digits, `.`, `_` and `-`, at
/// most 100) and a number of an issue (1 to 10 digits, no leading zero).
pub fn is_ticket(reference: &str) -> bool {
    let Some((repo, number)) = reference.split_once('#') else {
        return false;
    };
    let is_repo_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    !repo.is_empty()
        && repo.len() <= 100
        && repo.chars().all(is_repo_char)
        && !number.is_empty()
        && number.len() <= 10
        && !number.starts_with('0')
        && number.chars().all(|c| c.is_ascii_digit())
}

/// Whether a person of a view is an agent whose session is live: it works or is idle. An agent that is away or whose state is not
/// known has no session the view vouches for, so what it holds is not taken as worked on.
fn is_live_agent(state: PersonState, kind: PersonKind) -> bool {
    kind == PersonKind::Agent && matches!(state, PersonState::Working | PersonState::Idle)
}

/// The tickets the live agents of a view hold, each once, in the view's order, as of `as_of`.
pub fn held_in(view: &TeamView, as_of: &str) -> Vec<TicketElsewhere> {
    let mut seen = HashSet::new();
    view.people
        .iter()
        .filter(|person| is_live_agent(person.state, person.kind))
        .flat_map(|person| person.holding.iter())
        .filter(|held| is_ticket(held) && seen.insert(held.as_str()))
        .map(|held| TicketElsewhere {
            team: view.team.clone(),
            ticket: held.clone(),
            as_of: as_of.to_owned(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn view(people: serde_json::Value) -> TeamView {
        serde_json::from_value(json!({
            "org": "acme", "team": "web", "label": "Web", "generatedAt": "2026-12-22T09:00:00Z",
            "people": people, "requests": [], "work": [], "epics": []
        }))
        .unwrap()
    }

    fn person(kind: &str, state: &str, holding: &[&str]) -> serde_json::Value {
        json!({ "id": "worker", "label": "worker", "kind": kind, "role": "member", "state": state,
                "status": "", "holding": holding })
    }

    fn tickets(found: &[TicketElsewhere]) -> Vec<&str> {
        found.iter().map(|one| one.ticket.as_str()).collect()
    }

    #[test]
    fn the_tickets_of_working_and_idle_agents_are_taken_once_each() {
        let found = held_in(
            &view(json!([
                person("agent", "working", &["app#1", "app#2"]),
                person("agent", "idle", &["app#2", "lib#30"]),
            ])),
            "2026-12-22T09:00:05Z",
        );
        assert_eq!(tickets(&found), vec!["app#1", "app#2", "lib#30"]);
        assert_eq!(
            serde_json::to_value(&found[0]).unwrap(),
            json!({ "team": "web", "ticket": "app#1", "asOf": "2026-12-22T09:00:05Z" })
        );
    }

    #[test]
    fn what_an_agent_away_or_unknown_or_a_human_holds_is_not_taken() {
        let found = held_in(
            &view(json!([
                person("agent", "away", &["app#1"]),
                person("agent", "unknown", &["app#2"]),
                person("human", "working", &["app#3"]),
            ])),
            "x",
        );
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn a_held_item_that_names_no_ticket_is_not_taken() {
        for reference in [
            "app",
            "#1",
            "app#",
            "app#01",
            "app#1a",
            "a b#1",
            "app#12345678901",
            "acme/app#1",
        ] {
            assert!(!is_ticket(reference), "{reference}");
        }
        for reference in ["app#1", "my.repo_2-x#4096"] {
            assert!(is_ticket(reference), "{reference}");
        }
    }

    #[test]
    fn a_member_it_does_not_know_is_refused() {
        let mut body = json!({ "team": "web", "ticket": "app#1", "asOf": "2026-12-22T09:00:05Z" });
        assert!(serde_json::from_value::<TicketElsewhere>(body.clone()).is_ok());
        body["title"] = json!("Fix the login");
        assert!(serde_json::from_value::<TicketElsewhere>(body).is_err());
    }
}
