//! What the prompt and the notice name first, and never only count (docs/protocol.md, "What the owner is told"):
//! what no words name, revoked keys, devices, people, nodes, delegations and the root's keys, budgets, then removals.
use agency_proto::history::{ChangeKind, ChangeSubject, HistoryChange};

/// The place of a change no words name: ahead of every other, since nothing says what it is.
pub const UNNAMED_RANK: u8 = 0;

/// The place after every leading kind, of a change that is named whatever else there is for another reason.
pub const AFTER_THE_LEADING: u8 = 8;

/// Where `change` leads, the smallest first; `None` for one that may be counted with others. A seat that goes is not
/// led with as a removal: whoever takes it is named.
pub fn lead_rank(change: &HistoryChange) -> Option<u8> {
    let rank = match change.about {
        ChangeSubject::RevokedKeys => 1,
        ChangeSubject::Device => 2,
        ChangeSubject::Member => 3,
        ChangeSubject::Node => 4,
        ChangeSubject::Root
        | ChangeSubject::RecoveryKey
        | ChangeSubject::SequencerKey
        | ChangeSubject::UnitKey => 5,
        ChangeSubject::WeeklyBudget => 6,
        ChangeSubject::Seat => return None,
        ChangeSubject::Org
        | ChangeSubject::Department
        | ChangeSubject::Team
        | ChangeSubject::Kpi
        | ChangeSubject::ExternalParty
        | ChangeSubject::Agent => match change.kind {
            ChangeKind::Removed => 7,
            ChangeKind::Added | ChangeKind::Changed => return None,
        },
    };
    Some(rank)
}
