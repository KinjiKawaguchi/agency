//! What the org measures, in words: a KPI, and the number a unit means to reach for one.
use super::entries::{Entry, List};
use super::says::{kpi_of, Says};
use super::{changed, Change};
use agency_proto::history::{ChangeOutcome, ChangeStep, ChangeSubject, KpiTarget};
use agency_proto::outcome::{GoodWhen, Kpi, KpiKind, KpiUnit};
use agency_proto::target::Target;
use agency_proto::OrgDefinition;

pub(super) fn kpi_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
    let kpis = List {
        kind: "KPI",
        about: ChangeSubject::Kpi,
        id_of: |one: &Kpi| &one.id,
        label_of: |one: &Kpi| &one.label,
    };
    kpis.compare(
        &before.kpis,
        &after.kpis,
        |fields, _| fields,
        first_kpi_lines,
        kpi_lines,
        changes,
    );
}

fn kpi_lines(entry: &Entry, was: &Kpi, now: &Kpi) -> Vec<Change> {
    let kpi = entry.words();
    let said = [
        "shownToTeams",
        "label",
        "kind",
        "unit",
        "currency",
        "goodWhen",
    ];
    let shown = (was.shown_to_teams != now.shown_to_teams).then(|| {
        let (step, verb) = if now.shown_to_teams {
            (ChangeStep::ShownToTeams, "show")
        } else {
            (ChangeStep::NotShownToTeams, "no longer show")
        };
        entry.line(
            Says::step(step),
            format!("{verb} teams the number of {kpi}"),
        )
    });
    let kind = (was.kind != now.kind).then(|| {
        let (from, to) = (kind_words(was.kind), kind_words(now.kind));
        let words = format!("change the kind of {kpi} from {from} to {to}");
        entry.value_changed(
            ChangeOutcome::KpiKind(was.kind),
            ChangeOutcome::KpiKind(now.kind),
            words,
        )
    });
    let unit = (was.unit != now.unit).then(|| {
        let (from, to) = (unit_words(&was.unit), unit_words(&now.unit));
        let words = format!("change the unit of {kpi} from {from} to {to}");
        let value = |unit: &KpiUnit| ChangeOutcome::KpiUnit(unit.clone());
        entry.value_changed(value(&was.unit), value(&now.unit), words)
    });
    let good = (was.good_when != now.good_when).then(|| {
        let (from, to) = (good_words(was.good_when), good_words(now.good_when));
        let words = format!("change when {kpi} is good from {from} to {to}");
        let value = ChangeOutcome::GoodWhen;
        entry.value_changed(value(was.good_when), value(now.good_when), words)
    });
    [
        shown,
        entry.renamed(&was.label, &now.label),
        kind,
        unit,
        good,
        entry.beside(&said, was, now),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// What a KPI that is added measures, and whether teams see its number.
fn first_kpi_lines(entry: &Entry, kpi: &Kpi) -> Vec<Change> {
    let of = entry.words();
    let value = |became: ChangeOutcome, words: String| entry.line(Says::Value(became), words);
    let shown = kpi.shown_to_teams.then(|| {
        let words = format!("show teams the number of {of}");
        entry.line(Says::step(ChangeStep::ShownToTeams), words)
    });
    let measured = [
        value(
            ChangeOutcome::KpiKind(kpi.kind),
            format!("say that {of} is of the kind {}", kind_words(kpi.kind)),
        ),
        value(
            ChangeOutcome::KpiUnit(kpi.unit.clone()),
            format!("measure {of} as {}", unit_words(&kpi.unit)),
        ),
        value(
            ChangeOutcome::GoodWhen(kpi.good_when),
            format!("say that {of} is good when {}", good_words(kpi.good_when)),
        ),
    ];
    shown.into_iter().chain(measured).collect()
}

fn kind_words(kind: KpiKind) -> &'static str {
    match kind {
        KpiKind::Business => "business",
        KpiKind::Product => "product",
    }
}

fn unit_words(unit: &KpiUnit) -> String {
    match unit {
        KpiUnit::Money { currency } => format!("money in {}", currency.as_str()),
        KpiUnit::Percent => "percent".to_owned(),
        KpiUnit::Count => "count".to_owned(),
        KpiUnit::Ratio => "ratio".to_owned(),
        KpiUnit::Seconds => "seconds".to_owned(),
    }
}

fn good_words(good: GoodWhen) -> &'static str {
    match good {
        GoodWhen::Higher => "higher",
        GoodWhen::Lower => "lower",
    }
}

/// The targets of each unit, one by one: set, changed or cleared.
pub(super) fn target_changes(
    before: &OrgDefinition,
    after: &OrgDefinition,
    changes: &mut Vec<Change>,
) {
    for unit in after.units() {
        let id = &unit.id;
        let (old, new) = (before.targets_of(id), after.targets_of(id));
        if old == new {
            continue;
        }
        let about = if unit.team.is_some() {
            ChangeSubject::Team
        } else {
            ChangeSubject::Department
        };
        let fields = changed(about).with_id(id).with_name(&unit.label);
        let entry = Entry::new("target", format!("unit {id}"), fields);
        let count = changes.len();
        for target in new {
            let was = old.iter().find(|one| one.kpi == target.kpi);
            changes.extend(target_line(&entry, [before, after], was, target));
        }
        for gone in old
            .iter()
            .filter(|one| !new.iter().any(|kept| kept.kpi == one.kpi))
        {
            let words = format!("clear the target of unit {id} for KPI {}", gone.kpi);
            let says = Says::Value(ChangeOutcome::NoTarget(kpi_of(before, &gone.kpi)));
            changes.push(entry.line(says, words));
        }
        // The same targets in another order.
        if changes.len() == count {
            let says = Says::SentenceOnly("it says that the list changed, and not how");
            changes.push(entry.line(says, format!("change the targets of unit {id}")));
        }
    }
}

fn target_line(
    entry: &Entry,
    [before, after]: [&OrgDefinition; 2],
    was: Option<&Target>,
    now: &Target,
) -> Option<Change> {
    let value = |definition: &OrgDefinition, target: &Target| {
        ChangeOutcome::Target(KpiTarget::new(kpi_of(definition, &target.kpi), target))
    };
    let shown = |target: &Target| format!("{} by {}", target.value.as_str(), target.by.as_str());
    let of = format!("target of {} for KPI {}", entry.words(), now.kpi);
    match was {
        Some(was) if was == now => None,
        Some(was) => {
            let words = format!("change the {of} from {} to {}", shown(was), shown(now));
            Some(entry.value_changed(value(before, was), value(after, now), words))
        }
        None => {
            let words = format!("set the {of} to {}", shown(now));
            Some(entry.line(Says::Value(value(after, now)), words))
        }
    }
}
