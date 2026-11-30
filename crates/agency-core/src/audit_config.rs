//! The settings of the lasting record of applied decisions: how long its lines are kept, and whether a line holds the
//! decision's text and choice (docs/protocol.md, "The decision record").

use serde::{Deserialize, Serialize};

/// The days a line is kept when `audit.keepDays` is left out.
pub const DEFAULT_KEEP_DAYS: u32 = 365;
/// The most days a line may be kept.
pub const MOST_KEEP_DAYS: u32 = 3650;

/// `audit` in `config.json`. Every field has a default, so the section, or any of its fields, can be left out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct AuditConfig {
    /// How many days a line of the record is kept (1 to 3650; default 365). A day's lines are dropped together once
    /// that day is more than this many days ago.
    pub keep_days: u32,
    /// Whether a line holds the decision's text and choice (default `false`: a line says who decided what request,
    /// from which device and when, and nothing of what was said).
    pub keep_text: bool,
}

impl Default for AuditConfig {
    fn default() -> Self {
        Self {
            keep_days: DEFAULT_KEEP_DAYS,
            keep_text: false,
        }
    }
}

impl AuditConfig {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Why these settings cannot be used, in words for the owner.
    pub fn check(&self) -> Result<(), String> {
        match (1..=MOST_KEEP_DAYS).contains(&self.keep_days) {
            true => Ok(()),
            false => Err(format!("audit.keepDays must be 1 to {MOST_KEEP_DAYS}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_section_and_its_fields_can_be_left_out() {
        let none: AuditConfig = serde_json::from_str("{}").unwrap();
        assert_eq!(none, AuditConfig::default());
        assert_eq!((none.keep_days, none.keep_text), (365, false));
        let some: AuditConfig = serde_json::from_str(r#"{"keepText":true}"#).unwrap();
        assert_eq!((some.keep_days, some.keep_text), (365, true));
        assert!(!some.is_default());
        assert!(serde_json::from_str::<AuditConfig>(r#"{"keepDay":3}"#).is_err());
    }

    #[test]
    fn a_keep_of_none_or_of_more_than_ten_years_is_refused_with_the_name() {
        let with = |keep_days| AuditConfig {
            keep_days,
            ..AuditConfig::default()
        };
        assert_eq!(with(1).check(), Ok(()));
        assert_eq!(with(3650).check(), Ok(()));
        for wrong in [0, 3651] {
            assert_eq!(
                with(wrong).check(),
                Err("audit.keepDays must be 1 to 3650".into()),
                "{wrong}"
            );
        }
    }
}
