//! What an older view may say, and until when.
use super::*;
use agency_proto::org::{Person, Root};
use agency_proto::org_units::Agent;
use agency_proto::{AccountKey, Timestamp};
use proptest::prelude::*;
use serde_json::json;

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

/// `n` seconds after noon.
fn second(n: i64) -> OffsetDateTime {
    clock::parse("2026-11-24T12:00:00Z").unwrap() + Duration::seconds(n)
}

fn hosted(people: BTreeMap<String, Id>) -> HostedTeam {
    let runtime = RuntimeCommand::of(vec!["true".into()]);
    HostedTeam::new(id("acme"), id("app"), id("alice"), runtime).with_people(people)
}

fn definition(agents: &BTreeSet<u8>, members: &BTreeSet<u8>) -> OrgDefinition {
    let key = AccountKey::from_seed([1; 32]).public();
    let mut definition = OrgDefinition::new(
        id("acme"),
        "Acme".into(),
        Root::new(id("alice"), key.clone()),
        "2026-11-01T00:00:00Z".into(),
    )
    .with_agents(
        agents
            .iter()
            .map(|n| Agent::new(id(&format!("i{n}")), "A", None))
            .collect(),
    );
    definition.people = members
        .iter()
        .map(|n| Person::new(id(&format!("i{n}")), "P", id(&format!("i{n}")), key.clone()))
        .collect();
    definition
}

/// A view made `made` seconds after noon that shows `people`, each a name with its kind.
fn view(made: i64, people: &[(&str, &str)]) -> TeamView {
    let people = people
        .iter()
        .map(|(name, kind)| {
            serde_json::from_value(json!({
                "id": name, "label": name, "kind": kind, "role": "member", "state": "idle", "status": "", "holding": []
            }))
            .unwrap()
        })
        .collect();
    TeamView {
        org: id("acme"),
        team: id("app"),
        label: "App".into(),
        generated_at: Timestamp::parse(&clock::format(second(made))).unwrap(),
        people,
        requests: vec![],
        work: vec![],
        epics: vec![],
        needs_members: None,
    }
}

fn failed(status: u16, message: &str) -> RuntimeError {
    RuntimeError {
        status,
        message: message.into(),
    }
}

/// Notes a view of the agent `builder`, read and made at `at`.
fn notes(views: &LastViews, at: i64) {
    let answer = Ok(view(at, &[("builder", "agent")]));
    views.note(&hosted([].into()), second(at), &answer, || second(at));
}

fn kept_at(views: &LastViews, now: i64) -> Option<OffsetDateTime> {
    let older = views.older(&hosted([].into()), || second(now));
    older.map(|older| older.at)
}

#[test]
fn a_view_is_gone_by_for_five_minutes_after_its_time_and_no_longer() {
    let views = LastViews::default();
    assert_eq!(kept_at(&views, 0), None);
    notes(&views, 0);
    assert_eq!(kept_at(&views, 300), Some(second(0)));
    assert_eq!(kept_at(&views, 301), None);
}

/// An adapter gives a view again for up to a minute, so the time counts from when the runtime made it.
#[test]
fn the_time_of_a_view_is_when_the_runtime_made_it_and_no_later_than_the_read_of_it() {
    for (made, expected) in [(40, 40), (104, 100)] {
        let views = LastViews::default();
        let answer = Ok(view(made, &[("builder", "agent")]));
        views.note(&hosted([].into()), second(100), &answer, || second(110));
        assert_eq!(kept_at(&views, 110), Some(second(expected)));
    }
}

/// A view whose time is between the two sessions says nothing of the first, although the second came after the clock was
/// set back.
#[test]
fn a_session_that_begins_after_the_clock_was_set_back_does_not_hide_the_one_before() {
    let views = LastViews::default();
    let begins = |at: i64| views.note_session(&id("acme"), &id("app"), "builder", || second(at));
    begins(100);
    begins(50);
    notes(&views, 95);
    let team = hosted([].into());
    let older = views.older(&team, || second(97)).unwrap();
    let unsure = views.unsure_of(&older, &team, || second(97));
    assert!(unsure.contains("builder"), "{unsure:?}");
}

#[test]
fn a_view_read_earlier_and_answered_later_does_not_take_the_place_of_a_newer_one() {
    let views = LastViews::default();
    notes(&views, 20);
    let slow = Ok(view(10, &[("former", "agent")]));
    views.note(&hosted([].into()), second(10), &slow, || second(30));
    let older = views.older(&hosted([].into()), || second(30)).unwrap();
    assert_eq!(older.at, second(20));
    assert_eq!(
        older.names(None, &hosted([].into())),
        BTreeSet::from(["builder"])
    );
}

#[test]
fn a_failure_that_is_the_runtimes_word_forgets_the_view_and_silence_does_not() {
    let team = hosted([].into());
    let stalled = format!("{} 20 seconds", RuntimeError::STALL_PREFIX);
    let untaken = format!("{}: it is of another team", RuntimeError::UNTAKEN_PREFIX);
    for (error, is_forgotten) in [
        (failed(503, &stalled), false),
        (failed(503, "cannot start the team runtime"), false),
        (failed(503, &untaken), true),
        (failed(404, "no such team"), true),
        (failed(500, "the read stopped"), true),
    ] {
        let views = LastViews::default();
        notes(&views, 0);
        views.note(&team, second(5), &Err(error.clone()), || second(6));
        assert_eq!(kept_at(&views, 6).is_none(), is_forgotten, "{error:?}");
    }
}

#[test]
fn a_refusal_of_an_earlier_read_does_not_forget_a_view_read_since() {
    let views = LastViews::default();
    notes(&views, 20);
    let refusal = Err(failed(404, "no such team"));
    views.note(&hosted([].into()), second(10), &refusal, || second(30));
    assert_eq!(kept_at(&views, 30), Some(second(20)));
}

#[test]
fn a_team_hosted_anew_has_no_view_yet() {
    let views = LastViews::default();
    notes(&views, 0);
    let command = RuntimeCommand::of(vec!["another".into()]);
    let anew = HostedTeam::new(id("acme"), id("app"), id("alice"), command);
    assert!(views.older(&anew, || second(1)).is_none());
    assert!(kept_at(&views, 1).is_some());
    views.keep_only(&[hosted([].into())]);
    assert!(kept_at(&views, 1).is_some());
    views.keep_only(&[]);
    assert!(kept_at(&views, 1).is_none());
}

#[test]
fn a_view_of_one_team_is_not_gone_by_for_another() {
    let views = LastViews::default();
    notes(&views, 0);
    let runtime = RuntimeCommand::of(vec!["true".into()]);
    for (org, team) in [("acme", "web"), ("other", "app")] {
        let other = HostedTeam::new(id(org), id(team), id("alice"), runtime.clone());
        assert!(views.older(&other, || second(1)).is_none(), "{org}/{team}");
    }
}

/// A read that ends before it began, by a clock that was set back meanwhile, says no time to keep its view by.
#[test]
fn a_view_whose_read_the_clock_went_back_in_is_not_kept() {
    let views = LastViews::default();
    let answer = Ok(view(50, &[("builder", "agent")]));
    views.note(&hosted([].into()), second(100), &answer, || second(60));
    assert_eq!(kept_at(&views, 60), None);
    assert_eq!(kept_at(&views, 110), None);
}

#[test]
fn the_log_is_to_say_it_once_an_hour_for_each_team() {
    let views = LastViews::default();
    let team = hosted([].into());
    let is_to_say = |at| views.is_to_say(&team, || second(at));
    assert!(is_to_say(0));
    assert!(!is_to_say(1));
    assert!(!is_to_say(3599));
    assert!(is_to_say(3600));
}

/// What happens to a team, in seconds, names `n<0..4>` and ids `i<0..4>`.
#[derive(Clone, Debug)]
enum Event {
    Passes(i64),
    /// The clock is set back.
    GoesBack(i64),
    /// A view comes whose read took so long, made so long before the read began (or, when negative, after), with each
    /// name an agent, a person, both, or not there.
    Views {
        took: i64,
        made_before: i64,
        people: [u8; 4],
    },
    /// The runtime answers, to a read that took so long, that it has no such team.
    Refuses(i64),
    /// A session the node had not heard of sends changes under the name.
    Begins(u8),
    /// `people` map the name to the id, or to none.
    Maps(u8, Option<u8>),
    /// The org's definition lists the id among its agents and its members, or no longer.
    Lists {
        id: u8,
        is_agent: bool,
        is_member: bool,
    },
}

fn any_event() -> impl Strategy<Value = Event> {
    prop_oneof![
        3 => (0i64..200).prop_map(Event::Passes),
        1 => (1i64..400).prop_map(Event::GoesBack),
        4 => (0i64..40, -20i64..70, proptest::array::uniform4(0u8..6))
            .prop_map(|(took, made_before, people)| Event::Views { took, made_before, people }),
        1 => (0i64..40).prop_map(Event::Refuses),
        2 => (0u8..4).prop_map(Event::Begins),
        3 => (0u8..4, proptest::option::of(0u8..4)).prop_map(|(name, to)| Event::Maps(name, to)),
        3 => (0u8..4, any::<bool>(), any::<bool>())
            .prop_map(|(id, is_agent, is_member)| Event::Lists { id, is_agent, is_member }),
    ]
}

fn name(n: u8) -> String {
    format!("n{n}")
}

/// A view that came: its time, when the read of it began, and its agents with whom they were mapped to.
type Came = (i64, i64, BTreeMap<u8, Option<u8>>);

/// What happened, told apart from how the node keeps it.
#[derive(Default)]
struct World {
    now: i64,
    /// The views that count: since the clock was last set back and the runtime last refused.
    came: Vec<Came>,
    /// The name and the time of each session that began to send, and how many of them did before the clock was last set
    /// back.
    begun: Vec<(u8, i64)>,
    begun_before: usize,
    map: BTreeMap<u8, u8>,
    agents: BTreeSet<u8>,
    members: BTreeSet<u8>,
}

impl World {
    fn team(&self) -> HostedTeam {
        let named = self.map.iter();
        hosted(
            named
                .map(|(from, to)| (name(*from), id(&format!("i{to}"))))
                .collect(),
        )
    }

    /// The view that is newest by its time, and of one time the one whose read began last.
    fn newest(&self) -> Option<&Came> {
        self.came.iter().max_by_key(|(at, began, _)| (*at, *began))
    }

    fn views_come(&mut self, views: &LastViews, took: i64, made_before: i64, people: [u8; 4]) {
        let began = self.now - took;
        let made = began - made_before;
        let shown: Vec<(u8, &str)> = (0u8..)
            .zip(people)
            .flat_map(|(n, kind)| match kind {
                0..=2 => vec![(n, "agent")],
                3 => vec![(n, "human")],
                4 => vec![(n, "agent"), (n, "human")],
                _ => vec![],
            })
            .collect();
        let agents = (0u8..)
            .zip(people)
            .filter(|(_, kind)| *kind <= 2)
            .map(|(n, _)| (n, self.map.get(&n).copied()))
            .collect();
        let names: Vec<(String, &str)> = shown.iter().map(|(n, kind)| (name(*n), *kind)).collect();
        let names: Vec<(&str, &str)> = names.iter().map(|(n, kind)| (n.as_str(), *kind)).collect();
        let answer = Ok(view(made, &names));
        views.note(&self.team(), second(began), &answer, || second(self.now));
        self.came.push((made.min(began), began, agents));
    }

    fn happens(&mut self, views: &LastViews, event: Event) {
        match event {
            Event::Passes(seconds) => self.now += seconds,
            Event::GoesBack(seconds) => {
                self.now -= seconds;
                self.came.clear();
                self.begun_before = self.begun.len();
            }
            Event::Views {
                took,
                made_before,
                people,
            } => self.views_come(views, took, made_before, people),
            Event::Refuses(took) => {
                let began = self.now - took;
                let refusal = Err(failed(404, "no such team"));
                views.note(&self.team(), second(began), &refusal, || second(self.now));
                if self.newest().is_some_and(|(at, _, _)| *at <= began) {
                    self.came.clear();
                }
            }
            Event::Begins(n) => {
                views.note_session(&id("acme"), &id("app"), &name(n), || second(self.now));
                self.begun.push((n, self.now));
            }
            Event::Maps(from, Some(to)) => {
                self.map.insert(from, to);
            }
            Event::Maps(from, None) => {
                self.map.remove(&from);
            }
            Event::Lists {
                id,
                is_agent,
                is_member,
            } => {
                for (ids, is_listed) in
                    [(&mut self.agents, is_agent), (&mut self.members, is_member)]
                {
                    ids.remove(&id);
                    ids.extend(is_listed.then_some(id));
                }
            }
        }
    }

    /// Whether the definition and `people` as they are now let a reader be given `n`.
    fn allows(&self, n: u8) -> bool {
        self.map
            .get(&n)
            .is_none_or(|to| self.agents.contains(to) && !self.members.contains(to))
    }
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    /// Whatever happened to a team before a read that goes by an older view:
    /// - no name is given that the definition and `people`, read at that moment, do not allow, whatever the view says;
    /// - no view is gone by past `VIEW_AGE_SECONDS` of its time, none of a time to come, none from before the clock was
    ///   set back or the runtime refused, and it is the newest of those that came;
    /// - whose steps are kept under a name is said only when `people` map it as they did then and no session began under
    ///   it since.
    ///
    /// Assumed: the node's clock is looked at between being set back and being past where it stood, as it is here after
    /// each event and on a node with each read of a view. Who took a name in the runtime alone, and has sent nothing
    /// yet, is not known to the node, and the steps then shown are those of the agent that had the name at the view's
    /// time.
    #[test]
    fn an_older_view_gives_no_more_than_the_definition_and_people_of_now_and_nothing_past_its_time(
        events in proptest::collection::vec(any_event(), 1..40),
    ) {
        let views = LastViews::default();
        let mut world = World::default();
        for event in events {
            world.happens(&views, event);
            let (team, now) = (world.team(), world.now);
            let definition = definition(&world.agents, &world.members);
            let older = views.older(&team, || second(now));
            let expected = world.newest().filter(|(at, _, _)| now - at <= VIEW_AGE_SECONDS);
            prop_assert_eq!(older.as_ref().map(|one| one.at), expected.map(|(at, _, _)| second(*at)));
            let (Some(older), Some((at, _, agents))) = (older, expected) else {
                continue;
            };
            prop_assert!(older.at <= older.now && older.now == second(now));
            let given: BTreeSet<String> =
                older.names(Some(&definition), &team).into_iter().map(String::from).collect();
            let allowed: BTreeSet<String> =
                agents.keys().filter(|n| world.allows(**n)).map(|n| name(*n)).collect();
            prop_assert_eq!(given, allowed);
            let unsure = views.unsure_of(&older, &team, || second(now));
            for (n, mapped) in agents {
                let is_unsure = unsure.contains(&name(*n));
                let is_other = *mapped != world.map.get(n).copied();
                let has_begun = |of: &[(u8, i64)]| of.iter().any(|(who, when)| who == n && when >= at);
                let must_be = is_other || has_begun(&world.begun[world.begun_before..]);
                prop_assert!(is_unsure || !must_be, "{} is not said to be unsure", name(*n));
                // A session of before the clock was set back may leave its name unsure for longer.
                let may_be = is_other || has_begun(&world.begun);
                prop_assert!(may_be || !is_unsure, "{} is unsure for nothing", name(*n));
            }
        }
    }
}
