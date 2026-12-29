//! Settings and limits against a plugin's last `describe` ("Plugins" in docs/protocol.md): what `PUT` of an attachment
//! refuses (400), what stops the node from starting for an entry of `config.json`, and what makes a read
//! `settingsChanged` when a later `describe` no longer takes what was kept. The words name a setting or a rule, never a
//! value.
use agency_proto::plugin::{check_setting, Description, RuleLimit, SettingValue};
use std::collections::{BTreeMap, BTreeSet};

/// Whether `description` takes every one of `settings` (by its name, with a value its spec takes) and has a rule for
/// every one of `limits`, each rule limited once.
pub fn fits(
    description: &Description,
    settings: &BTreeMap<String, SettingValue>,
    limits: &[RuleLimit],
) -> Result<(), String> {
    for (name, value) in settings {
        let spec = description
            .settings
            .iter()
            .find(|spec| spec.name.as_str() == name)
            .ok_or_else(|| format!("the plugin takes no setting {name}"))?;
        check_setting(spec, value)?;
    }
    let mut limited = BTreeSet::new();
    for limit in limits {
        if !description.rules.iter().any(|rule| rule.id == limit.rule) {
            return Err(format!("the plugin has no rule {}", limit.rule));
        }
        if !limited.insert(&limit.rule) {
            return Err(format!("the rule {} is limited twice", limit.rule));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use agency_proto::plugin::{RuleKind, RuleSpec, RuleUnit, SettingKind, SettingSpec};
    use agency_proto::target::TargetValue;
    use agency_proto::Id;

    fn id(raw: &str) -> Id {
        Id::parse(raw).unwrap()
    }

    fn described() -> Description {
        Description {
            plugins: vec!["agency-plugin/1".into()],
            version: Some("1.2.0".into()),
            settings: vec![SettingSpec {
                name: id("repos"),
                label: "Repositories".into(),
                kind: SettingKind::Lines,
                choices: None,
                default: None,
            }],
            rules: vec![RuleSpec {
                id: id("critical"),
                label: "Critical alerts".into(),
                kind: RuleKind::AtMost,
                measure: id("critical"),
                unit: RuleUnit::Count,
                default: None,
            }],
            outputs: vec![],
        }
    }

    fn settings(name: &str, value: SettingValue) -> BTreeMap<String, SettingValue> {
        BTreeMap::from([(name.to_owned(), value)])
    }

    fn limit(rule: &str) -> RuleLimit {
        RuleLimit {
            rule: id(rule),
            limit: TargetValue::parse("0").unwrap(),
        }
    }

    #[test]
    fn what_the_describe_takes_fits() {
        let repos = settings("repos", SettingValue::Lines(vec!["acme/app".into()]));
        assert_eq!(fits(&described(), &repos, &[limit("critical")]), Ok(()));
        assert_eq!(fits(&described(), &BTreeMap::new(), &[]), Ok(()));
    }

    #[test]
    fn a_setting_it_does_not_take_or_a_value_its_spec_refuses_does_not_fit() {
        let unknown = settings("token", SettingValue::Text("abc".into()));
        assert_eq!(
            fits(&described(), &unknown, &[]),
            Err("the plugin takes no setting token".into())
        );
        let wrong = settings("repos", SettingValue::Text("hidden-value".into()));
        let refused = fits(&described(), &wrong, &[]).unwrap_err();
        assert!(refused.starts_with("the setting repos takes"), "{refused}");
        assert!(!refused.contains("hidden-value"), "never the value");
    }

    #[test]
    fn a_limit_of_no_rule_or_a_rule_limited_twice_does_not_fit() {
        assert_eq!(
            fits(&described(), &BTreeMap::new(), &[limit("high")]),
            Err("the plugin has no rule high".into())
        );
        assert_eq!(
            fits(
                &described(),
                &BTreeMap::new(),
                &[limit("critical"), limit("critical")]
            ),
            Err("the rule critical is limited twice".into())
        );
    }
}
