//! The words of a change in a push notice. A push leaves the org's machines and lights up a locked screen, so the amounts of
//! a team's plan, the name of a KPI and what it measures, and who answers for a seat or an external party stay in
//! the history: the notice says that there is such a change, and of what.
use agency_proto::history::{ChangeKind, ChangeOutcome, ChangeStep, ChangeSubject, HistoryChange};

/// What a notice says of a change only by its place.
enum Withheld {
    Plan,
    Targets,
    Kpi,
    AddedKpi,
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
        Withheld::AddedKpi => format!("add KPI {id}"),
        Withheld::Answerers => {
            // Of something that is added there is no one before.
            let verb = if fields.was.is_some() {
                "change"
            } else {
                "say"
            };
            let what = match fields.about {
                ChangeSubject::ExternalParty => "external party",
                _ => "seat",
            };
            format!("{verb} who answers for {what} {id}")
        }
    }
}

fn withheld(fields: &HistoryChange) -> Option<Withheld> {
    if fields.about == ChangeSubject::Kpi && fields.kind == ChangeKind::Added {
        return Some(Withheld::AddedKpi);
    }
    match fields.became.as_ref()? {
        ChangeOutcome::PlannedWeeklyBudgetUsd(_)
        | ChangeOutcome::PlannedShares(_)
        | ChangeOutcome::Aim(_)
        | ChangeOutcome::NoAim(_)
        | ChangeOutcome::Step(ChangeStep::NoPlan) => Some(Withheld::Plan),
        ChangeOutcome::Target(_) | ChangeOutcome::NoTarget(_) => Some(Withheld::Targets),
        // What an added KPI measures is a part of its addition: there is nothing before it.
        ChangeOutcome::KpiKind(_) | ChangeOutcome::KpiUnit(_) | ChangeOutcome::GoodWhen(_)
            if fields.was.is_none() =>
        {
            Some(Withheld::AddedKpi)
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
