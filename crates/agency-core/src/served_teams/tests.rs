//! `work_out` against the rule written out again here (`expected`), over generated placements, origins, definitions
//! and local files; and the cases each rule is about, one by one.
//!
//! Proved, for every input the strategies make (at most four teams of one org, each placed on one of the origin
//! variants below, described or not, with or without a local entry, `talk` and a default runtime, added by an agent's
//! key or not, with this node's account a member or not, with the history back to a version no agent's key signed
//! kept or not):
//! - a team is served exactly when the definition places it on this node's origin as `home_node_origin` writes it,
//!   this node's account is a member, it starts under the rule for teams an agent's key added, and it has an owner
//!   and a runtime (P1, P2);
//! - when the node does not keep the history back to a version no agent's key signed, nothing starts under
//!   `WaitsForAPerson`, a team with its own entry in `config.json` included, and every team placed here says the
//!   history is the reason (P5): knowing less never starts a team that knowing more would hold;
//! - a served team that the definition describes has the definition's owner and participants whatever the local entry
//!   says, and the custodies that may write to it are the definition's or the default, never the local `talk` (P3).
//!
//! Assumed: the definition at hand is the kept current version (`from_store` reads only `Store::load_org_shared`), and
//! `home_node_origin` is the origin rule (its own tests pin it).
use super::*;
use crate::config::RuntimeCommand;
use agency_proto::org::{Person, Root, TeamPlace};
use agency_proto::org_units::Agent;
use agency_proto::team_talk::DEFAULT_TALK_CUSTODY;
use agency_proto::{AccountKey, Custody};
use proptest::prelude::*;
use std::collections::BTreeMap;

const HERE: &str = "https://node.example.com";

fn id(raw: &str) -> Id {
    Id::parse(raw).unwrap()
}

/// The places a team may have, this node's among them in several spellings.
const PLACES: [&str; 10] = [
    "https://node.example.com",
    "https://Node.Example.COM",
    "https://node.example.com:443/",
    "https://node.example.com:8443",
    "http://node.example.com",
    "https://node.example.com.",
    "https://alice@node.example.com",
    "https://other.example.com",
    "node.example.com",
    "",
];

/// One team as the strategies make it.
#[derive(Clone, Debug)]
struct Shape {
    place: usize,
    is_described: bool,
    has_entry: bool,
    talk: Option<Vec<Custody>>,
    entry_talk: Option<Vec<Custody>>,
    is_agent_added: bool,
}

#[derive(Clone, Debug)]
struct World {
    teams: Vec<Shape>,
    in_units: bool,
    is_member: bool,
    has_default: bool,
    is_history_kept: bool,
}

fn runtime(name: &str) -> RuntimeCommand {
    RuntimeCommand::of(vec![name.into(), "runtime".into()])
}

fn people() -> Vec<Person> {
    let key = AccountKey::from_seed([2; 32]).public();
    vec![
        Person::new(id("node"), "Node", id("node"), key.clone()),
        Person::new(id("bob"), "Bob", id("bob"), key),
    ]
}

fn team_id(at: usize) -> Id {
    id(&format!("t{at}"))
}

/// The definition `world` describes: org acme, its teams placed as their shapes say; `decided` leaves out the teams
/// an agent's key added.
fn definitions(world: &World) -> (OrgDefinition, OrgDefinition) {
    let root = Root::new(id("alice"), AccountKey::from_seed([1; 32]).public());
    let made = |teams: Vec<(usize, &Shape)>| {
        let places = teams
            .iter()
            .map(|(at, shape)| TeamPlace::new(team_id(*at), "T", PLACES[shape.place]))
            .collect();
        let members = if world.is_member {
            people()
        } else {
            people().split_off(1)
        };
        let flat = OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            root.clone(),
            "2026-12-16T00:00:00Z".into(),
        )
        .with_people(members)
        .with_teams(places);
        if !world.in_units {
            return flat;
        }
        let mut org = agency_proto::org_units::lift(&flat).unwrap();
        org = org.with_agents(vec![Agent::new(id("lead"), "Lead", None)]);
        for (at, shape) in &teams {
            let unit = org
                .units()
                .position(|unit| unit.id == team_id(*at))
                .unwrap();
            let parties = shape
                .is_described
                .then(|| (id("bob"), BTreeMap::from([(id("lead"), id("lead"))])));
            org.units_mut()[unit] = org.units_mut()[unit]
                .clone()
                .with_parties(parties)
                .with_talk_custody(shape.talk.clone());
        }
        org
    };
    let all: Vec<(usize, &Shape)> = world.teams.iter().enumerate().collect();
    let decided: Vec<(usize, &Shape)> = all
        .iter()
        .copied()
        .filter(|(_, shape)| !shape.is_agent_added)
        .collect();
    (made(all), made(decided))
}

fn entries(world: &World) -> Vec<HostedTeam> {
    world
        .teams
        .iter()
        .enumerate()
        .filter(|(_, shape)| shape.has_entry)
        .map(|(at, shape)| {
            let entry = HostedTeam::new(id("acme"), team_id(at), id("carol"), runtime("own"))
                .with_people(BTreeMap::from([("reviewer".to_owned(), id("carol"))]));
            match &shape.entry_talk {
                Some(custody) => entry.with_talk_custody(custody.clone()),
                None => entry,
            }
        })
        .collect()
}

/// The rule, written out again: whether team `at` is served, and if so with which owner.
fn expected(world: &World, at: usize, rule: AddedByAnAgent) -> Option<Id> {
    let shape = &world.teams[at];
    let is_here = home_node_origin(PLACES[shape.place]).as_deref() == Some(HERE);
    let starts = match (rule, world.is_history_kept) {
        (AddedByAnAgent::StartsAtOnce, _) => true,
        (AddedByAnAgent::WaitsForAPerson, true) => !shape.is_agent_added,
        (AddedByAnAgent::WaitsForAPerson, false) => false,
    };
    if !world.is_member || !is_here || !starts {
        return None;
    }
    let is_described = world.in_units && shape.is_described;
    match (is_described, shape.has_entry, world.has_default) {
        (true, true, _) | (true, false, true) => Some(id("bob")),
        (true, false, false) => None,
        (false, true, _) => Some(id("carol")),
        (false, false, _) => None,
    }
}

fn custodies() -> impl Strategy<Value = Option<Vec<Custody>>> {
    prop_oneof![
        Just(None),
        Just(Some(vec![Custody::Hardware])),
        Just(Some(vec![Custody::Hardware, Custody::Browser])),
    ]
}

fn shape() -> impl Strategy<Value = Shape> {
    (
        0..PLACES.len(),
        any::<bool>(),
        any::<bool>(),
        custodies(),
        custodies(),
        any::<bool>(),
    )
        .prop_map(
            |(place, is_described, has_entry, talk, entry_talk, is_agent_added)| Shape {
                place,
                is_described,
                has_entry,
                talk,
                entry_talk,
                is_agent_added,
            },
        )
}

fn world() -> impl Strategy<Value = World> {
    (
        proptest::collection::vec(shape(), 0..=4),
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
        any::<bool>(),
    )
        .prop_map(
            |(teams, in_units, is_member, has_default, is_history_kept)| World {
                teams,
                in_units,
                is_member,
                has_default,
                is_history_kept,
            },
        )
}

fn worked_out(world: &World, rule: AddedByAnAgent) -> (Served, OrgDefinition) {
    let (current, decided) = definitions(world);
    let teams = entries(world);
    let default = runtime("default");
    let local = Local {
        account: &id("node"),
        teams: &teams,
        runtime: world.has_default.then_some(&default),
        runtimes: &std::collections::BTreeMap::new(),
        named: &Named::Unnamed,
        origin: Some(HERE),
    };
    let org = id("acme");
    let at_hand = [OrgAtHand {
        org: &org,
        definition: Held::Read {
            current: &current,
            decided: world.is_history_kept.then_some(&decided),
        },
    }];
    (work_out(&at_hand, &local, rule), current)
}

proptest! {
    #[test]
    fn a_team_is_served_exactly_as_the_rule_says(
        world in world(),
        starts_at_once in any::<bool>(),
    ) {
        let rule = if starts_at_once { AddedByAnAgent::StartsAtOnce } else { AddedByAnAgent::WaitsForAPerson };
        let (served, current) = worked_out(&world, rule);
        for at in 0..world.teams.len() {
            let team = served.teams.iter().find(|one| one.team == team_id(at));
            prop_assert_eq!(team.map(|one| one.owner.clone()), expected(&world, at, rule), "team {}", at);
            if let Some(team) = team {
                let talk = current.talk_custody(&team.team).unwrap_or_else(|| DEFAULT_TALK_CUSTODY.to_vec());
                prop_assert_eq!(team.talk_custody(Some(&current)), Ok(talk), "a local talk is never read");
                if world.in_units && world.teams[at].is_described {
                    prop_assert_eq!(
                        &team.people,
                        &BTreeMap::from([("lead".to_owned(), id("lead"))]),
                        "the definition's participants, never the local entry's"
                    );
                }
            }
        }
        for unserved in &served.unserved {
            let is_history = unserved.why == Why::HistoryNotKept;
            let decides = rule == AddedByAnAgent::WaitsForAPerson && !world.is_history_kept;
            prop_assert_eq!(is_history, decides, "the history is the reason exactly when it decides: {:?}", unserved);
            prop_assert!(world.is_history_kept || unserved.why != Why::AddedByAnAgent, "not known to be an agent's");
        }
        prop_assert!(served.teams.iter().all(|one| one.org == id("acme")));
        let ids: BTreeSet<_> = served.teams.iter().map(|one| one.team.clone()).collect();
        prop_assert_eq!(ids.len(), served.teams.len(), "each team once");
    }

    /// P4: a team's id reaches a runtime's arguments and environment only as a whole path component, so a command that
    /// names a root keeps every team under it, whatever `{team}` and `{org}` are put beside.
    #[test]
    fn a_team_never_leaves_the_root_its_command_names(
        org in "[a-z0-9][a-z0-9-]{0,39}",
        team in "[a-z0-9][a-z0-9-]{0,39}",
        around in "[./a-z{}]{0,12}",
    ) {
        let (org, team) = (id(&org), id(&team));
        let arg = format!("/srv/teams/{{org}}/{{team}}{around}");
        let command = RuntimeCommand::of(vec!["/bin/harness".into(), arg.clone(), "{team}".into()])
            .with_env(BTreeMap::from([("STATE".to_owned(), "/srv/teams/{org}/{team}".to_owned())]));
        let filled = command.for_team(&org, &team);
        prop_assert_eq!(&filled.command[0], "/bin/harness");
        prop_assert_eq!(&filled.command[2], team.as_str());
        prop_assert_eq!(&filled.env["STATE"], &format!("/srv/teams/{org}/{team}"));
        let path = std::path::Path::new(&filled.command[1]);
        let is_under = !path.components().any(|part| matches!(part, std::path::Component::ParentDir));
        prop_assert!(is_under || around.contains(".."), "{}", filled.command[1]);
        let root = format!("/srv/teams/{org}/");
        prop_assert!(filled.command[1].starts_with(&root), "{}", filled.command[1]);
    }
}

/// An id is one path component: none of the edge texts P4 names is an id, so none can be put in a command.
#[test]
fn no_edge_text_is_an_id() {
    let long = "a".repeat(41);
    for text in [
        "..",
        ".",
        "a/b",
        "/",
        "a\0b",
        "a\\b",
        long.as_str(),
        "А",
        "a b",
        "-a",
        "",
    ] {
        assert!(Id::parse(text).is_err(), "{text:?}");
    }
}

#[test]
fn a_component_that_is_not_exactly_a_placeholder_is_left_as_written() {
    let command = RuntimeCommand::of(vec![
        "{team}".into(),
        "{team}.json".into(),
        "--dir={team}".into(),
        "/a/{org}/b".into(),
    ]);
    let filled = command.for_team(&id("acme"), &id("app"));
    assert_eq!(
        filled.command,
        vec!["{team}", "{team}.json", "--dir={team}", "/a/acme/b"],
        "the program, and a placeholder inside a component, are taken as written"
    );
}

fn one_team(place: &str, is_described: bool, has_entry: bool) -> World {
    World {
        teams: vec![Shape {
            place: PLACES.iter().position(|one| *one == place).unwrap(),
            is_described,
            has_entry,
            talk: None,
            entry_talk: None,
            is_agent_added: false,
        }],
        in_units: true,
        is_member: true,
        has_default: true,
        is_history_kept: true,
    }
}

#[test]
fn only_this_nodes_origin_places_a_team_here() {
    let served = |place| {
        !worked_out(&one_team(place, true, true), ADDED_BY_AN_AGENT)
            .0
            .teams
            .is_empty()
    };
    assert!(served("https://node.example.com"));
    assert!(served("https://node.example.com:443/"), "the default port");
    assert!(
        served("https://Node.Example.COM"),
        "a host is written in lower case"
    );
    for elsewhere in [
        "https://node.example.com:8443",
        "http://node.example.com",
        "https://node.example.com.",
        "https://alice@node.example.com",
        "https://other.example.com",
        "node.example.com",
        "",
    ] {
        assert!(!served(elsewhere), "{elsewhere:?}");
    }
}

#[test]
fn a_local_entry_for_a_team_placed_elsewhere_serves_nothing() {
    let (served, _) = worked_out(
        &one_team("https://other.example.com", false, true),
        ADDED_BY_AN_AGENT,
    );
    assert_eq!(served, Served::default());
}

#[test]
fn a_described_team_needs_a_runtime_and_says_so() {
    let mut world = one_team(HERE, true, false);
    world.has_default = false;
    let (served, _) = worked_out(&world, ADDED_BY_AN_AGENT);
    assert!(served.teams.is_empty());
    assert_eq!(served.unserved[0].why, Why::NoRuntime);
    assert!(served.unserved[0].line().contains("acme/t0"));
    world.has_default = true;
    let (served, _) = worked_out(&world, ADDED_BY_AN_AGENT);
    assert_eq!(served.teams[0].runtime, runtime("default"));
    assert_eq!(served.teams[0].owner, id("bob"));
}

#[test]
fn a_teams_own_entry_runs_it_in_place_of_the_default() {
    let (served, _) = worked_out(&one_team(HERE, true, true), ADDED_BY_AN_AGENT);
    assert_eq!(served.teams[0].runtime, runtime("own"));
    assert_eq!(
        served.teams[0].owner,
        id("bob"),
        "the entry's owner carol is not read"
    );
}

#[test]
fn a_team_that_names_no_owner_and_has_no_entry_is_not_served() {
    let (served, _) = worked_out(&one_team(HERE, false, false), ADDED_BY_AN_AGENT);
    assert!(served.teams.is_empty());
    assert_eq!(served.unserved[0].why, Why::NoOwner);
}

#[test]
fn a_team_an_agents_key_added_waits_or_starts_as_the_rule_says() {
    let mut world = one_team(HERE, true, false);
    world.teams[0].is_agent_added = true;
    let (waiting, _) = worked_out(&world, AddedByAnAgent::WaitsForAPerson);
    assert!(waiting.teams.is_empty());
    assert_eq!(waiting.unserved[0].why, Why::AddedByAnAgent);
    let (started, _) = worked_out(&world, AddedByAnAgent::StartsAtOnce);
    assert_eq!(started.teams.len(), 1);
    assert_eq!(
        admitted(&id("t0"), None, AddedByAnAgent::StartsAtOnce),
        Ok(())
    );
    assert_eq!(
        admitted(&id("t0"), None, AddedByAnAgent::WaitsForAPerson),
        Err(Why::HistoryNotKept),
        "no version a person signed is known"
    );
}

#[test]
fn a_team_an_agents_key_moved_here_starts() {
    let world = one_team(HERE, true, false);
    let (current, _) = definitions(&world);
    let mut decided = current.clone();
    let at = decided
        .units()
        .position(|unit| unit.id == id("t0"))
        .unwrap();
    decided.units_mut()[at] = decided.units_mut()[at]
        .clone()
        .with_team("https://other.example.com");
    assert_eq!(
        admitted(&id("t0"), Some(&decided), AddedByAnAgent::WaitsForAPerson),
        Ok(())
    );
}

#[test]
fn nothing_is_served_without_a_kept_readable_definition_that_has_this_nodes_account() {
    let world = one_team(HERE, true, true);
    let teams = entries(&world);
    let local = Local {
        account: &id("node"),
        teams: &teams,
        runtime: None,
        runtimes: &std::collections::BTreeMap::new(),
        named: &Named::Unnamed,
        origin: Some(HERE),
    };
    let org = id("acme");
    let served = work_out(
        &[OrgAtHand {
            org: &org,
            definition: Held::Absent,
        }],
        &local,
        ADDED_BY_AN_AGENT,
    );
    assert_eq!(served, Served::default(), "no definition at hand");
    let mut gone = world.clone();
    gone.is_member = false;
    assert_eq!(worked_out(&gone, ADDED_BY_AN_AGENT).0, Served::default());
    let elsewhere = Local {
        origin: None,
        ..local
    };
    let (current, decided) = definitions(&world);
    let held = Held::Read {
        current: &current,
        decided: Some(&decided),
    };
    let served = work_out(
        &[OrgAtHand {
            org: &org,
            definition: held,
        }],
        &elsewhere,
        ADDED_BY_AN_AGENT,
    );
    assert_eq!(
        served,
        Served::default(),
        "a node whose url is no origin has no team placed on it"
    );
}

#[test]
fn an_org_given_twice_or_under_another_id_adds_nothing() {
    let world = one_team(HERE, true, true);
    let (current, decided) = definitions(&world);
    let teams = entries(&world);
    let local = Local {
        account: &id("node"),
        teams: &teams,
        runtime: None,
        runtimes: &std::collections::BTreeMap::new(),
        named: &Named::Unnamed,
        origin: Some(HERE),
    };
    let held = Held::Read {
        current: &current,
        decided: Some(&decided),
    };
    let (acme, other) = (id("acme"), id("other"));
    let twice = [
        OrgAtHand {
            org: &acme,
            definition: held,
        },
        OrgAtHand {
            org: &acme,
            definition: held,
        },
    ];
    assert_eq!(work_out(&twice, &local, ADDED_BY_AN_AGENT).teams.len(), 1);
    let misfiled = [OrgAtHand {
        org: &other,
        definition: held,
    }];
    assert!(work_out(&misfiled, &local, ADDED_BY_AN_AGENT)
        .teams
        .is_empty());
}

#[test]
fn a_version_is_agent_signed_when_its_signer_was_an_agent_and_it_names_a_unit() {
    let world = one_team(HERE, true, true);
    let (before, _) = definitions(&world);
    let signed = |signer: &str, unit: Option<&str>| agency_proto::org::SignedOrg {
        body: before.clone(),
        signer: id(signer),
        signature: String::new(),
        unit: unit.map(id),
        sequence: None,
        note: None,
    };
    assert!(is_agent_signed(&signed("lead", Some("t0")), &before));
    assert!(
        !is_agent_signed(&signed("lead", None), &before),
        "the root's signature"
    );
    assert!(
        !is_agent_signed(&signed("bob", Some("t0")), &before),
        "a person's unit key"
    );
}

#[test]
fn a_pass_says_each_team_that_came_left_or_changed_once() {
    let applied = Applied::default();
    let team = |owner: &str| HostedTeam::new(id("acme"), id("app"), id(owner), runtime("own"));
    let with = |teams: Vec<HostedTeam>| Served {
        teams,
        unserved: vec![],
    };
    assert_eq!(
        applied.apply(&with(vec![team("bob")])),
        vec!["team acme/app is served on this node"]
    );
    assert!(
        applied.apply(&with(vec![team("bob")])).is_empty(),
        "the same again says nothing"
    );
    assert_eq!(
        applied.apply(&with(vec![team("dana")])),
        vec!["team acme/app is served with the settings of the org's definition it holds now"]
    );
    assert_eq!(
        applied.apply(&with(vec![])),
        vec!["team acme/app is no longer served on this node"]
    );
    let waiting = Served {
        teams: vec![],
        unserved: vec![Unserved {
            org: id("acme"),
            team: id("app"),
            why: Why::NoRuntime,
        }],
    };
    assert_eq!(applied.apply(&waiting).len(), 1);
    assert!(
        applied.apply(&waiting).is_empty(),
        "a team not served is said once"
    );
}

#[test]
fn without_the_history_every_team_waits_for_that_reason_its_own_entry_included() {
    let mut world = one_team(HERE, true, false);
    world.is_history_kept = false;
    let (waiting, _) = worked_out(&world, AddedByAnAgent::WaitsForAPerson);
    assert!(waiting.teams.is_empty(), "nothing says a person decided it");
    assert_eq!(waiting.unserved[0].why, Why::HistoryNotKept);
    let line = waiting.unserved[0].line();
    assert!(
        line.contains("acme/t0") && line.contains("agency audit"),
        "{line}"
    );
    assert!(!line.contains("an agent's key placed it"), "{line}");
    world.teams[0].has_entry = true;
    let (listed, _) = worked_out(&world, AddedByAnAgent::WaitsForAPerson);
    assert!(
        listed.teams.is_empty(),
        "an entry in config.json is no person's placement"
    );
    assert_eq!(listed.unserved[0].why, Why::HistoryNotKept);
    world.is_history_kept = true;
    let (known, _) = worked_out(&world, AddedByAnAgent::WaitsForAPerson);
    assert_eq!(known.teams.len(), 1, "a version a person signed has it");
}

/// One team `t0` placed here, with or without an entry of its own, worked out with `named` and these runtimes by name.
fn served_with(named: &Named, runtimes: &[(&str, &str)], has_entry: bool) -> Served {
    let mut world = one_team(HERE, true, has_entry);
    let teams = entries(&world);
    world.has_default = true;
    let (current, decided) = definitions(&world);
    let default = runtime("default");
    let runtimes = runtimes
        .iter()
        .map(|(name, program)| ((*name).to_owned(), runtime(program)))
        .collect();
    let local = Local {
        account: &id("node"),
        teams: &teams,
        runtime: Some(&default),
        runtimes: &runtimes,
        named,
        origin: Some(HERE),
    };
    let org = id("acme");
    work_out(
        &[OrgAtHand {
            org: &org,
            definition: Held::Read {
                current: &current,
                decided: Some(&decided),
            },
        }],
        &local,
        ADDED_BY_AN_AGENT,
    )
}

#[test]
fn a_runtime_the_home_org_names_runs_the_team_with_its_own_command() {
    let named = Named::Runtime("scrum-harness".into());
    let served = served_with(
        &named,
        &[("scrum-harness", "scrum"), ("codex-runner", "codex")],
        false,
    );
    assert_eq!(served.unserved, vec![]);
    assert_eq!(served.teams.len(), 1);
    assert_eq!(
        served.teams[0].runtime,
        runtime("scrum").for_team(&id("acme"), &id("t0"))
    );
    let unnamed = served_with(&Named::Unnamed, &[("scrum-harness", "scrum")], false);
    assert_eq!(
        unnamed.teams[0].runtime,
        runtime("default").for_team(&id("acme"), &id("t0")),
        "no name: the default runtime"
    );
}

#[test]
fn a_named_runtime_with_no_command_or_an_unread_home_runs_nothing_in_its_place() {
    let named = Named::Runtime("scrum-harness".into());
    let missing = served_with(&named, &[("codex-runner", "codex")], false);
    assert_eq!(
        missing.teams,
        vec![],
        "neither the default nor another runtime"
    );
    assert_eq!(
        missing.unserved[0].why,
        Why::NamedRuntimeMissing("scrum-harness".into())
    );
    assert!(missing.unserved[0].line().contains("scrum-harness"));
    let unread = served_with(&Named::HomeNotRead, &[("scrum-harness", "scrum")], false);
    assert_eq!(unread.teams, vec![]);
    assert_eq!(unread.unserved[0].why, Why::HomeNotRead);
}

#[test]
fn a_team_with_its_own_entry_keeps_its_command_whatever_the_home_org_names() {
    let world = one_team(HERE, true, true);
    let own = entries(&world)[0].runtime.clone();
    for named in [Named::Runtime("scrum-harness".into()), Named::HomeNotRead] {
        let served = served_with(&named, &[("scrum-harness", "scrum")], true);
        assert_eq!(served.unserved, vec![], "{named:?}");
        assert_eq!(served.teams[0].runtime, own, "{named:?}");
    }
}
