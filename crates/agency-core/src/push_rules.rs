//! The notices of broken rules: a breaking whose `notify` the record claimed is told as the push kind `rule`
//! (docs/protocol.md, "When a rule breaks" and "Push notifications"). Its key, `rule/<org>/<unit>/<plugin>/<rule>/
//! <started>`, is kept in the notified list on the node and is in no payload. The `notify` counts as taken once the
//! push check records its key, whoever wanted the kind. A breaking that ends drops its claimed `notify` (`ended`), so it
//! is no candidate any more and its retries end.
use crate::error::Result;
use crate::node::Node;
use crate::notice::{Notice, NoticeKind};
use crate::plugins::breakings::{Action, Breaking, Outcome, RuleBreakings, Step};
use crate::plugins::rule_requests::unit_label;
use crate::push::Candidate;

/// The key of a breaking's notice in the notified list.
fn key_of(breaking: &Breaking) -> String {
    let rule = &breaking.rule;
    format!(
        "rule/{}/{}/{}/{}/{}",
        rule.org,
        rule.unit,
        rule.plugin,
        rule.rule,
        breaking.started.as_str()
    )
}

fn is_claimed(breaking: &Breaking) -> bool {
    matches!(breaking.step(Action::Notify), Some(Step::Claimed { .. }))
}

/// A notice for each open breaking whose `notify` is claimed. A record that cannot be read tells nothing (`agency
/// status` says so).
pub(crate) fn rule_candidates(node: &Node, is_hidden: bool) -> Vec<Candidate> {
    candidates_where(node, is_hidden, is_claimed)
}

/// The notices of the open breakings whose `notify` was told: no news, but a destination that failed to take one keeps
/// its retry while its breaking is open (`retry_failed` sends again only what is among its candidates). A breaking that
/// ended keeps no `notify` (`ended`), so its retries end with it.
pub(crate) fn told_rule_candidates(node: &Node, is_hidden: bool) -> Vec<Candidate> {
    candidates_where(node, is_hidden, |one| {
        matches!(one.step(Action::Notify), Some(Step::Done))
    })
}

fn candidates_where(
    node: &Node,
    is_hidden: bool,
    is_wanted: impl Fn(&Breaking) -> bool,
) -> Vec<Candidate> {
    let Ok(record) = node.store().rule_breakings() else {
        return Vec::new();
    };
    record
        .open
        .iter()
        .filter(|one| is_wanted(one))
        .map(|one| Candidate {
            key: key_of(one),
            notice: Notice {
                kind: NoticeKind::Rule {
                    org: one.rule.org.clone(),
                    unit: one.rule.unit.clone(),
                    plugin: one.rule.plugin.clone(),
                    rule: one.rule.rule.clone(),
                    label: (!is_hidden).then(|| unit_label(node, &one.rule)),
                },
                badge: 0,
            },
        })
        .collect()
}

/// The record once the push check recorded `notified`: a claimed `notify` whose key is there is told.
pub(crate) fn settled(
    record: RuleBreakings,
    notified: &[String],
    now: agency_proto::clock::OffsetDateTime,
) -> RuleBreakings {
    let claimed: Vec<Breaking> = record
        .open
        .iter()
        .filter(|one| is_claimed(one))
        .cloned()
        .collect();
    claimed.into_iter().fold(record, |record, one| {
        match notified.contains(&key_of(&one)) {
            true => record.settled(&one.rule, Action::Notify, Outcome::Told, now),
            false => record,
        }
    })
}

/// Writes `settled` under the node's write lock, after the push check saved `notified`.
pub(crate) async fn told(node: &Node, notified: &[String]) -> Result<()> {
    let _guard = node.write_lock().lock().await;
    let Ok(record) = node.store().rule_breakings() else {
        return Ok(());
    };
    let next = settled(record.clone(), notified, node.now());
    match next == record {
        true => Ok(()),
        false => node.store().save_rule_breakings(&next),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::breakings::RuleOf;
    use agency_proto::clock::{Duration, OffsetDateTime};
    use agency_proto::plugin::RuleState;
    use agency_proto::Id;

    fn rule() -> RuleOf {
        let id = |text: &str| Id::parse(text).expect("an id");
        RuleOf {
            org: id("acme"),
            unit: id("app"),
            plugin: id("deps"),
            rule: id("critical"),
        }
    }

    fn at(minutes: i64) -> OffsetDateTime {
        OffsetDateTime::UNIX_EPOCH + Duration::days(20_000) + Duration::minutes(minutes)
    }

    /// A broken rule whose `notify` is claimed at minute 0.
    fn claimed() -> RuleBreakings {
        RuleBreakings::default()
            .observed(&rule(), RuleState::Broken, &[Action::Notify], at(0))
            .claimed(&rule(), Action::Notify, None, at(0))
    }

    fn notify(record: &RuleBreakings) -> Option<Step> {
        record
            .breaking(&rule())
            .and_then(|one| one.step(Action::Notify))
            .cloned()
    }

    fn key(record: &RuleBreakings) -> String {
        key_of(record.breaking(&rule()).expect("a breaking"))
    }

    #[test]
    fn the_key_names_the_rule_and_the_breakings_start() {
        let record = claimed();
        let started = record
            .breaking(&rule())
            .expect("a breaking")
            .started
            .clone();
        assert_eq!(
            key(&record),
            format!("rule/acme/app/deps/critical/{}", started.as_str())
        );
    }

    #[test]
    fn a_claimed_notice_is_told_once_its_key_is_recorded_and_not_before() {
        let record = claimed();
        assert_eq!(
            settled(record.clone(), &[], at(1)),
            record,
            "not recorded yet"
        );
        let told = settled(record.clone(), &[key(&record)], at(1));
        assert_eq!(notify(&told), Some(Step::Done));
        assert_eq!(told.notices.len(), 1, "counted once, at its claim");
    }

    #[test]
    fn a_breaking_that_ends_drops_its_claimed_notice_so_it_is_no_candidate() {
        let ended = claimed().ended(&rule());
        assert!(ended.breaking(&rule()).is_none(), "{ended:?}");
        assert_eq!(settled(ended.clone(), &[], at(1)), ended);
    }
}
