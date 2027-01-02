//! The sentences of a name, a place, who may answer, a plan, a KPI, a target and a participant, from their fields alone.
use super::noun;
use crate::owner_changes::quoted;
use agency_proto::history::{
    ChangeOutcome, ChangeStep, ChangeSubject, HistoryChange, NamedId, Participant,
};
use agency_proto::org::{Allocation, HostedBy};
use agency_proto::outcome::{GoodWhen, KpiKind, KpiUnit};
use agency_proto::Custody;
use serde_json::{json, Value};

/// How a sentence names what it is about.
fn phrase(fields: &HistoryChange) -> String {
    let id = fields.id.as_deref().unwrap_or("?");
    match fields.about {
        ChangeSubject::Org => "the org".into(),
        ChangeSubject::Device => {
            let member = fields.member.as_ref().map_or("?", |id| id.as_str());
            format!("device {id} of {member}")
        }
        ChangeSubject::WeeklyBudget => format!("unit {id}"),
        about => format!("{} {id}", noun(about)),
    }
}

/// Who added it is said of a unit, whatever the unit is.
pub(super) fn with_adder(fields: &HistoryChange) -> String {
    match fields.about {
        ChangeSubject::Team | ChangeSubject::Department => {
            format!("unit {}", fields.id.as_deref().unwrap_or("?"))
        }
        _ => phrase(fields),
    }
}

fn answerers(value: Option<&ChangeOutcome>) -> String {
    match value {
        Some(ChangeOutcome::AnsweredBy(people)) => {
            let ids: Vec<&str> = people.iter().map(|one: &NamedId| one.id.as_str()).collect();
            ids.join(", ")
        }
        Some(ChangeOutcome::Step(ChangeStep::TeamOwnerAnswers)) => "the team's owner".into(),
        other => panic!("nobody answers: {other:?}"),
    }
}

fn kept(value: Option<&ChangeOutcome>) -> &'static str {
    match value {
        Some(ChangeOutcome::Custody(Custody::Hardware)) => "hardware",
        Some(ChangeOutcome::Custody(Custody::Browser)) => "a browser",
        Some(ChangeOutcome::Custody(Custody::File)) => "a file",
        Some(ChangeOutcome::Step(ChangeStep::NoCustody)) => "no place stated",
        other => panic!("no place of a key: {other:?}"),
    }
}

fn kind_of(kind: KpiKind) -> &'static str {
    match kind {
        KpiKind::Business => "business",
        KpiKind::Product => "product",
    }
}

fn unit_of(unit: &KpiUnit) -> String {
    match unit {
        KpiUnit::Money { currency } => format!("money in {}", currency.as_str()),
        KpiUnit::Percent => "percent".into(),
        KpiUnit::Count => "count".into(),
        KpiUnit::Ratio => "ratio".into(),
        KpiUnit::Seconds => "seconds".into(),
    }
}

fn good(when: GoodWhen) -> &'static str {
    match when {
        GoodWhen::Higher => "higher",
        GoodWhen::Lower => "lower",
    }
}

fn party(one: &Participant) -> String {
    let id = &one.known_as.id;
    one.kind
        .map_or(id.to_string(), |kind| format!("{} {id}", noun(kind)))
}

pub(super) fn step(fields: &HistoryChange, step: ChangeStep) -> String {
    let of = phrase(fields);
    match step {
        ChangeStep::NoUnit => match &fields.was {
            Some(ChangeOutcome::InUnit(unit)) => format!("take {of} out of unit {}", unit.id),
            other => panic!("no unit that it was in: {other:?}"),
        },
        ChangeStep::AskAboutGiven => format!("say what to ask {of} about"),
        ChangeStep::AskAboutChanged => format!("change what to ask {of} about"),
        ChangeStep::AskAboutCleared => format!("clear what to ask {of} about"),
        ChangeStep::HostedByRoot => format!("let the root's node host {of}"),
        ChangeStep::NotHostedByRoot => format!("no longer let the root's node host {of}"),
        ChangeStep::ShownToTeams => format!("show teams the number of {of}"),
        ChangeStep::NotShownToTeams => format!("no longer show teams the number of {of}"),
        ChangeStep::NoPlan => match &fields.was {
            Some(ChangeOutcome::PlannedWeeklyBudgetUsd(was)) => {
                format!("take away the plan of {of}, with its weekly budget of {was} USD")
            }
            other => panic!("no plan that was: {other:?}"),
        },
        ChangeStep::NoCustody | ChangeStep::TeamOwnerAnswers => {
            sentence(fields, &ChangeOutcome::Step(step))
        }
        other => panic!("{other:?} has its sentence elsewhere"),
    }
}

pub(super) fn sentence(fields: &HistoryChange, became: &ChangeOutcome) -> String {
    let of = phrase(fields);
    let id = fields.id.as_deref().unwrap_or("?");
    let was = fields.was.as_ref();
    match (became, was) {
        (ChangeOutcome::Name(now), Some(ChangeOutcome::Name(was))) => {
            format!("rename {of} from {} to {}", quoted(was), quoted(now))
        }
        (ChangeOutcome::Unit(_), None) => {
            let unit = fields.unit.as_ref().map_or("?", |id| id.as_str());
            format!("move {of} to unit {unit}")
        }
        (ChangeOutcome::Unit(_), Some(ChangeOutcome::InUnit(old))) => {
            let unit = fields.unit.as_ref().map_or("?", |id| id.as_str());
            format!("move {of} from unit {} to unit {unit}", old.id)
        }
        (ChangeOutcome::AnsweredBy(_), None) => {
            format!("let {} answer for {of}", answerers(Some(became)))
        }
        (ChangeOutcome::Custody(_), None) => {
            format!("keep the key of {of} in {}", kept(Some(became)))
        }
        (ChangeOutcome::Step(ChangeStep::NoCustody), None) => {
            format!("state no place where the key of {of} is kept")
        }
        (ChangeOutcome::KpiKind(now), None) => {
            format!("say that {of} is of the kind {}", kind_of(*now))
        }
        (ChangeOutcome::KpiUnit(now), None) => format!("measure {of} as {}", unit_of(now)),
        (ChangeOutcome::GoodWhen(now), None) => {
            format!("say that {of} is good when {}", good(*now))
        }
        (ChangeOutcome::AnsweredBy(_) | ChangeOutcome::Step(ChangeStep::TeamOwnerAnswers), was) => {
            let now = answerers(Some(became));
            format!("let {now} answer for {of}, in place of {}", answerers(was))
        }
        (ChangeOutcome::Custody(_) | ChangeOutcome::Step(ChangeStep::NoCustody), was) => {
            let (from, to) = (kept(was), kept(Some(became)));
            format!("change where the key of {of} is kept, from {from} to {to}")
        }
        (ChangeOutcome::AddedAt(now), Some(ChangeOutcome::AddedAt(was))) => {
            format!("change when {of} was added, from {was} to {now}")
        }
        (ChangeOutcome::WeeklyBudgetUsd(now), Some(ChangeOutcome::WeeklyBudgetUsd(was))) => {
            format!("change the weekly budget of unit {id} from {was} to {now} USD")
        }
        (ChangeOutcome::WeeklyBudgetUsd(now), None) => {
            format!("set a weekly budget of {now} USD for unit {id}")
        }
        (
            ChangeOutcome::PlannedWeeklyBudgetUsd(now),
            Some(ChangeOutcome::PlannedWeeklyBudgetUsd(was)),
        ) => format!("change the planned weekly budget of {of} from {was} to {now} USD"),
        (ChangeOutcome::PlannedWeeklyBudgetUsd(now), None) => {
            format!("plan a weekly budget of {now} USD for {of}")
        }
        (ChangeOutcome::PlannedShares(shares), None) => {
            let Allocation {
                new_feature,
                improvement,
                maintenance,
                debt,
                incident,
            } = shares;
            format!("plan the work of {of} as {new_feature}% new features, {improvement}% improvement, {maintenance}% maintenance, {debt}% debt, {incident}% incidents")
        }
        (ChangeOutcome::Aim(aim), None) => {
            format!(
                "aim project {} of {of} at KPI {}",
                quoted(&aim.epic),
                aim.kpi.id
            )
        }
        (ChangeOutcome::NoAim(aim), None) => {
            format!(
                "take the aim at KPI {} off project {} of {of}",
                aim.kpi.id,
                quoted(&aim.epic)
            )
        }
        (ChangeOutcome::KpiKind(now), Some(ChangeOutcome::KpiKind(was))) => {
            format!(
                "change the kind of {of} from {} to {}",
                kind_of(*was),
                kind_of(*now)
            )
        }
        (ChangeOutcome::KpiUnit(now), Some(ChangeOutcome::KpiUnit(was))) => {
            format!(
                "change the unit of {of} from {} to {}",
                unit_of(was),
                unit_of(now)
            )
        }
        (ChangeOutcome::GoodWhen(now), Some(ChangeOutcome::GoodWhen(was))) => {
            format!(
                "change when {of} is good from {} to {}",
                good(*was),
                good(*now)
            )
        }
        (ChangeOutcome::Target(now), Some(ChangeOutcome::Target(was))) => format!(
            "change the target of unit {id} for KPI {} from {} by {} to {} by {}",
            now.kpi.id, was.value, was.by, now.value, now.by
        ),
        (ChangeOutcome::Target(now), None) => {
            format!(
                "set the target of unit {id} for KPI {} to {} by {}",
                now.kpi.id, now.value, now.by
            )
        }
        (ChangeOutcome::NoTarget(kpi), None) => {
            format!("clear the target of unit {id} for KPI {}", kpi.id)
        }
        (ChangeOutcome::TakesPart(now), Some(ChangeOutcome::TakesPart(was))) => format!(
            "say that {} of {of} is {}, and no longer {}",
            now.participant,
            party(now),
            party(was)
        ),
        (ChangeOutcome::TakesPart(now), None) => {
            format!("say that {} of {of} is {}", now.participant, party(now))
        }
        (ChangeOutcome::TakesNoPart(name), Some(ChangeOutcome::TakesPart(was))) => {
            format!("no longer say that {name} of {of} is {}", party(was))
        }
        other => panic!("no sentence for {other:?}"),
    }
}

/// The changes of these values, on the org of `base`.
pub(super) fn changes() -> Vec<(&'static str, &'static str, Value)> {
    let seat = |label: &str, relays: Value, ask: Value, unit: Value| json!([{ "id": "designer", "label": label, "relays": relays, "askAbout": ask, "unit": unit }]);
    let external = |relays: Value, label: &str| json!([{ "id": "vendor", "label": label, "relays": relays, "askAbout": ["parts"], "addedBy": "scout" }]);
    let kpi = |label: &str, kind: &str, [unit, currency]: [Value; 2], good: &str, shown: bool| {
        let mut one =
            json!({ "id": "speed", "label": label, "kind": kind, "unit": unit, "goodWhen": good });
        if shown {
            one["shownToTeams"] = json!(true);
        }
        if !currency.is_null() {
            one["currency"] = currency;
        }
        json!([one])
    };
    let plan = |budget: u32, feature: u32, aims: Value| {
        json!({ "weeklyBudgetUsd": budget, "aims": aims,
            "allocation": { "newFeature": feature, "improvement": 100 - feature, "maintenance": 0, "debt": 0, "incident": 0 } })
    };
    let target = |value: &str| json!([{ "kpi": "speed", "value": value, "by": "2026-12-31" }]);
    let money = [json!("money"), json!("USD")];
    let percent = [json!("percent"), Value::Null];
    vec![
        (
            "",
            "seats",
            seat("Designer", json!(["bob"]), json!([]), Value::Null),
        ),
        (
            "",
            "seats",
            seat(
                "The \"designer\", and more",
                json!(["bob", "alice"]),
                json!(["logos"]),
                json!("ops"),
            ),
        ),
        ("", "externals", external(json!(["bob"]), "Vendor")),
        ("", "externals", external(json!(["alice"]), "Other")),
        ("", "kpis", kpi("Speed", "business", money, "lower", true)),
        ("", "kpis", kpi("Pace", "product", percent, "higher", false)),
        ("/units/0", "targets", target("9")),
        ("/units/0", "plan", plan(50, 60, json!([]))),
        (
            "/units/0",
            "plan",
            plan(80, 60, json!([{ "epic": "app#1", "kpi": "speed" }])),
        ),
        (
            "/units/0",
            "plan",
            plan(80, 10, json!([{ "epic": "app#2", "kpi": "speed" }])),
        ),
        (
            "/units/0/team",
            "participants",
            json!({ "scout": "bob", "draw": "designer" }),
        ),
        ("/units/0", "weeklyBudgetUsd", json!(40)),
        ("/units/0", "weeklyBudgetUsd", json!(60)),
        ("/units/0", "label", json!("Development")),
        ("/people/1", "label", json!("Robert")),
        ("/people/1", "account", json!("bob-at-home")),
        ("/people/1", "askAbout", json!(["billing"])),
        ("/people/1", "hostedBy", json!(HostedBy::Root)),
        ("/people/1/devices/0", "label", json!("Work laptop")),
        ("/people/1/devices/0", "custody", json!("browser")),
        ("/people/1/devices/0", "custody", json!("hardware")),
        (
            "/people/1/devices/0",
            "addedAt",
            json!("2026-12-02T00:00:00Z"),
        ),
        ("/agents/0", "label", json!("Scout two")),
        ("/agents/0", "addedBy", json!("scout")),
    ]
}
