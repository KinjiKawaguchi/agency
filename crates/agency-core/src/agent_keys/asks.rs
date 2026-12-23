//! The requests agents filed with an agent key (`agent-asks.json`, docs/data.md), so that the view the node serves says
//! so (`Request::via`): the node keeps the mark itself, and a runtime has no say in it. An entry is kept while its
//! request is in the team's view, or was filed after the view that would judge it was read, and marked once its key is
//! revoked. It is written under the grants' lock, which the
//! CLI's revoke holds too.
use crate::error::Result;
use crate::ports::AgentKeyStore;
use agency_proto::clock::{self, OffsetDateTime};
use agency_proto::view::{VIA_AGENT_KEY, VIA_REVOKED_AGENT_KEY};
use agency_proto::{Id, TeamView};
use serde::{Deserialize, Serialize};

/// A request an agent filed with an agent key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentAsk {
    pub org: Id,
    pub team: Id,
    /// The request's id, as the runtime gave it.
    pub request: String,
    /// The agent that filed it.
    pub participant: String,
    /// The fingerprint of the key it was filed with.
    pub fingerprint: String,
    pub at: String,
    /// When that key was revoked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub revoked_at: Option<String>,
}

/// What a request just filed with a key is, and the view of its team it was filed against.
pub struct Filed<'a> {
    pub org: &'a Id,
    pub team: &'a Id,
    pub participant: &'a str,
    pub request: &'a str,
    pub fingerprint: &'a str,
    /// The view of the team (both turns) read before the request was filed: an entry of the team filed before
    /// `read_at` whose request is not in it is dropped.
    pub open: &'a TeamView,
    /// When the node began to read `open`, by its clock. An entry filed since may be missing from it, as another keyed
    /// ask files its request while this one waits for the runtime, so it is kept.
    pub read_at: OffsetDateTime,
}

/// Notes a request filed with a key, and drops the entries of its team whose request has left the team's view. The
/// request is marked revoked at once when its key no longer holds by the grants read under the lock: a revoke can run
/// while the runtime files the request, after the key was admitted and before the request is noted.
pub fn note_ask(
    store: &(impl AgentKeyStore + ?Sized),
    filed: &Filed,
    now: OffsetDateTime,
) -> Result<()> {
    let _lock = store.lock_agent_keys(true)?;
    let holds = super::holding(&store.agent_keys()?, now).contains(filed.fingerprint);
    let kept: Vec<AgentAsk> = store
        .agent_asks()?
        .into_iter()
        .filter(|ask| !has_left(ask, filed))
        .collect();
    let filed = AgentAsk {
        org: filed.org.clone(),
        team: filed.team.clone(),
        request: filed.request.to_owned(),
        participant: filed.participant.to_owned(),
        fingerprint: filed.fingerprint.to_owned(),
        at: clock::format(now),
        revoked_at: (!holds).then(|| clock::format(now)),
    };
    store.save_agent_asks(&[kept, vec![filed]].concat())
}

/// Whether `ask` is of `filed`'s team, was filed before `filed.open` was read, and its request is not in that view: a
/// request that left the view is gone for good. Times are kept to the second, so an entry of the second the read
/// began in is kept, and so is one whose time does not parse.
fn has_left(ask: &AgentAsk, filed: &Filed) -> bool {
    let read_at = filed.read_at.replace_nanosecond(0).unwrap_or(filed.read_at);
    (&ask.org, &ask.team) == (filed.org, filed.team)
        && clock::parse(&ask.at).is_some_and(|at| at < read_at)
        && !filed
            .open
            .requests
            .iter()
            .any(|request| request.id == ask.request)
}

/// The asks with those of the key `fingerprint` marked revoked at `now`. The caller holds the grants' lock.
pub(super) fn revoked(
    asks: Vec<AgentAsk>,
    fingerprint: &str,
    now: OffsetDateTime,
) -> Vec<AgentAsk> {
    asks.into_iter()
        .map(
            |ask| match ask.fingerprint == fingerprint && ask.revoked_at.is_none() {
                true => AgentAsk {
                    revoked_at: Some(clock::format(now)),
                    ..ask
                },
                false => ask,
            },
        )
        .collect()
}

/// `view` with each request's `via` as this node's record says, whatever the runtime said of it.
pub fn marked(view: TeamView, asks: &[AgentAsk]) -> TeamView {
    let via_of = |id: &str| {
        asks.iter()
            .find(|ask| (&ask.org, &ask.team, ask.request.as_str()) == (&view.org, &view.team, id))
            .map(|ask| match ask.revoked_at {
                Some(_) => VIA_REVOKED_AGENT_KEY,
                None => VIA_AGENT_KEY,
            })
            .map(str::to_owned)
    };
    let requests = view
        .requests
        .iter()
        .cloned()
        .map(|request| agency_proto::view::Request {
            via: via_of(&request.id),
            ..request
        })
        .collect();
    TeamView { requests, ..view }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(request: &str, fingerprint: &str) -> AgentAsk {
        AgentAsk {
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            request: request.into(),
            participant: "backend".into(),
            fingerprint: fingerprint.into(),
            at: "2026-12-03T10:00:00Z".into(),
            revoked_at: None,
        }
    }

    /// acme/app's view with the one request of the explanation sample, as read at `read_at`.
    fn open_view() -> TeamView {
        let request: agency_proto::view::Request = serde_json::from_str(include_str!(
            "../../../../testdata/request-explanation.sample.json"
        ))
        .unwrap();
        TeamView {
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            label: "App".into(),
            generated_at: agency_proto::Timestamp::parse("2026-12-03T12:00:00Z").unwrap(),
            people: vec![],
            requests: vec![request],
            work: vec![],
            epics: vec![],
            needs_members: None,
        }
    }

    #[test]
    fn an_entry_is_dropped_only_when_filed_before_the_view_was_read_and_not_in_it() {
        let view = open_view();
        let in_view = view.requests[0].id.clone();
        let (acme, app) = (Id::parse("acme").unwrap(), Id::parse("app").unwrap());
        let filed = Filed {
            org: &acme,
            team: &app,
            participant: "backend",
            request: "new",
            fingerprint: "k1",
            open: &view,
            read_at: clock::parse("2026-12-03T12:00:00Z").unwrap()
                + clock::Duration::milliseconds(400),
        };
        let at = |request: &str, at: &str| AgentAsk {
            at: at.into(),
            ..ask(request, "k1")
        };
        assert!(has_left(&at("gone", "2026-12-03T11:59:59Z"), &filed));
        assert!(
            !has_left(&at(&in_view, "2026-12-03T11:59:59Z"), &filed),
            "in the view"
        );
        assert!(
            !has_left(&at("meanwhile", "2026-12-03T12:00:00Z"), &filed),
            "the second the read began in"
        );
        assert!(
            !has_left(&at("meanwhile", "2026-12-03T12:00:01Z"), &filed),
            "filed after the read"
        );
        assert!(!has_left(&at("unknown", "not a time"), &filed));
        let elsewhere = AgentAsk {
            team: Id::parse("web").unwrap(),
            ..at("gone", "2026-12-03T11:59:59Z")
        };
        assert!(!has_left(&elsewhere, &filed), "another team's");
    }

    /// A request id is the runtime's own, so two teams of a node may each have one of the same id: only the team the
    /// key filed it in says so.
    #[test]
    fn a_request_is_marked_only_in_the_team_and_org_it_was_filed_in() {
        let view = open_view();
        let filed = AgentAsk {
            request: view.requests[0].id.clone(),
            ..ask("", "k1")
        };
        let via = |org: &str, team: &str| {
            let other = TeamView {
                org: Id::parse(org).unwrap(),
                team: Id::parse(team).unwrap(),
                ..view.clone()
            };
            marked(other, std::slice::from_ref(&filed)).requests[0]
                .via
                .clone()
        };
        assert_eq!(via("acme", "app").as_deref(), Some(VIA_AGENT_KEY));
        assert_eq!(
            via("acme", "web"),
            None,
            "another team's request of the same id"
        );
        assert_eq!(
            via("beta", "app"),
            None,
            "another org's team of the same name"
        );
    }

    #[test]
    fn a_revoke_marks_only_its_keys_asks_and_keeps_the_first_time() {
        let first = clock::parse("2026-12-03T11:00:00Z").unwrap();
        let later = clock::parse("2026-12-03T12:00:00Z").unwrap();
        let marked = revoked(vec![ask("a-1", "k1"), ask("a-2", "k2")], "k1", first);
        let times: Vec<Option<&str>> = marked.iter().map(|one| one.revoked_at.as_deref()).collect();
        assert_eq!(times, [Some("2026-12-03T11:00:00Z"), None]);
        let again = revoked(marked, "k1", later);
        assert_eq!(again[0].revoked_at.as_deref(), Some("2026-12-03T11:00:00Z"));
    }
}

/// #1940 (AgencyRed): a keyed ask admitted before its key is revoked, and noted after the revoke ran (the runtime's
/// call sits between the two), keeps the plain `agent-key` mark: note_ask never reads the grants it is locked with.
#[cfg(test)]
mod red_revoke_then_note {
    use super::*;
    use crate::agent_keys::AgentKeyGrant;
    use std::sync::Mutex;

    struct Store {
        grants: Vec<AgentKeyGrant>,
        asks: Mutex<Vec<AgentAsk>>,
    }

    impl AgentKeyStore for Store {
        fn agent_keys(&self) -> Result<Vec<AgentKeyGrant>> {
            Ok(self.grants.clone())
        }
        fn save_agent_keys(&self, _: &[AgentKeyGrant]) -> Result<()> {
            Ok(())
        }
        fn lock_agent_keys(&self, _: bool) -> Result<Option<Box<dyn Send>>> {
            Ok(None)
        }
        fn agent_asks(&self) -> Result<Vec<AgentAsk>> {
            Ok(self.asks.lock().unwrap().clone())
        }
        fn save_agent_asks(&self, asks: &[AgentAsk]) -> Result<()> {
            *self.asks.lock().unwrap() = asks.to_vec();
            Ok(())
        }
    }

    #[test]
    fn a_request_noted_after_its_key_was_revoked_is_marked_revoked() {
        let key = agency_proto::keys::AccountKey::from_seed([7; 32]).public();
        let fingerprint = key.fingerprint();
        let (acme, app) = (Id::parse("acme").unwrap(), Id::parse("app").unwrap());
        let revoked_grant = AgentKeyGrant {
            org: acme.clone(),
            team: app.clone(),
            participant: "backend".into(),
            public_key: key,
            added_at: "2026-12-03T10:00:00Z".into(),
            expires_at: "2026-12-10T10:00:00Z".into(),
            revoked_at: Some("2026-12-03T12:00:00Z".into()),
            last_used_at: None,
            last_caller: None,
            callers: Vec::new(),
        };
        let store = Store {
            grants: vec![revoked_grant],
            asks: Mutex::new(vec![]),
        };
        let view = TeamView {
            requests: vec![],
            ..open_view_for_red()
        };
        let filed = Filed {
            org: &acme,
            team: &app,
            participant: "backend",
            request: "filed-before-the-revoke",
            fingerprint: &fingerprint,
            open: &view,
            read_at: clock::parse("2026-12-03T11:59:59Z").unwrap(),
        };
        note_ask(
            &store,
            &filed,
            clock::parse("2026-12-03T12:00:01Z").unwrap(),
        )
        .unwrap();
        let mut shown = view.clone();
        let request: agency_proto::view::Request = serde_json::from_str(include_str!(
            "../../../../testdata/request-explanation.sample.json"
        ))
        .unwrap();
        shown.requests = vec![agency_proto::view::Request {
            id: "filed-before-the-revoke".into(),
            ..request
        }];
        let via = marked(shown, &store.agent_asks().unwrap()).requests[0]
            .via
            .clone();
        assert_eq!(
            via.as_deref(),
            Some(VIA_REVOKED_AGENT_KEY),
            "the key is revoked, the mark says {via:?}"
        );
    }

    fn open_view_for_red() -> TeamView {
        TeamView {
            org: Id::parse("acme").unwrap(),
            team: Id::parse("app").unwrap(),
            label: "App".into(),
            generated_at: agency_proto::Timestamp::parse("2026-12-03T12:00:00Z").unwrap(),
            people: vec![],
            requests: vec![],
            work: vec![],
            epics: vec![],
            needs_members: None,
        }
    }
}
