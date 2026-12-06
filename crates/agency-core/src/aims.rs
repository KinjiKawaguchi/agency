//! The owner's app states, moves or takes out a project's aim (docs/protocol.md, "An aim, from the owner's client"): the
//! same change `agency plan-aim` and `plan-unaim` make, asked of the root's node, which holds it for the owner's
//! `agency root-sign` when its root key asks for presence and signs it at once when it does not. The request is the
//! owner's: the route that calls this has admitted only the owner, so this never reads a signature of a device.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::owner_changes::{self, OwnerChange};
use agency_proto::envelope::is_target;
use agency_proto::refusal::RefusalCode;
use agency_proto::root_change::RootAnswer;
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

    fn held(self, by: Id) -> OwnerChange {
        match self {
            Self::Set {
                team,
                epic,
                kpi,
                replaces,
            } => OwnerChange::SetAim {
                by,
                team,
                epic,
                kpi,
                replaces,
            },
            Self::Clear { team, epic, kpi } => OwnerChange::ClearAim {
                by,
                team,
                epic,
                kpi,
            },
        }
    }
}

/// Checks the request against the org's definition and the nodes that must read the version, then holds it for
/// `agency root-sign` (`RootAnswer::Pending`) or, when the root key signs without asking, signs the version at once.
/// The same request again while one waits answers the same handle.
pub fn request(node: &Node, org: &Id, change: AimChange) -> Result<RootAnswer> {
    let checks = |current: &OrgDefinition| {
        check_shape(&change)?;
        for kpi in change.kpis() {
            if !current.kpis.iter().any(|one| &one.id == kpi) {
                return Err(
                    Error::new(ErrorKind::Conflict, format!("the org lists no KPI {kpi}"))
                        .with_code(RefusalCode::KpiUnlisted),
                );
            }
        }
        Ok(())
    };
    owner_changes::request(node, org, change.clone().held(node.account()), checks)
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
