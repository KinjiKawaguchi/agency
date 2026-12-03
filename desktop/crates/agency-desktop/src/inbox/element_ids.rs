//! Element ids built from scoped keys, never from labels. A part of a key may hold `-` (an org, a team, a request or
//! a participant) or `:` (an origin), so each part is written after its length: two different keys never share an
//! element id, and with it a row's or a button's state.
use desktop_inbox::{AuthorKey, ItemKey, Scope};

/// The parts, each as its length in bytes, `:` and the part, joined with `-`.
fn element_id(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|part| format!("{}:{part}", part.len()))
        .collect::<Vec<_>>()
        .join("-")
}

/// A row: the request in its team, or the change in its org.
pub(super) fn row_id(key: &ItemKey) -> String {
    let org = key.org();
    let (account, id) = (org.account.origin(), org.account.id());
    let parts = match key {
        ItemKey::Request { team, request } => {
            element_id(&[account, id, &org.org, &team.team, request])
        }
        ItemKey::RootChange { change, .. } => element_id(&[account, id, &org.org, change]),
    };
    format!("row-{parts}")
}

/// An org or a team chosen as a place.
pub(super) fn scope_id(scope: &Scope) -> String {
    match scope {
        Scope::Org(org) => element_id(&[org.account.origin(), org.account.id(), &org.org]),
        Scope::Team(team) => element_id(&[
            team.org.account.origin(),
            team.org.account.id(),
            &team.org.org,
            &team.team,
        ]),
    }
}

/// A participant in its team.
pub(super) fn author_id(author: &AuthorKey) -> String {
    let team = &author.team;
    element_id(&[
        team.org.account.origin(),
        team.org.account.id(),
        &team.org.org,
        &team.team,
        &author.participant,
    ])
}

/// The ending of the row id of request or change `id`.
#[cfg(test)]
pub(super) fn row_ending(id: &str) -> String {
    format!("-{}", element_id(&[id]))
}

#[cfg(test)]
mod tests {
    use super::{author_id, row_id, scope_id};
    use desktop_inbox::{AccountKey, AuthorKey, ItemKey, OrgKey, Scope, TeamKey};

    fn team(org: &str, team: &str) -> TeamKey {
        let account = AccountKey::new("http://127.0.0.1:4700", "alice").unwrap();
        TeamKey {
            org: OrgKey {
                account,
                org: org.into(),
            },
            team: team.into(),
        }
    }

    /// Org `a-b` with team `c`, and org `a` with team `b-c`, read alike when joined with `-`.
    #[test]
    fn keys_that_read_alike_when_joined_with_a_dash_have_their_own_ids() {
        let (first, second) = (team("a-b", "c"), team("a", "b-c"));
        let request = |team: &TeamKey| ItemKey::Request {
            team: team.clone(),
            request: "r".into(),
        };
        assert_ne!(row_id(&request(&first)), row_id(&request(&second)));
        let place = |team: &TeamKey| Scope::Team(team.clone());
        assert_ne!(scope_id(&place(&first)), scope_id(&place(&second)));
        assert_ne!(
            scope_id(&Scope::Org(team("a-b", "x").org)),
            scope_id(&Scope::Team(team("a", "b"))),
            "an org and a team of another org"
        );
        let author = |team: TeamKey, participant: &str| AuthorKey {
            team,
            participant: participant.into(),
        };
        assert_ne!(
            author_id(&author(team("a", "c"), "d-e")),
            author_id(&author(team("a", "c-d"), "e"))
        );
        let change = ItemKey::RootChange {
            org: team("a", "x").org,
            change: "b-c-r".into(),
        };
        assert_ne!(
            row_id(&change),
            row_id(&request(&first)),
            "a change and a request"
        );
    }
}
