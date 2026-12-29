//! What the owner reads of the plugins' reads ("The routes" of "Plugins" in docs/protocol.md): the panels of a unit,
//! attached to it or to a unit above it, and the attachments of an org for its tree. A panel shows the kept answer as
//! the plugin gave it; the node evaluates the rules against it, and a rule nothing was read for is `unknown`, never
//! `ok`.
use super::reads::{reading, AttachmentOf, Reading};
use super::PluginState;
use crate::config::PluginConfig;
use crate::error::{Error, Result};
use crate::node::Node;
use agency_proto::clock::{self, Duration, OffsetDateTime};
use agency_proto::observation::Uncounted;
use agency_proto::org::OrgDefinition;
use agency_proto::plugin::{
    beyond, evaluate, Language, OnBroken, OrgAttachment, OrgPlugins, Panel, PanelRule, PanelState,
    PluginAttachment, ReadAnswer, RuleSpec, RuleState, UnitPlugins, UnreadableReason,
};
use agency_proto::target::TargetValue;
use agency_proto::Id;

/// A kept answer older than this many intervals is `stale`.
const STALE_AFTER_INTERVALS: i32 = 3;

/// `GET /api/orgs/<org>/units/<unit>/plugins`: a panel for each plugin that is on and attached to `unit` or to a unit
/// above it, the nearest first, the parts of a plugin built into the node in the reader's `language`.
pub fn unit_plugins(node: &Node, org: &Id, unit: &Id, language: Language) -> Result<UnitPlugins> {
    let definition = in_units(node, org)?;
    let above = unit_and_above(&definition, unit)
        .ok_or_else(|| Error::not_found(format!("no unit {unit} in org {org}")))?;
    let state = node.store().plugin_state()?;
    let shown = shown(node, org, &state, &definition);
    let panels = above
        .iter()
        .flat_map(|one| {
            shown
                .iter()
                .filter(move |(attachment, _)| &attachment.unit == one)
        })
        .map(|(attachment, plugin)| {
            let own = &attachment.unit == unit;
            panel(node, attachment, plugin, own, language)
        })
        .collect();
    Ok(UnitPlugins {
        org: org.clone(),
        unit: unit.clone(),
        panels,
    })
}

/// `GET /api/orgs/<org>/plugins`: each shown attachment of the org, with its panel's state, how many of its rules are
/// broken and unknown, and whether the org tree marks its unit: only when a rule is broken and its `onBroken` holds
/// `mark`.
pub fn org_plugins(node: &Node, org: &Id) -> Result<OrgPlugins> {
    let definition = in_units(node, org)?;
    let state = node.store().plugin_state()?;
    let attachments = shown(node, org, &state, &definition)
        .iter()
        .map(|(attachment, plugin)| {
            let panel = panel(node, attachment, plugin, false, Language::English);
            let count = |wanted: RuleState| {
                let rules = panel.rules.iter().filter(|rule| rule.state == wanted);
                u32::try_from(rules.count()).unwrap_or(u32::MAX)
            };
            let broken = count(RuleState::Broken);
            OrgAttachment {
                unit: attachment.unit.clone(),
                plugin: attachment.plugin.clone(),
                state: panel.state,
                broken,
                unknown: count(RuleState::Unknown),
                marked: Some(broken > 0 && attachment.on_broken.contains(&OnBroken::Mark)),
            }
        })
        .collect();
    Ok(OrgPlugins {
        org: org.clone(),
        attachments,
    })
}

/// The definition of `org`, which this node has and which is written in units; 404 otherwise.
fn in_units(node: &Node, org: &Id) -> Result<OrgDefinition> {
    node.store()
        .load_org_shared(org)?
        .map(|current| current.body.clone())
        .filter(OrgDefinition::is_in_units)
        .ok_or_else(|| Error::not_found(format!("no org {org} written in units")))
}

/// `unit` and the units above it, the nearest first; none when the definition does not name it. A chain is never
/// longer than the definition's units, so a definition with a loop ends.
fn unit_and_above(definition: &OrgDefinition, unit: &Id) -> Option<Vec<Id>> {
    let parent_of = |id: &Id| {
        definition
            .units()
            .find(|one| &one.id == id)
            .map(|one| one.parent)
    };
    let mut chain = vec![unit.clone()];
    let mut parent = parent_of(unit)?;
    while let Some(next) = parent.filter(|next| !chain.contains(next)) {
        parent = parent_of(&next).flatten();
        chain.push(next);
    }
    Some(chain)
}

/// The attachments of `org` that are shown: of a plugin that is on and available, on a unit the definition names.
pub(super) fn shown(
    node: &Node,
    org: &Id,
    state: &PluginState,
    definition: &OrgDefinition,
) -> Vec<(PluginAttachment, PluginConfig)> {
    let config = node.config();
    state
        .on_in(org)
        .filter(|one| super::names_unit(definition, &one.unit))
        .filter_map(|one| Some((one.clone(), config.plugin(&one.plugin)?.clone())))
        .collect()
}

fn panel(
    node: &Node,
    attachment: &PluginAttachment,
    plugin: &PluginConfig,
    is_own: bool,
    language: Language,
) -> Panel {
    let read = reading(node, &AttachmentOf::of(attachment));
    let every = Duration::seconds(i64::from(attachment.every_seconds));
    let (state, reason) = panel_state(&read, every, node.now());
    let answer = matches!(state, PanelState::Ok | PanelState::Stale)
        .then(|| read.kept.as_ref())
        .flatten();
    let rules = node
        .plugin_descriptions()
        .of(plugin)
        .map(|described| described.rules)
        .unwrap_or_default();
    let (label, reads) = super::words_of(node, plugin);
    Panel {
        plugin: attachment.plugin.clone(),
        label,
        reads,
        unit: attachment.unit.clone(),
        every_seconds: attachment.every_seconds,
        state,
        reason,
        read_at: answer.map(|kept| kept.read_at.clone()),
        parts: answer.map(|kept| kept.answer.parts_for(language).to_vec()),
        rules: rules
            .iter()
            .map(|rule| panel_rule(rule, attachment, answer.map(|kept| &kept.answer)))
            .collect(),
        on_broken: is_own.then(|| attachment.on_broken.clone()),
        limits: is_own.then(|| attachment.limits.clone()),
        settings: (is_own && !plugin.has_keys()).then(|| attachment.settings.clone()),
    }
}

/// Where a panel stands. A read whose settings the plugin no longer takes is `unreadable` until the owner attaches it
/// again, kept answer or not; another failure leaves a kept answer `stale`, and with none says why. A kept answer
/// older than three intervals is `stale`; before any read has ended the panel is `waiting`.
fn panel_state(
    read: &Reading,
    every: Duration,
    now: OffsetDateTime,
) -> (PanelState, Option<UnreadableReason>) {
    let failure = read.last.and_then(|last| last.failure);
    let read_at = read
        .kept
        .as_ref()
        .and_then(|kept| clock::parse(kept.read_at.as_str()));
    match (failure, read_at) {
        (Some(UnreadableReason::SettingsChanged), _) => (
            PanelState::Unreadable,
            Some(UnreadableReason::SettingsChanged),
        ),
        (Some(reason), None) => (PanelState::Unreadable, Some(reason)),
        (Some(_), Some(_)) => (PanelState::Stale, None),
        (None, None) => (PanelState::Waiting, None),
        (None, Some(read_at)) if now - read_at > every * STALE_AFTER_INTERVALS => {
            (PanelState::Stale, None)
        }
        (None, Some(_)) => (PanelState::Ok, None),
    }
}

/// Why `attachment` has no number of `output` to give.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gap {
    /// It cannot give it now: its panel would be `unreadable` or `stale`, or the answer it shows names the output as
    /// not read.
    Unread,
    /// The answer it shows says why there is nothing to give.
    Uncounted(Uncounted),
}

/// The gap of `output` in what `attachment` shows now. Before its first read has ended nothing is said.
pub(super) fn gap(node: &Node, attachment: &PluginAttachment, output: &Id) -> Option<Gap> {
    let read = reading(node, &AttachmentOf::of(attachment));
    let every = Duration::seconds(i64::from(attachment.every_seconds));
    match panel_state(&read, every, node.now()).0 {
        PanelState::Waiting => None,
        PanelState::Unreadable | PanelState::Stale => Some(Gap::Unread),
        PanelState::Ok => read.kept.and_then(|kept| gap_in(&kept.answer, output)),
    }
}

/// What `answer` says of `output`: a read that failed for it comes before a reason there is nothing to count.
fn gap_in(answer: &ReadAnswer, output: &Id) -> Option<Gap> {
    let said = [
        (&answer.unread, Gap::Unread),
        (
            &answer.no_team_or_repository,
            Gap::Uncounted(Uncounted::NoTeamOrRepository),
        ),
        (
            &answer.shared_repository,
            Gap::Uncounted(Uncounted::SharedRepository),
        ),
        (
            &answer.nothing_to_count,
            Gap::Uncounted(Uncounted::NothingToCount),
        ),
        (
            &answer.counted_elsewhere,
            Gap::Uncounted(Uncounted::CountedElsewhere),
        ),
    ];
    let found = said.into_iter().find(|(listed, _)| listed.contains(output));
    found.map(|(_, gap)| gap)
}

/// A rule with the owner's limit (else its default), evaluated against `answer`, and the measure where the plugin gave
/// one.
fn panel_rule(
    rule: &RuleSpec,
    attachment: &PluginAttachment,
    answer: Option<&ReadAnswer>,
) -> PanelRule {
    let limit = limit_of(attachment, &rule.id).or(rule.default.as_ref());
    let state = rule_state(rule, attachment, answer);
    // A rule is `unknown` exactly when there is no such measure, so it never carries one.
    let measure = answer.and_then(|answer| answer.measure(&rule.measure));
    // Only a broken rule names items, and only those of the measure it is broken by.
    let beyond = (state == RuleState::Broken)
        .then(|| beyond(rule, limit, answer))
        .flatten();
    PanelRule {
        rule: rule.id.clone(),
        label: rule.label.clone(),
        kind: rule.kind,
        unit: rule.unit,
        state,
        measure: measure.cloned(),
        limit: limit.cloned(),
        beyond,
    }
}

/// The state of `rule` with the owner's limit in `attachment` (else its default) against `answer`: what a panel shows, and
/// what the record of broken rules is told after a read.
pub(super) fn rule_state(
    rule: &RuleSpec,
    attachment: &PluginAttachment,
    answer: Option<&ReadAnswer>,
) -> RuleState {
    evaluate(rule, limit_of(attachment, &rule.id), answer)
}

/// The owner's limit of `rule` in `attachment`, if any.
fn limit_of<'a>(attachment: &'a PluginAttachment, rule: &Id) -> Option<&'a TargetValue> {
    attachment
        .limits
        .iter()
        .find(|one| &one.rule == rule)
        .map(|one| &one.limit)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::{KeptAnswer, LastRead};
    use agency_proto::Timestamp;

    fn at(seconds: i64) -> OffsetDateTime {
        OffsetDateTime::UNIX_EPOCH + Duration::seconds(seconds)
    }

    fn kept_at(seconds: i64) -> Option<KeptAnswer> {
        Some(KeptAnswer {
            read_at: Timestamp::parse(&clock::format(at(seconds))).unwrap(),
            answer: ReadAnswer {
                parts: vec![],
                translations: None,
                measures: vec![],
                numbers: vec![],
                unread: vec![],
                nothing_to_count: vec![],
                counted_elsewhere: vec![],
                no_team_or_repository: vec![],
                shared_repository: vec![],
            },
        })
    }

    fn failed(reason: UnreadableReason) -> Option<LastRead> {
        Some(LastRead {
            ended: at(0),
            failure: Some(reason),
        })
    }

    fn state(
        kept: Option<KeptAnswer>,
        last: Option<LastRead>,
        now: i64,
    ) -> (PanelState, Option<UnreadableReason>) {
        panel_state(&Reading { kept, last }, Duration::seconds(300), at(now))
    }

    #[test]
    fn a_rule_with_no_limit_of_the_owners_takes_its_default() {
        let value = |raw: &str| TargetValue::parse(raw).unwrap();
        let rule = RuleSpec {
            id: Id::parse("open").unwrap(),
            label: "Open".into(),
            kind: agency_proto::plugin::RuleKind::AtMost,
            measure: Id::parse("open").unwrap(),
            unit: agency_proto::plugin::RuleUnit::Count,
            default: Some(value("5")),
        };
        let attachment = PluginAttachment {
            org: Id::parse("acme").unwrap(),
            unit: Id::parse("app").unwrap(),
            plugin: Id::parse("deps").unwrap(),
            settings: Default::default(),
            limits: vec![],
            on_broken: vec![],
            every_seconds: 300,
        };
        let answer = ReadAnswer {
            parts: vec![],
            translations: None,
            measures: vec![agency_proto::plugin::Measure::new(
                Id::parse("open").unwrap(),
                value("7"),
            )],
            numbers: vec![],
            unread: vec![],
            nothing_to_count: vec![],
            counted_elsewhere: vec![],
            no_team_or_repository: vec![],
            shared_repository: vec![],
        };
        let shown = panel_rule(&rule, &attachment, Some(&answer));
        assert_eq!(
            (shown.state, shown.limit),
            (RuleState::Broken, Some(value("5")))
        );
    }

    #[test]
    fn only_a_broken_rule_names_the_items_beyond_its_limit() {
        use agency_proto::plugin::{Measure, MeasureItem, RuleKind, RuleUnit};
        let value = |raw: &str| TargetValue::parse(raw).unwrap();
        let rule = RuleSpec {
            id: Id::parse("open").unwrap(),
            label: "Open".into(),
            kind: RuleKind::AtMost,
            measure: Id::parse("open").unwrap(),
            unit: RuleUnit::Count,
            default: Some(value("5")),
        };
        let attachment = PluginAttachment {
            org: Id::parse("acme").unwrap(),
            unit: Id::parse("app").unwrap(),
            plugin: Id::parse("deps").unwrap(),
            settings: Default::default(),
            limits: vec![],
            on_broken: vec![],
            every_seconds: 300,
        };
        let answer = |whole: &str| ReadAnswer {
            parts: vec![],
            translations: None,
            measures: vec![
                Measure::new(Id::parse("open").unwrap(), value(whole)).with_items(vec![
                    MeasureItem::new("repo-a", value("9")),
                    MeasureItem::new("repo-b", value("1")),
                ]),
            ],
            numbers: vec![],
            unread: vec![],
            nothing_to_count: vec![],
            counted_elsewhere: vec![],
            no_team_or_repository: vec![],
            shared_repository: vec![],
        };
        let broken = panel_rule(&rule, &attachment, Some(&answer("7")));
        assert_eq!(broken.state, RuleState::Broken);
        let named = broken.beyond.expect("a broken rule names its items");
        assert_eq!((named.count, named.items), (1, vec!["repo-a".to_owned()]));
        let kept = panel_rule(&rule, &attachment, Some(&answer("3")));
        assert_eq!(kept.state, RuleState::Ok);
        assert_eq!(
            kept.beyond, None,
            "an item beyond the limit under a measure that keeps it"
        );
        assert_eq!(panel_rule(&rule, &attachment, None).beyond, None);
    }

    #[test]
    fn a_panel_waits_shows_ok_goes_stale_after_three_intervals_and_says_why_it_cannot_be_read() {
        use PanelState::*;
        use UnreadableReason::*;
        assert_eq!(state(None, None, 0), (Waiting, None));
        assert_eq!(state(kept_at(0), None, 900), (Ok, None));
        assert_eq!(state(kept_at(0), None, 901), (Stale, None));
        assert_eq!(
            state(None, failed(TimedOut), 0),
            (Unreadable, Some(TimedOut))
        );
        assert_eq!(state(kept_at(0), failed(BadAnswer), 0), (Stale, None));
        assert_eq!(
            state(kept_at(0), failed(SettingsChanged), 0),
            (Unreadable, Some(SettingsChanged))
        );
    }
}
