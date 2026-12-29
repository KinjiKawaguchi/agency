//! The org chart a screen draws (docs/protocol.md, "Org chart"; the design is on agency#674, section 5): the
//! units of the org, the people and agents in them, who reports to whom, and what waits in each team. The node
//! works all of it out, from the definition whatever shape it is written in, and a screen only draws it.
use crate::client::membership;
use crate::config::HostedTeam;
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::org_members::reads_people;
use crate::views::runtime_view;
use agency_proto::org::{printable, OrgDefinition};
use agency_proto::org_chart::{
    ChartHolds, ChartMember, ChartMemberKind, ChartRuntimeLead, ChartSeat, ChartTeam, ChartUnit,
    OrgChart,
};
use agency_proto::org_model::Unit;
use agency_proto::view::{PersonRole, TeamView};
use agency_proto::{Id, Person};
use std::collections::HashMap;

/// The chart of an org the node's account is a member of. A definition that gives two units one id (a department
/// and a team of that name, which a definition written with departments allows) has none until one of them is
/// renamed: the chart names a unit by its id.
pub async fn org_chart(node: &Node, org: &Id) -> Result<OrgChart> {
    let (doc, person) = membership(node, org)?;
    let body = &doc.body;
    let units = in_order(body.units().collect());
    let views = read_views(node, org, &units).await?;
    let members = members_of(body, &units);
    let chart = OrgChart {
        org: org.clone(),
        label: body.label.clone(),
        version: body.version,
        shape: Some(body.shape_number()),
        head: body
            .head()
            .filter(|head| members.iter().any(|one| &one.id == *head))
            .cloned(),
        viewer: viewer_of(&person.id, &members),
        kpis: body
            .kpis
            .iter()
            .filter(|kpi| {
                units.iter().any(|unit| {
                    body.targets_of(&unit.id)
                        .iter()
                        .any(|one| one.kpi == kpi.id)
                })
            })
            .cloned()
            .collect(),
        units: units_of(body, &units, &members, &views),
        members,
        seats: seats_of(body, &person),
    };
    chart.check().map_err(|reason| {
        Error::new(
            ErrorKind::Conflict,
            format!("this org's structure cannot be drawn: {reason}"),
        )
    })?;
    Ok(chart)
}

/// The viewer's member on the chart: their entry when the chart draws it as a person, none when it does not (an
/// account that only hosts teams is not drawn).
fn viewer_of(account: &Id, members: &[ChartMember]) -> Option<Id> {
    members
        .iter()
        .find(|one| &one.id == account && one.kind == ChartMemberKind::Person)
        .map(|one| one.id.clone())
}

/// The units with a parent before the units in it, each in the definition's order among those that are free to
/// go: a definition may list a unit before the one it is in.
fn in_order(units: Vec<Unit>) -> Vec<Unit> {
    let mut left = units;
    let mut done: Vec<Unit> = vec![];
    while !left.is_empty() {
        let (ready, waiting): (Vec<Unit>, Vec<Unit>) = left.into_iter().partition(|unit| {
            unit.parent
                .as_ref()
                .is_none_or(|parent| done.iter().any(|one| &one.id == parent))
        });
        if ready.is_empty() {
            // A parent that is none of the units: the unit is at the top as far as the chart can tell, and the
            // check says the rest.
            done.extend(waiting);
            break;
        }
        done.extend(ready);
        left = waiting;
    }
    done
}

/// What each team's view says now: its requests that wait, and its lead, for the teams whose view the node has.
struct Seen {
    waiting: Option<u32>,
    lead: Option<ChartRuntimeLead>,
}

async fn read_views(node: &Node, org: &Id, units: &[Unit]) -> Result<HashMap<Id, Seen>> {
    let reads = units
        .iter()
        .filter_map(|unit| unit.team.as_ref())
        .map(|place| async {
            Ok((
                place.id.clone(),
                seen(node, org, &place.id, &place.node).await?,
            ))
        });
    futures_util::future::join_all(reads)
        .await
        .into_iter()
        .collect()
}

async fn seen(node: &Node, org: &Id, team: &Id, _origin: &str) -> Result<Seen> {
    Ok(match node.hosted(org, team) {
        Some(hosted) => match runtime_view(node, &hosted).await {
            Ok(view) => Seen {
                waiting: Some(view.requests.len() as u32),
                lead: lead_of(&view, &hosted),
            },
            Err(_) => Seen {
                waiting: None,
                lead: None,
            },
        },
        // A team on another node: the last view this node read of it. Who its runtime calls the lead is that
        // node's to say, with the map of names that only it has, so it is left out here.
        None => Seen {
            waiting: node
                .store()
                .load_replica(org, team)?
                .and_then(|replica| replica.view)
                .map(|view| view.requests.len() as u32),
            lead: None,
        },
    })
}

/// The lead the team's runtime names, as the runtime calls them and as the org does when the team's `people` map
/// says who that is.
fn lead_of(view: &TeamView, hosted: &HostedTeam) -> Option<ChartRuntimeLead> {
    let lead = view
        .people
        .iter()
        .find(|person| person.role == PersonRole::Lead)?;
    let party = hosted
        .people
        .get(&lead.id)
        .cloned()
        .or_else(|| (lead.id == "owner").then(|| hosted.owner.clone()));
    Some(ChartRuntimeLead {
        name: printable(&lead.id),
        party,
    })
}

fn members_of(body: &OrgDefinition, units: &[Unit]) -> Vec<ChartMember> {
    let heads = |id: &Id| -> Vec<Id> {
        units
            .iter()
            .filter(|unit| unit.head.as_ref() == Some(id))
            .map(|unit| unit.id.clone())
            .collect()
    };
    let people = body
        .people
        .iter()
        .filter(|person| person.kind.is_none())
        .map(|person| ChartMember {
            id: person.id.clone(),
            label: person.label.clone(),
            kind: ChartMemberKind::Person,
            role: Some(person.role),
            unit: body.unit_of(person),
            reports_to: body.reports_to(&person.id),
            heads: heads(&person.id),
            team: body.team_of(&person.id),
        });
    let agents = body.agents().iter().map(|agent| ChartMember {
        id: agent.id.clone(),
        label: agent.label.clone(),
        kind: ChartMemberKind::Agent,
        role: None,
        unit: agent.unit.clone(),
        reports_to: body.reports_to(&agent.id),
        heads: heads(&agent.id),
        team: body.team_of(&agent.id),
    });
    people.chain(agents).collect()
}

/// The seats as `reader` sees them: each in its place, or nothing at all for one who does not read the org's
/// people.
fn seats_of(body: &OrgDefinition, reader: &Person) -> Option<Vec<ChartSeat>> {
    reads_people(reader).then(|| {
        body.seats
            .iter()
            .map(|seat| ChartSeat {
                id: seat.id.clone(),
                label: seat.label.clone(),
                unit: body.seat_unit(seat),
            })
            .collect()
    })
}

fn units_of(
    body: &OrgDefinition,
    units: &[Unit],
    members: &[ChartMember],
    views: &HashMap<Id, Seen>,
) -> Vec<ChartUnit> {
    let _ = body;
    // How many each unit holds directly, then added up the tree; what waits in each team, then added up the same
    // way where every team in the subtree has been read.
    let index: HashMap<&Id, usize> = units
        .iter()
        .enumerate()
        .map(|(at, unit)| (&unit.id, at))
        .collect();
    let mut holds = vec![(0u32, 0u32); units.len()];
    for member in members {
        if let Some(at) = member.unit.as_ref().and_then(|unit| index.get(unit)) {
            match member.kind {
                ChartMemberKind::Person => holds[*at].0 += 1,
                ChartMemberKind::Agent => holds[*at].1 += 1,
            }
        }
    }
    let mut below_has_team = vec![false; units.len()];
    let mut below_sum: Vec<Option<u32>> = vec![Some(0); units.len()];
    let mut waiting: Vec<Option<u32>> = vec![None; units.len()];
    for at in (0..units.len()).rev() {
        let unit = &units[at];
        let own = unit
            .team
            .as_ref()
            .map(|place| views.get(&place.id).and_then(|seen| seen.waiting));
        let has_team = unit.team.is_some() || below_has_team[at];
        waiting[at] = match (own, below_sum[at]) {
            _ if !has_team => None,
            (Some(None), _) | (_, None) => None,
            (Some(Some(own)), Some(below)) => Some(own + below),
            (None, Some(below)) => Some(below),
        };
        if let Some(parent) = unit.parent.as_ref().and_then(|parent| index.get(parent)) {
            holds[*parent].0 += holds[at].0;
            holds[*parent].1 += holds[at].1;
            if has_team {
                below_has_team[*parent] = true;
                below_sum[*parent] = below_sum[*parent]
                    .zip(waiting[at])
                    .map(|(sum, one)| sum + one);
            }
        }
    }
    units
        .iter()
        .enumerate()
        .map(|(at, unit)| ChartUnit {
            id: unit.id.clone(),
            label: unit.label.clone(),
            parent: unit.parent.clone(),
            head: unit.head.clone(),
            team: unit.team.as_ref().map(|place| ChartTeam {
                node: place.node.clone(),
                talk_custody: body.talk_custody(&unit.id).unwrap_or_default(),
            }),
            holds: ChartHolds {
                people: holds[at].0,
                agents: holds[at].1,
            },
            waiting: waiting[at],
            targets: body.targets_of(&unit.id).to_vec(),
            runtime_lead: unit
                .team
                .as_ref()
                .and_then(|place| views.get(&place.id))
                .and_then(|seen| seen.lead.clone())
                .filter(|lead| lead.party.is_none() || lead.party != unit.head),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::org::{Role, Root};
    use agency_proto::{AccountKey, PublicKey};
    use proptest::prelude::*;
    use serde_json::json;

    fn member(id: &str, kind: ChartMemberKind) -> ChartMember {
        ChartMember {
            id: Id::parse(id).unwrap(),
            label: id.into(),
            kind,
            role: None,
            unit: None,
            reports_to: None,
            heads: vec![],
            team: None,
        }
    }

    #[test]
    fn the_viewer_is_the_account_only_when_the_chart_draws_it_as_a_person() {
        let members = [
            member("alice", ChartMemberKind::Person),
            member("helper", ChartMemberKind::Agent),
        ];
        let viewer = |account: &str| viewer_of(&Id::parse(account).unwrap(), &members);
        assert_eq!(viewer("alice"), Some(Id::parse("alice").unwrap()));
        assert_eq!(
            viewer("web-node"),
            None,
            "an account the chart does not draw"
        );
        assert_eq!(viewer("helper"), None, "an agent is no account's member");
    }

    fn account_key() -> PublicKey {
        AccountKey::from_seed([9; 32]).public()
    }

    /// An org written in units with the units `u0` to `u2` and a seat for each of `places`, in that unit or none.
    fn org_with_seats(places: &[Option<u8>]) -> OrgDefinition {
        let id = |raw: &str| Id::parse(raw).unwrap();
        let empty = OrgDefinition::new(
            id("acme"),
            "Acme".into(),
            Root::new(id("alice"), account_key()),
            "2026-12-01T00:00:00Z".into(),
        );
        let units: Vec<_> = (0..3)
            .map(|n| json!({ "id": format!("u{n}"), "label": format!("Unit {n}") }))
            .collect();
        let seats: Vec<_> = places
            .iter()
            .enumerate()
            .map(|(at, unit)| {
                let mut seat = json!({ "id": format!("s{at}"), "label": format!("Seat {at}") });
                if let Some(unit) = unit {
                    seat["unit"] = json!(format!("u{unit}"));
                }
                seat
            })
            .collect();
        let mut body = serde_json::to_value(empty).unwrap();
        body["shape"] = json!(2);
        body["units"] = json!(units);
        body["seats"] = json!(seats);
        serde_json::from_value(body).unwrap()
    }

    fn reader(role: Role) -> Person {
        let id = Id::parse("bob").unwrap();
        let mut person = Person::new(id.clone(), "Bob", id, account_key());
        person.role = role;
        person
    }

    proptest! {
        #[test]
        fn a_reader_of_the_people_gets_each_seat_in_its_place_and_an_answerer_gets_none(
            places in prop::collection::vec(prop::option::of(0u8..3), 0..8),
        ) {
            let body = org_with_seats(&places);
            prop_assert_eq!(seats_of(&body, &reader(Role::Answerer)), None);
            let seats = seats_of(&body, &reader(Role::Member)).unwrap();
            let shown: Vec<_> = seats
                .iter()
                .map(|seat| (seat.id.to_string(), seat.unit.as_ref().map(Id::to_string)))
                .collect();
            let written: Vec<_> = places
                .iter()
                .enumerate()
                .map(|(at, unit)| (format!("s{at}"), unit.map(|n| format!("u{n}"))))
                .collect();
            prop_assert_eq!(shown, written);
        }
    }
}
