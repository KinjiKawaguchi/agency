//! The figures a team's runtime is handed with `view` (docs/protocol.md, "Figures for a team's harness"): for each KPI
//! the team's plan aims at, the latest number the owner entered, when the org's signed definition marks the KPI as shown
//! to teams; otherwise only that it is not. The numbers are the owner's and stay on this node: a team gets the one latest
//! number of a KPI a person marked, for the KPIs its own plan aims at, and nothing else.
use crate::config::HostedTeam;
use crate::node::Node;
use crate::outcomes::effective;
use agency_proto::figures::{decimal_text, KpiFigure, MOST_FIGURES};
use agency_proto::observation::Observation;
use agency_proto::{Id, OrgDefinition};

/// The KPIs the team's plan aims at, once each, in the plan's order, as the definition lists them.
fn aimed_kpis<'a>(definition: &'a OrgDefinition, team: &Id) -> Vec<&'a agency_proto::outcome::Kpi> {
    let aims = definition
        .team(team)
        .and_then(|place| place.plan)
        .map(|plan| plan.aims)
        .unwrap_or_default();
    let mut seen = std::collections::HashSet::new();
    aims.iter()
        .filter(|aim| seen.insert(aim.kpi.clone()))
        .filter_map(|aim| definition.kpis.iter().find(|kpi| kpi.id == aim.kpi))
        .take(MOST_FIGURES)
        .collect()
}

/// The latest number of `kpi` of those that count: the one of the latest day.
fn latest<'a>(
    counted: &'a std::collections::BTreeMap<(Id, String), Observation>,
    kpi: &Id,
) -> Option<&'a Observation> {
    counted
        .values()
        .filter(|one| &one.kpi == kpi)
        .max_by(|a, b| a.date.as_str().cmp(b.date.as_str()))
}

/// The entry for each KPI the team's plan aims at. The numbers are read only when a KPI is marked as shown.
pub fn figures_of(
    node: &Node,
    definition: &OrgDefinition,
    hosted: &HostedTeam,
) -> crate::error::Result<Vec<KpiFigure>> {
    let kpis = aimed_kpis(definition, &hosted.team);
    let counted = if kpis.iter().any(|kpi| kpi.shown_to_teams) {
        effective(node.store().observations(&hosted.org)?)
    } else {
        Default::default()
    };
    Ok(kpis
        .into_iter()
        .map(|kpi| entry_of(kpi, &counted))
        .collect())
}

/// The entries when the numbers cannot be read: the same KPIs, none with a number. A KPI the definition does not mark is
/// still said to be withheld, and one it marks is said to have no number, so that no number handed before outlives the mark
/// or the aim.
pub fn figures_without_numbers(definition: &OrgDefinition, hosted: &HostedTeam) -> Vec<KpiFigure> {
    let counted = Default::default();
    aimed_kpis(definition, &hosted.team)
        .into_iter()
        .map(|kpi| entry_of(kpi, &counted))
        .collect()
}

fn entry_of(
    kpi: &agency_proto::outcome::Kpi,
    counted: &std::collections::BTreeMap<(Id, String), Observation>,
) -> KpiFigure {
    if !kpi.shown_to_teams {
        return KpiFigure::withheld(kpi.id.clone());
    }
    let figure = latest(counted, &kpi.id).and_then(|one| {
        decimal_text(one.value)
            .map(|value| KpiFigure::measured(kpi.id.clone(), value, one.date.as_str(), &one.source))
    });
    figure.unwrap_or_else(|| KpiFigure::unmeasured(kpi.id.clone()))
}

/// Offers the team's runtime the figures of its plan's KPIs, before its next `view`. A failure to read the numbers is
/// said in the node's journal, and what is offered then holds no number (`figures_without_numbers`), never what was
/// offered before: the definition may have taken a mark or an aim away since.
pub(crate) fn offer(node: &Node, definition: &OrgDefinition, hosted: &HostedTeam) {
    let figures = figures_of(node, definition, hosted).unwrap_or_else(|error| {
        node.journal().warn(
            "figures",
            &format!(
                "the figures of {}/{} could not be read, so no number is handed to its runtime ({})",
                hosted.org, hosted.team, error
            ),
        );
        figures_without_numbers(definition, hosted)
    });
    node.runtime()
        .offer_figures(hosted, node.now_text(), figures);
}
