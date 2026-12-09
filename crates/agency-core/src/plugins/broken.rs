//! What the reads and the attachments change in the record of broken rules ("When a rule breaks" of "Plugins" in
//! docs/protocol.md; agency#3449): a good read tells the record the state of each rule of its attachment, and the record
//! follows the attachments and the definitions as they are. Each change is a step of `breakings`, taken under the
//! node's write lock, which the caller holds, and written only when it changed the record. A record that cannot be read
//! fails closed: it is left as it is and no step is taken (`status` says so).
use super::breakings::{Action, RuleBreakings, RuleOf};
use super::panels::rule_state;
use super::{names_unit, PluginState};
use crate::error::Result;
use crate::node::Node;
use agency_proto::plugin::{OnBroken, PluginAttachment, ReadAnswer, RuleSpec};

/// What a broken rule does besides marking its unit, of what an attachment's `onBroken` names.
pub(super) fn actions_of(on_broken: &[OnBroken]) -> Vec<Action> {
    on_broken
        .iter()
        .filter_map(|one| match one {
            OnBroken::Mark => None,
            OnBroken::Notify => Some(Action::Notify),
            OnBroken::Request => Some(Action::Request),
        })
        .collect()
}

/// After a good read of `attachment`, whose plugin describes `rules`: the state of each rule against `answer`.
pub(super) fn observe(
    node: &Node,
    attachment: &PluginAttachment,
    rules: &[RuleSpec],
    answer: &ReadAnswer,
) -> Result<()> {
    let (actions, now) = (actions_of(&attachment.on_broken), node.now());
    changed(node, |record| {
        rules.iter().fold(record, |record, rule| {
            let state = rule_state(rule, attachment, Some(answer));
            record.observed(&rule_of(attachment, rule), state, &actions, now)
        })
    })
}

/// The record follows the attachments of `state` and the definitions the node has: a breaking whose attachment is
/// taken away or no longer names an action, or whose unit its org's definition no longer names, ends.
pub(super) fn follow(node: &Node, state: &PluginState) -> Result<()> {
    changed(node, |record| {
        record.followed(|rule| named(node, state, rule))
    })
}

/// The actions the attachment of `rule` names now; none when it is taken away or its unit is gone. A definition that
/// cannot be read ends nothing: whether the unit is gone is not known.
fn named(node: &Node, state: &PluginState, rule: &RuleOf) -> Option<Vec<Action>> {
    let attachment = state
        .attachments
        .iter()
        .find(|one| one.org == rule.org && one.unit == rule.unit && one.plugin == rule.plugin)?;
    let is_named = match node.store().load_org_shared(&rule.org) {
        Ok(current) => current.is_some_and(|current| names_unit(&current.body, &rule.unit)),
        Err(_) => true,
    };
    is_named.then(|| actions_of(&attachment.on_broken))
}

fn rule_of(attachment: &PluginAttachment, rule: &RuleSpec) -> RuleOf {
    RuleOf {
        org: attachment.org.clone(),
        unit: attachment.unit.clone(),
        plugin: attachment.plugin.clone(),
        rule: rule.id.clone(),
    }
}

/// Takes `step` on the record and writes it when it changed. A record that cannot be read is left as it is.
fn changed(node: &Node, step: impl FnOnce(RuleBreakings) -> RuleBreakings) -> Result<()> {
    let Ok(record) = node.store().rule_breakings() else {
        return Ok(());
    };
    let next = step(record.clone());
    if next == record {
        return Ok(());
    }
    node.store().save_rule_breakings(&next)
}
