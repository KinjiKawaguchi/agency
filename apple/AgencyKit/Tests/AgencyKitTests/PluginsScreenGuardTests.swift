import Foundation
import Testing

/// What a plugin read is business data of the owner's. These lines are what keeps it covered when the iPhone app is not in front, drawn only for what the node gave, and read again while
/// the screen is shown; each fails when its line is taken out.
@Suite("The plugin screens' guards")
struct PluginsScreenGuardTests {
    private static func code(_ file: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/Plugins/\(file)"), encoding: .utf8)
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    private static let required: [(file: String, code: String, why: String)] = [
        ("UnitPluginPanels.swift", ".coveredWhenInactive() .sheet(isPresented: $isAdding)", "the panels, which hold what a plugin read, are covered whenever the iPhone app is not in front"),
        ("UnitPluginPanels.swift", "case .hidden: EmptyView()", "a node that serves no plugins, or a reader who is not the owner, sees nothing and nothing is mentioned"),
        ("UnitPluginPanels.swift", "case .loading: SkeletonLines(lines: 3).card().accessibilityHidden(true)", "while the panels are read only bars stand, never a name or a figure"),
        ("UnitPluginPanels.swift", "if !isReference {", "a plugin attached to a unit above cannot be taken off from the unit below"),
        ("UnitPluginPanels.swift", "ForEach(Array(PanelRules.partsShown(of: panel).enumerated()), id: \\.offset)", "the parts drawn are the model's: only those of a current or stale answer"),
        ("UnitPluginPanels.swift", ".opacity(isStale(standing) ? 0.6 : 1)", "an answer that is old is drawn dimmed, never as current"),
        ("UnitPluginPanels.swift", ".disabled(isAttached)", "a plugin already attached to the unit or above it is not to be chosen"),
        ("UnitPluginPanels.swift", "case .list(let plugins): list(plugins.filter(\\.isOn))", "only plugins the node has on are offered"),
        ("PluginRulesSection.swift", ".coveredWhenInactive()", "the rules, which hold what a plugin read, are covered whenever the iPhone app is not in front"),
        ("PluginRulesSection.swift", "if rule.standing == .broken { Theme.warning.frame(width: Theme.ruleWidth)", "only a rule the node says is broken has the amber rule"),
        ("PluginRulesSection.swift", "if let figures = PanelRules.figures(of: rule.rule)", "a figure is drawn only where the node gave it"),
    ]

    @Test("every line that keeps a plugin read covered and drawn from the node's word is there")
    func linesAreThere() throws {
        var missing: [String] = []
        for item in Self.required where !(try Self.code(item.file)).contains(item.code) { missing.append("\(item.file): \(item.why)") }
        #expect(missing.isEmpty, Comment(rawValue: "taken out: \(missing)"))
    }
}
