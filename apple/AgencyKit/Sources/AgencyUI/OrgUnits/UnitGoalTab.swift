#if canImport(SwiftUI)
import AgencyAPI
import AgencyModel
import SwiftUI

/// The 目標 tab of a unit's page (`web/src/units/tabs/goal`): the unit's targets for each KPI, the nearest one of a unit above as a reference, and for the owner the course of
/// the KPI's numbers beside them. A target is in the signed definition, so every reader sees it; the numbers are the owner's, and for anyone else that part is not drawn and not
/// explained. The numbers are business data: they are kept in memory only, and a plain cover goes over them whenever the iPhone app is not in front.
struct UnitGoalTab: View {
    let content: UnitGoals.Body
    let course: UnitGoals.Course
    let store: OutcomesStore?
    let org: String
    /// The owner's plugins of the unit, whose rules it keeps; `nil` draws none.
    let plugins: PluginsScope?
    private let unit: String
    private let tree: UnitTree
    private let labels: [String: String]

    init(chart: OrgChartAnswer, unit: String, course: UnitGoals.Course, store: OutcomesStore?, org: String, plugins: PluginsScope? = nil) {
        self.plugins = plugins
        content = UnitGoals.body(of: unit, in: chart)
        self.course = course
        self.store = store
        self.org = org
        self.unit = unit
        tree = UnitTree(units: chart.units)
        labels = Dictionary(chart.units.map { ($0.id, $0.label) }, uniquingKeysWith: { first, _ in first })
    }

    /// The rules the unit's plugins keep, once they are read; none are drawn before that, or where the node serves none.
    private func pluginRules() -> [PanelRules.RuleToKeep] {
        guard let plugins, let rules = plugins.store.rules(of: unit, in: org) else { return [] }
        return rules
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: Theme.spacing) {
                VStack(alignment: .leading, spacing: 4) {
                    Text(Ja.UnitGoal.title).font(.headline)
                    Text(Ja.UnitGoal.scope).font(.subheadline).foregroundStyle(.secondary).wrapping()
                }
                let rules = pluginRules()
                switch content {
                case .empty: if rules.isEmpty { GoalEmpty() }
                case .goals(let goals):
                    if course == .failed { Text(Ja.UnitGoal.numbersUnread).font(.subheadline).foregroundStyle(.secondary).wrapping() }
                    ForEach(goals) { GoalCard(goal: $0, course: course, store: store, org: org) }
                    if content.hasAbove { Text(Ja.UnitGoal.aboutAbove).font(.footnote).foregroundStyle(.secondary).wrapping() }
                }
                if let plugins, !rules.isEmpty { PluginRulesSection(rules: rules, hasTargets: content != .empty, label: plugins.label) }
                if let store { UnitReadingsSection(content: store.unitReadings(of: org, unit: unit, tree: tree, labels: labels)) }
            }
            .padding(.horizontal, Theme.gutter)
            .padding(.vertical, Theme.spacing)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .polling { if let store, await store.goalCourse(of: org) != .none { await store.refresh() } }
        .polling { if let plugins { await plugins.store.refresh(org: plugins.org, unit: plugins.unit) } }
    }
}

/// No target at this unit or above it: what a target is and what puts one here.
private struct GoalEmpty: View {
    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Image(systemName: "target").font(.largeTitle).foregroundStyle(.secondary).accessibilityHidden(true)
            Text(Ja.UnitGoal.emptyTitle).font(.headline).wrapping()
            Text(Ja.UnitGoal.emptyText).font(.subheadline).foregroundStyle(.secondary).wrapping()
        }
        .padding(.vertical, 8)
    }
}

/// A KPI of the unit: its target, the one of the unit above, and the course of its numbers. For the owner, whose numbers these are, the head also opens the numbers entered and
/// the sheet that enters one (`GoalNumbersHead`, `GoalNumberHistory`); for anyone else neither is there.
private struct GoalCard: View {
    let goal: UnitGoals.Goal
    let course: UnitGoals.Course
    let store: OutcomesStore?
    let org: String

    var body: some View {
        let numbers = store?.goalNumbers(of: goal.id, in: org)
        VStack(alignment: .leading, spacing: 6) {
            if let store, let numbers {
                GoalNumbersHead(label: goal.label, numbers: numbers, org: org, store: store)
            } else {
                Text(goal.label).font(.subheadline.weight(.semibold)).wrapping()
            }
            Text(goal.target ?? Ja.UnitGoal.noTarget).font(goal.target == nil ? .subheadline : .title3.weight(.semibold)).foregroundStyle(goal.target == nil ? .secondary : .primary).wrapping()
            if let above = goal.above { Text(above).font(.footnote).foregroundStyle(.secondary).wrapping() }
            courseView
            if let store, let numbers, let history = numbers.history { GoalNumberHistory(state: history, org: org, kpi: numbers.kpi.id, store: store) }
        }
        .card()
        .accessibilityElement(children: .combine)
    }

    @ViewBuilder
    private var courseView: some View {
        switch course {
        case .loading:
            VStack(alignment: .leading, spacing: 6) {
                Text("00,000").font(.title.weight(.bold))
                Color.secondary.opacity(0.2).frame(height: 44)
            }
            .redacted(reason: .placeholder)
            .accessibilityHidden(true)
        case .none, .failed: EmptyView()
        case .ready(let rows):
            if let row = rows[goal.id] {
                VStack(alignment: .leading, spacing: 4) {
                    Text(Ja.UnitGoal.wholeOrg).font(.caption).foregroundStyle(.secondary)
                    KpiCourse(row: row)
                }
                .coveredWhenInactive()
            }
        }
    }
}
#endif
