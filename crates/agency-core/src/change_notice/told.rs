//! The words of a change in a push notice. A push leaves the org's machines and lights up a locked screen, so the amounts of
//! a team's plan, the name and the number of a KPI that changes, and who answers for a seat or an external party stay in
//! the history: the notice says that there is such a change, and of what.
use agency_proto::history::{ChangeOutcome, ChangeStep, ChangeSubject, HistoryChange};

/// What a notice says of a change only by its place.
enum Withheld {
    Plan,
    Targets,
    Kpi,
    FirstKpi,
    Answerers,
}

/// What a notice says of the change `words`, whose fields are `fields`.
pub(super) fn told(words: &str, fields: &HistoryChange) -> String {
    let (Some(withheld), Some(id)) = (withheld(fields), fields.id.as_deref()) else {
        return words.to_owned();
    };
    match withheld {
        Withheld::Plan => format!("change the plan of team {id}"),
        Withheld::Targets => format!("change the targets of unit {id}"),
        Withheld::Kpi => format!("change KPI {id}"),
        Withheld::FirstKpi => format!("say what KPI {id} measures"),
        Withheld::Answerers if fields.about == ChangeSubject::ExternalParty => {
            format!("change who answers for external party {id}")
        }
        Withheld::Answerers => format!("change who answers for seat {id}"),
    }
}

fn withheld(fields: &HistoryChange) -> Option<Withheld> {
    match fields.became.as_ref()? {
        ChangeOutcome::PlannedWeeklyBudgetUsd(_)
        | ChangeOutcome::PlannedShares(_)
        | ChangeOutcome::Aim(_)
        | ChangeOutcome::NoAim(_)
        | ChangeOutcome::Step(ChangeStep::NoPlan) => Some(Withheld::Plan),
        ChangeOutcome::Target(_) | ChangeOutcome::NoTarget(_) => Some(Withheld::Targets),
        // Of a KPI that is added there is nothing before.
        ChangeOutcome::KpiKind(_) | ChangeOutcome::KpiUnit(_) | ChangeOutcome::GoodWhen(_)
            if fields.was.is_none() =>
        {
            Some(Withheld::FirstKpi)
        }
        ChangeOutcome::KpiKind(_)
        | ChangeOutcome::KpiUnit(_)
        | ChangeOutcome::GoodWhen(_)
        | ChangeOutcome::Step(ChangeStep::ShownToTeams | ChangeStep::NotShownToTeams) => {
            Some(Withheld::Kpi)
        }
        ChangeOutcome::Name(_) if fields.about == ChangeSubject::Kpi => Some(Withheld::Kpi),
        ChangeOutcome::AnsweredBy(_) | ChangeOutcome::Step(ChangeStep::TeamOwnerAnswers) => {
            Some(Withheld::Answerers)
        }
        // Named one by one, so that a value added later is looked at here before it is in a push.
        ChangeOutcome::Name(_)
        | ChangeOutcome::Step(_)
        | ChangeOutcome::WeeklyBudgetUsd(_)
        | ChangeOutcome::Unit(_)
        | ChangeOutcome::InUnit(_)
        | ChangeOutcome::Node(_)
        | ChangeOutcome::Role(_)
        | ChangeOutcome::Root(_)
        | ChangeOutcome::Account(_)
        | ChangeOutcome::Head(_)
        | ChangeOutcome::Owner(_)
        | ChangeOutcome::AddedBy(_)
        | ChangeOutcome::TalkCustody(_)
        | ChangeOutcome::Takes(_)
        | ChangeOutcome::GivesUp(_)
        | ChangeOutcome::KeyTerms(_)
        | ChangeOutcome::Keys(_)
        | ChangeOutcome::Job(_)
        | ChangeOutcome::RunsOn(_)
        | ChangeOutcome::WorkingSections(_)
        | ChangeOutcome::Runtime(_)
        | ChangeOutcome::SevenDayThreshold(_)
        | ChangeOutcome::FundingReader(_)
        | ChangeOutcome::FundingReaderKey(_)
        | ChangeOutcome::NoFundingReader(_)
        | ChangeOutcome::ProofKey(_)
        | ChangeOutcome::NoProofKey(_)
        | ChangeOutcome::NodeProof(_)
        | ChangeOutcome::NodeProofChanged(_)
        | ChangeOutcome::Custody(_)
        | ChangeOutcome::AddedAt(_)
        | ChangeOutcome::TakesPart(_)
        | ChangeOutcome::TakesNoPart(_) => None,
    }
}

#[cfg(test)]
mod tests;
