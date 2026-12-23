//! What the maintenance plugin takes and offers: the repositories it reads, and the rules over the figures of its
//! answer.
use super::host::API_ORIGIN;
use super::repository::REPOSITORIES;
use agency_proto::plugin::{
    Description, RuleKind, RuleSpec, RuleUnit, SettingKind, SettingSpec, PROTOCOL,
};
use agency_proto::target::TargetValue;
use agency_proto::Id;

/// The measure of critical and high alerts together, over every repository.
pub const URGENT_ALERTS: &str = "urgent-alerts";
/// The measure of the age, in seconds, of the oldest open dependency-update pull request over every repository.
pub const OLDEST_UPDATE: &str = "oldest-update-seconds";
/// 7 days, in seconds: the default limit of the age of an update pull request.
const SEVEN_DAYS: &str = "604800";

fn id(raw: &str) -> Id {
    Id::parse(raw).expect("a built-in id is an id")
}

fn target(raw: &str) -> TargetValue {
    TargetValue::parse(raw).expect("a built-in default is a target value")
}

pub fn description() -> Description {
    Description {
        plugins: vec![PROTOCOL.to_owned()],
        version: Some("1".to_owned()),
        settings: vec![
            SettingSpec {
                name: id(REPOSITORIES),
                label: "Repositories (owner/name, one a line)".to_owned(),
                kind: SettingKind::Lines,
                choices: None,
                default: None,
            },
            SettingSpec {
                name: id(API_ORIGIN),
                label: "GitHub API origin (https://host; GitHub's own when empty)".to_owned(),
                kind: SettingKind::Url,
                choices: None,
                default: None,
            },
        ],
        rules: vec![
            RuleSpec {
                id: id("no-urgent-alerts"),
                label: "Open critical or high alerts".to_owned(),
                kind: RuleKind::AtMost,
                measure: id(URGENT_ALERTS),
                unit: RuleUnit::Count,
                default: Some(target("0")),
            },
            RuleSpec {
                id: id("no-old-update"),
                label: "Age of the oldest open update pull request".to_owned(),
                kind: RuleKind::AtMost,
                measure: id(OLDEST_UPDATE),
                unit: RuleUnit::Seconds,
                default: Some(target(SEVEN_DAYS)),
            },
        ],
        outputs: vec![],
    }
}
