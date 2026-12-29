//! What the custody rule asks of the org beside the two bodies: the ids its versions had, and the seats someone is on the
//! way to. The root's node reads both; the rule stays a pure function.
use crate::ids::Id;
use crate::org::OrgDefinition;
use std::collections::HashSet;

/// The org's past, as the root's node knows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OrgPast {
    /// `None` when a version is missing or cannot be read: then no id is known to be new.
    ids: Option<PastIds>,
    /// The seats with an open link (a claim link, or a join invite that names the seat) or a claim that waits.
    awaited_seats: HashSet<Id>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct PastIds {
    /// Every id a version had, for an entry of any kind.
    had: HashSet<Id>,
    /// The units a version ran a team in.
    teams: HashSet<Id>,
}

impl OrgPast {
    /// A past of which a version is missing or cannot be read: every added entry then needs the hardware.
    pub fn unknown() -> Self {
        Self::default()
    }

    /// The past of an org that had `versions`, every one of them.
    pub fn of<'a>(versions: impl IntoIterator<Item = &'a OrgDefinition>) -> Self {
        let ids = versions
            .into_iter()
            .fold(PastIds::default(), |past, version| past.with(version));
        Self {
            ids: Some(ids),
            awaited_seats: HashSet::new(),
        }
    }

    /// The same past, with `version` among its versions.
    pub fn with_version(self, version: &OrgDefinition) -> Self {
        Self {
            ids: self.ids.map(|ids| ids.with(version)),
            ..self
        }
    }

    /// The same past, with someone on the way to each of `seats`.
    pub fn with_awaited_seats(self, seats: impl IntoIterator<Item = Id>) -> Self {
        Self {
            awaited_seats: seats.into_iter().collect(),
            ..self
        }
    }

    /// Whether no version had `id`, for an entry of any kind.
    pub(super) fn is_new(&self, id: &Id) -> bool {
        self.ids.as_ref().is_some_and(|ids| !ids.had.contains(id))
    }

    /// Whether no version ran a team in unit `unit`.
    pub(super) fn never_ran_a_team(&self, unit: &Id) -> bool {
        self.ids
            .as_ref()
            .is_some_and(|ids| !ids.teams.contains(unit))
    }

    pub(super) fn is_awaited(&self, seat: &Id) -> bool {
        self.awaited_seats.contains(seat)
    }
}

impl PastIds {
    fn with(self, version: &OrgDefinition) -> Self {
        let Self { mut had, mut teams } = self;
        had.extend(ids_of(version));
        teams.extend(version.teams().map(|team| team.id));
        Self { had, teams }
    }
}

/// The id of every entry of `version`: a unit, a team, an agent (a retired one too), a person, a seat (one that was taken
/// too) and an external party.
fn ids_of(version: &OrgDefinition) -> impl Iterator<Item = Id> + '_ {
    let people = version
        .people
        .iter()
        .flat_map(|person| std::iter::once(&person.id).chain(&person.formerly));
    let agents = version.agents().iter().map(|agent| &agent.id);
    let parties = version
        .seats
        .iter()
        .map(|seat| &seat.id)
        .chain(version.externals.iter().map(|one| &one.id));
    version.units().map(|unit| unit.id).chain(
        people
            .chain(agents)
            .chain(&version.retired_agents)
            .chain(parties)
            .cloned(),
    )
}
