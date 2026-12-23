//! A new KPI of an org, from the owner's app (docs/protocol.md, "A KPI, from the owner's client"): `kpis[]` of the
//! org's definition, which the root key alone states, asked of the root's node. It holds the change for the owner's
//! `agency root-sign` when its root key asks for presence.
use crate::error::{Error, ErrorKind, Result};
use crate::node::Node;
use crate::owner_changes::{self, quoted, OwnerChange};
use agency_proto::org::label_ok_to_write;
use agency_proto::outcome::{GoodWhen, Kpi, KpiKind, KpiUnit};
use agency_proto::root_change::RootAnswer;
use agency_proto::{Id, OrgDefinition};

/// Checks the owner's request, then holds it for `agency root-sign` or, when the root key signs without asking, signs
/// the version at once. The label and the definition's own rules (the most KPIs an org states) are checked here as
/// well as at signing, so that the app is told at the request and the owner is never asked to sign a refused version.
pub fn request(node: &Node, org: &Id, kpi: Kpi) -> Result<RootAnswer> {
    if !label_ok_to_write(&kpi.label) {
        return Err(Error::bad_request(
            "a KPI's label is 1 to 80 characters, none of which hides or reorders how it reads",
        ));
    }
    let new = kpi.clone();
    let checks = |current: &OrgDefinition| {
        let mut trial = current.clone();
        crate::kpis::put_kpi(&mut trial, new)?;
        trial
            .validate()
            .map_err(|why| Error::new(ErrorKind::Conflict, why))
    };
    let held = OwnerChange::AddKpi {
        by: node.account(),
        kpi,
    };
    owner_changes::request(node, org, held, checks)
}

/// The words of the change, for the desk and the presence prompt: what the version will state of the KPI. The label is
/// text someone wrote, so it is quoted.
pub(crate) fn words(kpi: &Kpi) -> String {
    let kind = match kpi.kind {
        KpiKind::Business => "business",
        KpiKind::Product => "product",
    };
    let unit = match &kpi.unit {
        KpiUnit::Money { currency } => format!("in {}", currency.as_str()),
        KpiUnit::Percent => "in percent".to_owned(),
        KpiUnit::Count => "as a count".to_owned(),
        KpiUnit::Ratio => "as a ratio".to_owned(),
        KpiUnit::Seconds => "in seconds".to_owned(),
    };
    let better = match kpi.good_when {
        GoodWhen::Higher => "higher",
        GoodWhen::Lower => "lower",
    };
    format!(
        "add the {kind} KPI {} ({}), measured {unit}, {better} is better",
        quoted(&kpi.label),
        kpi.id
    )
}

#[cfg(test)]
mod tests {
    use super::words;
    use agency_proto::outcome::{Currency, GoodWhen, Kpi, KpiKind, KpiUnit};

    #[test]
    fn the_words_say_everything_the_owner_signs() {
        let kpi = |kind, unit, good_when| Kpi {
            id: agency_proto::Id::parse("signups").unwrap(),
            label: "Sign\u{202e}\"ups".into(),
            kind,
            unit,
            good_when,
            shown_to_teams: false,
        };
        let money = KpiUnit::Money {
            currency: Currency::parse("USD").unwrap(),
        };
        assert_eq!(
            words(&kpi(KpiKind::Business, money, GoodWhen::Higher)),
            r#"add the business KPI "Sign?\"ups" (signups), measured in USD, higher is better"#
        );
        for (unit, said) in [
            (KpiUnit::Percent, "in percent"),
            (KpiUnit::Count, "as a count"),
            (KpiUnit::Ratio, "as a ratio"),
            (KpiUnit::Seconds, "in seconds"),
        ] {
            let shown = words(&kpi(KpiKind::Product, unit, GoodWhen::Lower));
            let wanted = format!(
                r#"add the product KPI "Sign?\"ups" (signups), measured {said}, lower is better"#
            );
            assert_eq!(shown, wanted);
        }
    }
}
