mod support;

use desktop_client::{
    Error, MAX_RESPONSE_BYTES,
    inbox::{RequestKey, SourceKind},
};
use serde_json::json;
use support::*;

#[test]
fn shared_fixtures_keep_the_nodes_viewer_lists_and_composite_identity() {
    let inbox = FixtureTransport::new().client().inbox().unwrap();
    let keys: Vec<_> = inbox.requests().map(|row| row.key).collect();
    assert_eq!(
        keys,
        ["r-1", "r-2"].map(|id| RequestKey {
            org: "acme".into(),
            team: "app".into(),
            request: id.into()
        })
    );
    assert_eq!(inbox.waiting_people(), 1);
    let replica = FixtureTransport::new()
        .with("/api/me", 200, MEMBER)
        .with(TEAM_PATH, 200, REPLICA)
        .client()
        .inbox()
        .unwrap();
    assert_eq!(replica.requests().count(), 0);
    assert_eq!(replica.waiting_people(), 1);
    assert_eq!(replica.teams()[0].source.known_kind(), SourceKind::Replica);
    assert_ne!(
        keys[0],
        RequestKey {
            team: "other".into(),
            ..keys[0].clone()
        }
    );
    assert_ne!(
        keys[0],
        RequestKey {
            org: "other".into(),
            ..keys[0].clone()
        }
    );
}

#[test]
fn requests_rely_on_mine_and_waiting_without_guessing_unknown_permissions() {
    let body = changed(LOCAL, |value| {
        let base = value["view"]["requests"][0].clone();
        let requests: Vec<_> = ["owner", "team", "future", "unknown-kind", "not-mine"]
            .into_iter()
            .map(|id| {
                let mut request = base.clone();
                request["id"] = json!(id);
                if id == "unknown-kind" {
                    request["kind"] = json!("future");
                } else if id != "not-mine" {
                    request["waiting"] = json!(id);
                }
                request
            })
            .collect();
        value["view"]["requests"] = json!(requests);
        value["mine"] = json!(["owner", "team", "future", "unknown-kind"]);
    });
    let inbox = FixtureTransport::new()
        .with(TEAM_PATH, 200, body)
        .client()
        .inbox()
        .unwrap();
    let rows: Vec<_> = inbox.requests().collect();
    assert_eq!(
        rows.iter()
            .map(|row| row.key.request.as_str())
            .collect::<Vec<_>>(),
        ["owner", "unknown-kind"]
    );
    assert!(!rows[1].request.is_known_kind());
}

/// A request relayed to the owner (one the snapshot's `relayedFor` names) is one the owner answers for; the desktop does
/// not read that yet, so only a request in `mine` is listed, and nothing the desktop opens says someone else answers it.
#[test]
fn a_request_relayed_to_the_owner_is_listed_only_through_mine() {
    let body = changed(LOCAL, |value| {
        let mut relayed = value["view"]["requests"][0].clone();
        relayed["id"] = json!("relayed");
        value["view"]["requests"]
            .as_array_mut()
            .unwrap()
            .push(relayed);
        value["relayedFor"] = json!({"relayed": "Support seat"});
    });
    let inbox = FixtureTransport::new()
        .with(TEAM_PATH, 200, body)
        .client()
        .inbox()
        .unwrap();
    let keys: Vec<_> = inbox
        .requests()
        .map(|row| row.key.request.clone())
        .collect();
    assert_eq!(keys, ["r-1", "r-2"]);
}

#[test]
fn the_nodes_names_titles_and_texts_are_read_printable_from_both_answers() {
    let me = changed(ME, |value| {
        value["orgs"][0]["label"] = json!("Ac\u{202E}me");
    });
    let team = changed(LOCAL, |value| {
        let request = &mut value["view"]["requests"][0];
        request["title"] = json!("Ship\u{202E} it");
        request["thread"] = json!([{"from": "ali\u{202E}ce", "text": "one\ntwo\u{2066}", "at": "2026-01-02T00:00:00Z"}]);
    });
    let inbox = FixtureTransport::new()
        .with("/api/me", 200, me)
        .with(TEAM_PATH, 200, team)
        .client()
        .inbox()
        .unwrap();
    assert_eq!(inbox.me().orgs[0].label, "Ac?me");
    let request = &inbox.teams()[0].view.requests[0];
    assert_eq!(request.title, "Ship? it");
    let post = &request.thread.as_ref().unwrap()[0];
    assert_eq!(
        (post.from.as_str(), post.text.as_str()),
        ("ali?ce", "one\ntwo?")
    );
}

#[test]
fn replica_error_keeps_its_view_kind_and_both_timestamps() {
    let body = changed(REPLICA, |value| {
        value["source"]["error"] = json!("read failed");
        value["source"]["triedAt"] = json!("2026-11-24T12:01:00Z");
    });
    let inbox = FixtureTransport::new()
        .with(TEAM_PATH, 200, body)
        .client()
        .inbox()
        .unwrap();
    let source = &inbox.teams()[0].source;
    assert_eq!(source.known_kind(), SourceKind::Replica);
    assert_eq!(source.fetched_at.as_deref(), Some("2026-11-24T12:00:00Z"));
    assert_eq!(source.tried_at.as_deref(), Some("2026-11-24T12:01:00Z"));
    assert_eq!(source.error.as_deref(), Some("read failed"));
    assert_eq!(inbox.teams()[0].view.requests.len(), 2);
    let unknown = changed(LOCAL, |value| {
        value["source"]["kind"] = json!("future");
        value["future"] = json!([1, 2]);
    });
    let inbox = FixtureTransport::new()
        .with(TEAM_PATH, 200, unknown)
        .client()
        .inbox()
        .unwrap();
    assert_eq!(inbox.teams()[0].source.known_kind(), SourceKind::Unknown);
}

/// The errors of the teams a read could not read, after checking that it read no team and so holds no row.
fn failed_teams(fixture: &FixtureTransport) -> Vec<Error> {
    let inbox = fixture
        .client()
        .inbox()
        .expect("a team failing is not a failed read");
    assert!(inbox.teams().is_empty(), "a team that failed is not read");
    assert_eq!(inbox.requests().count(), 0);
    assert!(!inbox.is_complete());
    inbox.failed_teams().iter().map(|team| team.error).collect()
}

#[test]
fn missing_arrays_missing_source_and_bad_replicas_are_not_empty_success() {
    for key in ["mine", "waitingOnViewer", "source", "view"] {
        let body = changed(LOCAL, |value| {
            value.as_object_mut().unwrap().remove(key);
        });
        assert_eq!(
            failed_teams(&FixtureTransport::new().with(TEAM_PATH, 200, body)),
            [Error::InvalidResponse]
        );
    }
    let body = changed(REPLICA, |value| {
        value["source"].as_object_mut().unwrap().remove("triedAt");
    });
    assert_eq!(
        failed_teams(&FixtureTransport::new().with(TEAM_PATH, 200, body)),
        [Error::InvalidResponse]
    );
    let body = changed(ME, |value| {
        value.as_object_mut().unwrap().remove("orgs");
    });
    assert_eq!(
        FixtureTransport::new()
            .with("/api/me", 200, body)
            .client()
            .inbox()
            .unwrap_err(),
        Error::InvalidResponse
    );
    assert_eq!(
        failed_teams(&FixtureTransport::new().with(TEAM_PATH, 503, "unavailable")),
        [Error::Rejected(503)]
    );
}

#[test]
fn a_team_answer_must_match_the_requested_org_and_team() {
    for key in ["org", "team"] {
        let body = changed(LOCAL, |value| value["view"][key] = json!("other"));
        assert_eq!(
            failed_teams(&FixtureTransport::new().with(TEAM_PATH, 200, body)),
            [Error::InvalidResponse]
        );
    }
}

#[test]
fn swapped_team_answers_are_refused_even_when_the_combined_membership_matches() {
    let me = changed(ME, |value| {
        value["orgs"][0]["teams"] =
            json!([{"id":"app","label":"app"},{"id":"other","label":"other"}]);
    });
    let other = changed(LOCAL, |value| value["view"]["team"] = json!("other"));
    let fixture = FixtureTransport::new()
        .with("/api/me", 200, me)
        .with(TEAM_PATH, 200, other)
        .with("/api/orgs/acme/teams/other/view", 200, LOCAL);
    assert_eq!(
        failed_teams(&fixture),
        [Error::InvalidResponse, Error::InvalidResponse]
    );
}

#[test]
fn the_teams_read_are_kept_when_another_teams_read_fails() {
    let me = changed(ME, |value| {
        value["orgs"][0]["teams"] = json!([{"id":"app","label":"app"},{"id":"web","label":"web"}]);
    });
    let fixture = FixtureTransport::new().with("/api/me", 200, me).with(
        "/api/orgs/acme/teams/web/view",
        503,
        "unavailable",
    );
    let inbox = fixture.client().inbox().unwrap();
    assert_eq!(inbox.teams().len(), 1);
    assert_eq!(inbox.teams()[0].view.team, "app");
    assert!(inbox.requests().count() > 0, "the team read keeps its rows");
    assert!(!inbox.is_complete());
    assert_eq!(inbox.failed_teams().len(), 1);
    let failed = &inbox.failed_teams()[0];
    assert_eq!(
        (failed.org.as_str(), failed.team.as_str(), failed.error),
        ("acme", "web", Error::Rejected(503))
    );
    assert!(
        FixtureTransport::new()
            .client()
            .inbox()
            .unwrap()
            .is_complete(),
        "every team read"
    );
}

#[test]
fn duplicate_rows_and_unknown_mine_ids_are_rejected() {
    let repeated = changed(LOCAL, |value| {
        let first = value["view"]["requests"][0].clone();
        value["view"]["requests"]
            .as_array_mut()
            .unwrap()
            .push(first);
    });
    let unknown = changed(LOCAL, |value| value["mine"] = json!(["missing"]));
    for body in [repeated, unknown] {
        assert_eq!(
            failed_teams(&FixtureTransport::new().with(TEAM_PATH, 200, body)),
            [Error::InvalidResponse]
        );
    }
    let repeated_team = changed(ME, |value| {
        let team = value["orgs"][0]["teams"][0].clone();
        value["orgs"][0]["teams"].as_array_mut().unwrap().push(team);
    });
    let fixture = FixtureTransport::new().with("/api/me", 200, repeated_team);
    assert_eq!(
        fixture.client().inbox().unwrap_err(),
        Error::InvalidResponse
    );
    assert_eq!(
        fixture.calls().len(),
        2,
        "refuse duplicate teams before network reads"
    );
}

#[test]
fn invalid_node_path_ids_fail_before_any_team_read() {
    for field in ["org", "team"] {
        let me = changed(ME, |value| {
            if field == "org" {
                value["orgs"][0]["id"] = json!("../other");
            } else {
                value["orgs"][0]["teams"][0]["id"] = json!("app?token=value");
            }
        });
        let fixture = FixtureTransport::new().with("/api/me", 200, me);
        assert_eq!(
            fixture.client().inbox().unwrap_err(),
            Error::InvalidResponse
        );
        assert_eq!(fixture.calls().len(), 2);
    }
}

#[test]
fn every_guest_field_shape_removes_owner_only_changes_before_decoding() {
    assert_eq!(
        FixtureTransport::new()
            .with("/api/me", 200, ROOT_CHANGES)
            .client()
            .inbox()
            .unwrap()
            .me()
            .root_changes
            .len(),
        3
    );
    for shape in [json!(null), json!(false), json!({}), json!("future")] {
        let valid_owner_data = changed(ROOT_CHANGES, |value| value["guest"] = shape.clone());
        let inbox = FixtureTransport::new()
            .with("/api/me", 200, valid_owner_data)
            .client()
            .inbox()
            .unwrap();
        assert!(inbox.me().is_guest);
        assert!(inbox.me().root_changes.is_empty());
        let body = changed(ROOT_CHANGES, |value| {
            value["guest"] = shape;
            value["rootChanges"] = json!("owner-only data of an unknown shape");
        });
        let inbox = FixtureTransport::new()
            .with("/api/me", 200, body)
            .client()
            .inbox()
            .unwrap();
        assert!(inbox.me().is_guest);
        assert!(inbox.me().root_changes.is_empty());
    }
}

#[test]
fn oversized_transport_answers_are_refused_before_json_decoding() {
    let fixture =
        FixtureTransport::new().with("/api/about", 200, vec![b' '; MAX_RESPONSE_BYTES + 1]);
    assert_eq!(
        fixture.client().inbox().unwrap_err(),
        Error::ResponseTooLarge
    );
}

#[test]
fn missing_optional_posts_and_unknown_kind_do_not_hide_the_request() {
    let body = changed(LOCAL, |value| {
        value["view"]["requests"][0]["kind"] = json!("future");
        value["view"]["requests"][0]["future"] = json!({"anything":true});
    });
    let inbox = FixtureTransport::new()
        .with(TEAM_PATH, 200, body)
        .client()
        .inbox()
        .unwrap();
    assert_eq!(inbox.requests().count(), 2);
    assert!(inbox.requests().next().unwrap().request.thread.is_none());
}

#[test]
fn an_explanation_is_kept_only_from_a_node_that_lists_rich_requests() {
    let team = changed(LOCAL, |value| {
        value["view"]["requests"][0]["explanation"] =
            json!({"summary": "Pick a plan", "background": {}, "parts": []});
    });
    let explanation = |about: Option<String>| {
        let transport = FixtureTransport::new().with(TEAM_PATH, 200, &team);
        let transport = match about {
            Some(about) => transport.with("/api/about", 200, about),
            None => transport.with("/api/about", 404, ""),
        };
        let inbox = transport.client().inbox().unwrap();
        inbox.teams()[0].view.requests[0].explanation.clone()
    };
    assert!(
        ABOUT.contains("\"richRequests\""),
        "the sample node lists it"
    );
    assert_eq!(
        explanation(Some(ABOUT.to_owned())),
        Some(json!({"summary": "Pick a plan", "background": {}, "parts": []}))
    );
    let without = changed(ABOUT, |value| {
        let capabilities = value["capabilities"].as_array().unwrap();
        value["capabilities"] = json!(
            capabilities
                .iter()
                .filter(|name| *name != "richRequests")
                .collect::<Vec<_>>()
        );
    });
    assert_eq!(
        explanation(Some(without)),
        None,
        "a node that does not list it"
    );
    assert_eq!(explanation(None), None, "a node with no discovery");
}

#[test]
fn only_a_node_that_says_true_hides_titles() {
    for (shape, hides) in [
        (None, false),
        (Some(json!(false)), false),
        (Some(json!("true")), false),
        (Some(json!(true)), true),
    ] {
        let body = changed(ROOT_CHANGES, |value| {
            if let Some(shape) = shape.clone() {
                value["hidesTitles"] = shape;
            }
        });
        let inbox = FixtureTransport::new()
            .with("/api/me", 200, body)
            .client()
            .inbox()
            .unwrap();
        assert_eq!(inbox.me().hides_titles, hides, "{shape:?}");
    }
}
