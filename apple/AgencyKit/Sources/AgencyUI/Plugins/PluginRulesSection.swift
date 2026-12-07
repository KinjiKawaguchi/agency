#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The rules a unit's plugins keep, on its 目標 tab (the web's `RulesToKeep`): one row for each, in the node's order, apart from the targets of its KPIs; a unit with no KPI target says
/// that its rules are what it keeps to. The state of a rule is the node's: a rule it says is `ok` is kept, and one it could not read is never drawn as kept. A figure is drawn only
/// where the node gave it. They are the owner's and held in memory only.
struct PluginRulesSection: View {
    let rules: [PanelRules.RuleToKeep]
    /// The unit also has targets for its KPIs.
    let hasTargets: Bool
    /// The name of a unit of the org.
    let label: (String) -> String

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text(Ja.Plugins.rulesTitle).font(.headline)
            if !hasTargets { Text(Ja.Plugins.rulesScope).font(.subheadline).foregroundStyle(.secondary).wrapping() }
            ForEach(Array(rules.enumerated()), id: \.offset) { _, rule in PluginRuleRow(rule: rule, attachedTo: label(rule.attachedTo)) }
        }
        .coveredWhenInactive()
    }
}

/// One rule: its name, under it the plugin, where it is attached when that is above this unit, and the figures the node gave, and at the right where it stands. A rule that is broken
/// has a thin amber rule at its left.
struct PluginRuleRow: View {
    let rule: PanelRules.RuleToKeep
    let attachedTo: String

    var body: some View {
        HStack(alignment: .top, spacing: 8) {
            if rule.standing == .broken { Theme.warning.frame(width: Theme.ruleWidth).accessibilityHidden(true) }
            VStack(alignment: .leading, spacing: 2) {
                Text(rule.rule.label).font(.subheadline.weight(.semibold)).wrapping()
                Text(meta).font(.footnote).foregroundStyle(.secondary).wrapping()
            }
            Spacer(minLength: 8)
            Text(PanelRules.word(for: rule.standing)).font(.footnote.weight(rule.standing == .broken ? .bold : .regular))
                .foregroundStyle(rule.standing == .broken ? Theme.warning : .secondary)
        }
        .card()
        .accessibilityElement(children: .combine)
    }

    /// The pieces under the name, joined by a dot: the plugin, where it is attached when that is a unit above, and the figures.
    private var meta: String {
        ([rule.pluginLabel] + (rule.isReference ? [Ja.Plugins.from(attachedTo)] : []) + PanelRules.figures(of: rule.rule)).joined(separator: " · ")
    }
}
#endif
