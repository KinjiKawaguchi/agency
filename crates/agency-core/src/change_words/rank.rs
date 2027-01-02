//! What the prompt and the notice name first, and never only count (docs/protocol.md, "What the owner is told"):
//! what no words name, revoked keys, devices, people and who may answer for whom, nodes and where a team runs,
//! delegations and the root's keys, budgets, what teams are shown, then removals, then moves and who added something, and
//! then the names of devices, people and nodes.
use agency_proto::history::{ChangeKind, ChangeOutcome, ChangeStep, ChangeSubject, HistoryChange};

/// The place of a change no words name: ahead of every other, since nothing says what it is.
pub const UNNAMED_RANK: u8 = 0;
const REVOKED_KEYS: u8 = 1;
const DEVICES: u8 = 2;
const PEOPLE: u8 = 3;
const NODES: u8 = 4;
const KEYS: u8 = 5;
const BUDGETS: u8 = 6;
const SHOWN: u8 = 7;
const REMOVALS: u8 = 8;
const MOVES: u8 = 9;
const NAMES: u8 = 10;

/// The place after every leading kind, of a change that is named whatever else there is for another reason.
pub const AFTER_THE_LEADING: u8 = 11;

/// Where `change` leads, the smallest first; `None` for one that may be counted with others. A seat that goes is not
/// led with as a removal: whoever takes it is named.
pub fn lead_rank(change: &HistoryChange) -> Option<u8> {
    let by_value = change.became.as_ref().and_then(rank_of_value);
    if by_value.is_some() {
        return by_value;
    }
    let rank = match change.about {
        ChangeSubject::RevokedKeys => REVOKED_KEYS,
        ChangeSubject::Device | ChangeSubject::Member | ChangeSubject::Node
            if matches!(change.became, Some(ChangeOutcome::Name(_))) =>
        {
            NAMES
        }
        ChangeSubject::Device => DEVICES,
        ChangeSubject::Member => PEOPLE,
        ChangeSubject::Node => NODES,
        ChangeSubject::Team if is_placed_on_a_node(change) => NODES,
        ChangeSubject::Root
        | ChangeSubject::RecoveryKey
        | ChangeSubject::SequencerKey
        | ChangeSubject::UnitKey => KEYS,
        ChangeSubject::WeeklyBudget => BUDGETS,
        ChangeSubject::Seat => return None,
        ChangeSubject::Org
        | ChangeSubject::Department
        | ChangeSubject::Team
        | ChangeSubject::Kpi
        | ChangeSubject::ExternalParty
        | ChangeSubject::Agent => match change.kind {
            ChangeKind::Removed => REMOVALS,
            ChangeKind::Added | ChangeKind::Changed => return None,
        },
    };
    Some(rank)
}

/// Whether it says where a team that is added runs: a change of the team that gives a place and no value. The line that
/// adds the team has a place too, which is its unit.
fn is_placed_on_a_node(change: &HistoryChange) -> bool {
    change.kind == ChangeKind::Changed && change.place.is_some() && change.became.is_none()
}

/// The place of a change that leads for what it says, whatever it is about. What something is in, and which agent added
/// it, decide whose key reaches it and whose budget it counts in, so neither is only counted. There can be as many of
/// them as the org has units, so they come after what a version changes few of.
fn rank_of_value(became: &ChangeOutcome) -> Option<u8> {
    match became {
        ChangeOutcome::AnsweredBy(_) | ChangeOutcome::Step(ChangeStep::TeamOwnerAnswers) => {
            Some(PEOPLE)
        }
        ChangeOutcome::Node(_) => Some(NODES),
        ChangeOutcome::Unit(_)
        | ChangeOutcome::AddedBy(_)
        | ChangeOutcome::Step(ChangeStep::NoUnit | ChangeStep::NoAdder) => Some(MOVES),
        ChangeOutcome::PlannedWeeklyBudgetUsd(_) | ChangeOutcome::Step(ChangeStep::NoPlan) => {
            Some(BUDGETS)
        }
        ChangeOutcome::Step(ChangeStep::ShownToTeams | ChangeStep::NotShownToTeams) => Some(SHOWN),
        _ => None,
    }
}
