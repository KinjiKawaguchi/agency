//! The owner's app states, moves or takes out a project's aim (docs/protocol.md, "An aim, from the owner's client"): the
//! same change `agency plan-aim` and `plan-unaim` make, asked of the root's node, which holds it for the owner's
//! `agency root-sign` when its root key asks for presence and signs it at once when it does not. The request is the
//! owner's: the route that calls this has admitted only the owner, so this never reads a signature of a device.
use crate::error::{Error, ErrorKind, Result};
use crate::kpis::{drop_aim, put_aim};
use crate::node::Node;
use crate::pending_root::{hold, must_hold, waiting, RootChange};
use agency_proto::envelope::is_target;
use agency_proto::root_change::{waiting_message, PendingRootAnswer, RootAnswer};
use agency_proto::{Id, OrgDefinition};

/// The longest item reference an aim names, as the definition's own check has it.
const LONGEST_EPIC: usize = 200;

/// What the owner asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AimChange {
    /// States that the team's plan aims `epic` at `kpi`; with `replaces`, moves the aim from that KPI.
    Set {
        team: Id,
        epic: String,
        kpi: Id,
        replaces: Option<Id>,
    },
    /// Takes the aim of `epic` at `kpi` out.
    Clear { team: Id, epic: String, kpi: Id },
}

impl AimChange {
    fn kpis(&self) -> Vec<&Id> {
        match self {
            Self::Set { kpi, replaces, .. } => std::iter::once(kpi).chain(replaces).collect(),
            Self::Clear { kpi, .. } => vec![kpi],
        }
    }

    fn held(&self, by: Id) -> RootChange {
        match self.clone() {
            Self::Set {
                team,
                epic,
                kpi,
                replaces,
            } => RootChange::SetAim {
                by,
                team,
                epic,
                kpi,
                replaces,
            },
            Self::Clear { team, epic, kpi } => RootChange::ClearAim {
                by,
                team,
                epic,
                kpi,
            },
        }
    }

    /// Makes the change in a definition: the checks the commands make.
    fn apply(&self, body: &mut OrgDefinition) -> Result<()> {
        match self {
            Self::Set {
                team,
                epic,
                kpi,
                replaces,
            } => put_aim(body, team, epic, kpi, replaces.as_ref()),
            Self::Clear { team, epic, kpi } => drop_aim(body, team, epic, kpi).map_err(|error| {
                // An aim that is not there is a state the change cannot take, as for a repeat.
                if error.kind == ErrorKind::NotFound && body.team(team).is_some() {
                    Error::new(ErrorKind::Conflict, error.message)
                } else {
                    error
                }
            }),
        }
    }
}

/// Checks the request against the org's definition and the nodes that must read the version, then holds it for
/// `agency root-sign` (`RootAnswer::Pending`) or, when the root key signs without asking, signs the version at once.
/// The same request again while one waits answers the same handle.
pub fn request(node: &Node, org: &Id, change: AimChange) -> Result<RootAnswer> {
    let current = crate::orgs::load(node, org).map_err(|_| Error::not_found("not found"))?;
    if !crate::orgs::is_root(node, &current) {
        return Err(Error::new(
            ErrorKind::Conflict,
            format!("this node does not hold the root key of {org}"),
        ));
    }
    check_shape(&change)?;
    for kpi in change.kpis() {
        if !current.body.kpis.iter().any(|one| &one.id == kpi) {
            return Err(Error::new(
                ErrorKind::Conflict,
                format!("the org lists no KPI {kpi}"),
            ));
        }
    }
    let mut trial = OrgDefinition::successor_of(&current, node.now_text());
    change.apply(&mut trial)?;
    crate::capabilities::check_before_signing(node, &current.body, &trial)?;
    if !must_hold(node, &current) {
        let doc = crate::orgs::amend(node, org, |body| change.apply(body))?;
        return Ok(RootAnswer::Signed(Box::new(doc)));
    }
    let held = change.held(node.account());
    let same = waiting(node)?
        .into_iter()
        .find(|one| &one.org == org && one.change == held);
    match same {
        Some(one) => Ok(RootAnswer::Pending(PendingRootAnswer {
            pending: one.id,
            message: waiting_message(),
        })),
        None => hold(node, org, held),
    }
}

/// The shape of the project's name: a stated aim takes only an item reference under an envelope target's rule (what a
/// ticket's `ref` is by the same rule, so text someone made up cannot reach the presence prompt); one to take out may be
/// any text an aim of the plan has, up to the length the definition allows.
fn check_shape(change: &AimChange) -> Result<()> {
    match change {
        AimChange::Set { epic, .. } if !is_target(epic) => Err(Error::bad_request(
            "the project is not a reference that names one (1 to 120 letters, digits and ._#-)",
        )),
        AimChange::Clear { epic, .. } if epic.is_empty() || epic.chars().count() > LONGEST_EPIC => {
            Err(Error::bad_request("the project is not a reference"))
        }
        AimChange::Set { .. } | AimChange::Clear { .. } => Ok(()),
    }
}
