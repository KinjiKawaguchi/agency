//! The routes only the node's owner reaches: those declared `owner_only`, whose data is the owner's alone (the org's
//! numbers, its history, its members, its tickets, the node's own measurements). The guard refuses anyone else on
//! them with the route's own words, a read too. It is one rule for every such route, read off the declarations, so a
//! new owner route needs its declaration and nothing else.
use agency_proto::refusal::RefusalCode;
use axum::http::Method;

/// Whether `path` fits `pattern`, the path of a declared route: a `{…}` stands for one non-empty segment.
fn fits(pattern: &str, path: &str) -> bool {
    let (wanted, given): (Vec<&str>, Vec<&str>) =
        (pattern.split('/').collect(), path.split('/').collect());
    wanted.len() == given.len()
        && wanted.iter().zip(&given).all(|(want, part)| {
            let is_any = want.starts_with('{') && want.ends_with('}');
            if is_any {
                !part.is_empty()
            } else {
                want == part
            }
        })
}

/// The words a request is refused with when it is not the owner's: those of the owner-only route it asks for, or none
/// when it asks for no such route. HEAD goes with GET.
pub(super) fn refusal_for(method: &Method, path: &str) -> Option<&'static str> {
    let method = if method == Method::HEAD {
        "GET"
    } else {
        method.as_str()
    };
    super::declared()
        .filter(|route| route.method == method && fits(route.path, path))
        .find_map(|route| route.owner_refusal())
}

/// The code that a refusal of the write carries for someone signed in as another than the owner, as its route declares it
/// (`Route::refused_with`).
pub(super) fn write_refusal(method: &Method, path: &str) -> Option<RefusalCode> {
    super::declared()
        .filter(|route| route.method == method.as_str() && fits(route.path, path))
        .find_map(|route| route.write_refusal())
}

/// Whether `path` is a write of a local agent (`Route::for_local_agents`), which a loopback client makes even on a
/// node with a sign-in.
pub(super) fn is_for_local_agents(method: &Method, path: &str) -> bool {
    super::declared().any(|route| {
        route.is_for_local_agents() && route.method == method.as_str() && fits(route.path, path)
    })
}

/// Whether the route the router chose (`template`, as `MatchedPath` names it) is one declared for local agents.
pub(super) fn declares_local_agents(method: &Method, template: &str) -> bool {
    super::declared().any(|route| {
        route.is_for_local_agents() && route.method == method.as_str() && route.path == template
    })
}

/// The refusal for a request that is not the owner's, or none: the decision the guard applies.
pub(super) fn refused(is_owner: bool, method: &Method, path: &str) -> Option<&'static str> {
    if is_owner {
        return None;
    }
    refusal_for(method, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_owner_route_is_found_by_a_path_of_its_shape_and_nothing_else_is() {
        let words = |method: Method, path: &str| refusal_for(&method, path);
        assert_eq!(
            words(Method::GET, "/api/orgs/acme/history"),
            Some("only the node's owner may read the org's history")
        );
        assert_eq!(
            words(Method::HEAD, "/api/orgs/acme/tickets"),
            Some("only the node's owner may read the org's tickets")
        );
        assert!(words(Method::POST, "/api/orgs/acme/outcomes/observations").is_some());
        assert!(words(Method::GET, "/api/metrics").is_some());
        assert!(words(Method::GET, "/api/orgs/acme/members").is_some());
        assert_eq!(
            words(Method::GET, "/api/orgs/acme/progress/projects"),
            Some("only the node's owner may read the org's progress")
        );
        for (method, path) in [
            (Method::GET, "/api/orgs/acme"),
            (Method::GET, "/api/orgs/acme/history/extra"),
            (Method::GET, "/api/orgs//history"),
            (Method::DELETE, "/api/orgs/acme/history"),
            (Method::GET, "/metrics"),
            (Method::GET, "/api/me"),
        ] {
            assert_eq!(words(method.clone(), path), None, "{method} {path}");
        }
    }

    #[test]
    fn the_owner_is_never_refused_and_anyone_else_is_on_an_owner_route_only() {
        assert_eq!(refused(true, &Method::GET, "/api/orgs/acme/history"), None);
        assert!(refused(false, &Method::GET, "/api/orgs/acme/history").is_some());
        assert_eq!(refused(false, &Method::GET, "/api/orgs/acme"), None);
    }

    #[test]
    fn no_owner_route_is_also_a_guests_or_a_claimants() {
        let mixed: Vec<String> = super::super::declared()
            .filter(|route| {
                route.owner_refusal().is_some()
                    && (route.is_for_guests() || route.is_for_claimants())
            })
            .map(|route| route.template())
            .collect();
        assert!(mixed.is_empty(), "{mixed:?}");
    }

    #[test]
    fn the_owner_routes_are_these_and_each_says_why_in_its_own_words() {
        let mut routes: Vec<_> = super::super::declared()
            .filter_map(|route| route.owner_refusal().map(|words| (route.template(), words)))
            .collect();
        routes.sort();
        let numbers = "only the node's owner may read or enter the org's numbers";
        let talks = "only the node's owner talks to agents";
        let tools = "only the node's owner, and the agents on its machine, use an agent's tools";
        let plugins = "only the node's owner reads and changes its plugins";
        assert_eq!(
            routes,
            [
                (
                    "DELETE /api/orgs/{org}/kpis/{kpi}/source".to_owned(),
                    plugins
                ),
                (
                    "DELETE /api/orgs/{org}/units/{unit}/plugins/{plugin}".to_owned(),
                    plugins
                ),
                ("GET /api/conversations".to_owned(), talks),
                (
                    "GET /api/funding".to_owned(),
                    "only the node's owner may read the nodes' funding"
                ),
                (
                    "GET /api/funding/forecast".to_owned(),
                    "only the node's owner may read the nodes' funding"
                ),
                (
                    "GET /api/metrics".to_owned(),
                    "only the node's owner may read its measurements"
                ),
                (
                    "GET /api/orgs/{org}/agent-messages".to_owned(),
                    "only the node's owner may read the org's agent messages"
                ),
                (
                    "GET /api/orgs/{org}/convergence".to_owned(),
                    "only the node's owner may read which version each node holds"
                ),
                (
                    "GET /api/orgs/{org}/draft".to_owned(),
                    "only the node's owner approves a draft of the org"
                ),
                (
                    "GET /api/orgs/{org}/draft/asked/{once}".to_owned(),
                    "only the node's owner approves a draft of the org"
                ),
                (
                    "GET /api/orgs/{org}/history".to_owned(),
                    "only the node's owner may read the org's history"
                ),
                ("GET /api/orgs/{org}/kpi-sources".to_owned(), plugins),
                (
                    "GET /api/orgs/{org}/members".to_owned(),
                    "only the node's owner may read the org's members"
                ),
                ("GET /api/orgs/{org}/outcomes".to_owned(), numbers),
                (
                    "GET /api/orgs/{org}/outcomes/observations".to_owned(),
                    numbers
                ),
                ("GET /api/orgs/{org}/outcomes/readings".to_owned(), numbers),
                (
                    "GET /api/orgs/{org}/permissions/{kind}/{id}".to_owned(),
                    "only the node's owner may read permissions"
                ),
                ("GET /api/orgs/{org}/plugins".to_owned(), plugins),
                (
                    "GET /api/orgs/{org}/progress".to_owned(),
                    "only the node's owner may read the org's progress"
                ),
                (
                    "GET /api/orgs/{org}/progress/projects".to_owned(),
                    "only the node's owner may read the org's progress"
                ),
                (
                    "GET /api/orgs/{org}/root-changes/{id}/approval".to_owned(),
                    "only the node's owner approves a change held for the root key"
                ),
                (
                    "GET /api/orgs/{org}/seats/{seat}/claim-link-status".to_owned(),
                    "invitation status not found"
                ),
                (
                    "GET /api/orgs/{org}/teams/{team}/agents/{name}/agent-messages".to_owned(),
                    tools
                ),
                (
                    "GET /api/orgs/{org}/teams/{team}/agents/{name}/directory".to_owned(),
                    tools
                ),
                (
                    "GET /api/orgs/{org}/teams/{team}/agents/{name}/requests".to_owned(),
                    tools
                ),
                (
                    "GET /api/orgs/{org}/teams/{team}/applied-decisions".to_owned(),
                    "only the node's owner may read a team's decision record"
                ),
                (
                    "GET /api/orgs/{org}/teams/{team}/conversations/{target}".to_owned(),
                    talks
                ),
                (
                    "GET /api/orgs/{org}/tickets".to_owned(),
                    "only the node's owner may read the org's tickets"
                ),
                (
                    "GET /api/orgs/{org}/units/{unit}/plugins".to_owned(),
                    plugins
                ),
                (
                    "GET /api/orgs/{org}/units/{unit}/readings".to_owned(),
                    numbers
                ),
                ("GET /api/plugins".to_owned(), plugins),
                ("POST /api/conversations/search".to_owned(), talks),
                (
                    "POST /api/devices/first".to_owned(),
                    "only the node's owner approves a first device with the account key"
                ),
                (
                    "POST /api/diagnostics".to_owned(),
                    "only the node's owner may send diagnostics"
                ),
                (
                    "POST /api/orgs/{org}/draft".to_owned(),
                    "only the node's owner approves a draft of the org"
                ),
                (
                    "POST /api/orgs/{org}/draft/approve".to_owned(),
                    "only the node's owner approves a draft of the org"
                ),
                (
                    "POST /api/orgs/{org}/kpis".to_owned(),
                    "only the node's owner adds a KPI"
                ),
                (
                    "POST /api/orgs/{org}/outcomes/observations".to_owned(),
                    numbers
                ),
                (
                    "POST /api/orgs/{org}/root-changes/{id}/approve".to_owned(),
                    "only the node's owner approves a change held for the root key"
                ),
                (
                    "POST /api/orgs/{org}/seats/{seat}/claim-link".to_owned(),
                    "only the node's owner makes a claim link"
                ),
                (
                    "POST /api/orgs/{org}/teams/{team}/agents/{name}/agent-messages".to_owned(),
                    tools
                ),
                (
                    "POST /api/orgs/{org}/teams/{team}/agents/{name}/ask".to_owned(),
                    tools
                ),
                (
                    "POST /api/orgs/{org}/teams/{team}/agents/{name}/close".to_owned(),
                    tools
                ),
                (
                    "POST /api/orgs/{org}/teams/{team}/agents/{name}/move-ticket".to_owned(),
                    tools
                ),
                (
                    "POST /api/orgs/{org}/teams/{team}/agents/{name}/reply".to_owned(),
                    tools
                ),
                (
                    "POST /api/orgs/{org}/teams/{team}/agents/{name}/talk-reply".to_owned(),
                    tools
                ),
                (
                    "POST /api/orgs/{org}/teams/{team}/agents/{name}/timeline".to_owned(),
                    tools
                ),
                (
                    "POST /api/orgs/{org}/teams/{team}/aims".to_owned(),
                    "only the node's owner changes the aim of a project"
                ),
                (
                    "POST /api/orgs/{org}/teams/{team}/aims/clear".to_owned(),
                    "only the node's owner changes the aim of a project"
                ),
                (
                    "POST /api/orgs/{org}/teams/{team}/conversations/{target}/read".to_owned(),
                    talks
                ),
                (
                    "POST /api/orgs/{org}/teams/{team}/talk-custody".to_owned(),
                    "only the node's owner says who may write to a team's agents"
                ),
                (
                    "POST /api/orgs/{org}/units/{unit}/budget".to_owned(),
                    "only the node's owner changes a unit's budget"
                ),
                (
                    "POST /api/orgs/{org}/units/{unit}/budget/clear".to_owned(),
                    "only the node's owner changes a unit's budget"
                ),
                (
                    "POST /api/orgs/{org}/units/{unit}/targets".to_owned(),
                    "only the node's owner changes a unit's target"
                ),
                (
                    "POST /api/orgs/{org}/units/{unit}/targets/clear".to_owned(),
                    "only the node's owner changes a unit's target"
                ),
                ("POST /api/plugins/{plugin}/off".to_owned(), plugins),
                ("POST /api/plugins/{plugin}/on".to_owned(), plugins),
                ("PUT /api/orgs/{org}/kpis/{kpi}/source".to_owned(), plugins),
                (
                    "PUT /api/orgs/{org}/units/{unit}/plugins/{plugin}".to_owned(),
                    plugins
                ),
            ]
        );
    }

    #[test]
    fn only_an_agents_writes_are_let_in_over_loopback_behind_a_sign_in() {
        let mut local: Vec<String> = super::super::declared()
            .filter(|route| route.is_for_local_agents())
            .map(|route| route.template())
            .collect();
        local.sort();
        assert_eq!(
            local,
            [
                "POST /api/orgs/{org}/teams/{team}/agents/{name}/agent-messages",
                "POST /api/orgs/{org}/teams/{team}/agents/{name}/ask",
                "POST /api/orgs/{org}/teams/{team}/agents/{name}/close",
                "POST /api/orgs/{org}/teams/{team}/agents/{name}/move-ticket",
                "POST /api/orgs/{org}/teams/{team}/agents/{name}/reply",
                "POST /api/orgs/{org}/teams/{team}/agents/{name}/talk-reply",
                "POST /api/orgs/{org}/teams/{team}/agents/{name}/timeline",
            ]
        );
        let ask = "/api/orgs/acme/teams/app/agents/backend/ask";
        assert!(is_for_local_agents(&Method::POST, ask));
        assert!(!is_for_local_agents(&Method::GET, ask));
        assert!(!is_for_local_agents(&Method::POST, "/api/push/tokens"));
        assert!(!is_for_local_agents(&Method::POST, &format!("{ask}/again")));
    }
}
