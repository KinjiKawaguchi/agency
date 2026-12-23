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
        ("UnitPluginPanels.swift", "case .hidden, .loading: EmptyView()", "a node that serves no plugins, or a reader who is not the owner, sees nothing, and nothing is drawn while the panels are asked"),
        ("UnitPluginPanels.swift", "if !isReference {", "a plugin attached to a unit above cannot be taken off from the unit below"),
        ("UnitPluginPanels.swift", "case .parts(let parts): blocks(parts)", "the parts drawn are the model's"),
        ("UnitPluginPanels.swift", "ForEach(Array(parts.enumerated()), id: \\.offset) { _, part in PartBlock(part: part, author: panel.label", "each part the model gives is drawn"),
        ("UnitPluginPanels.swift", "if !panel.rules.isEmpty { Text(Ja.Plugins.rulesLine(panel.rules.map(\\.label)))", "the rules a panel keeps are one line under its head, drawn from their names"),
        ("UnitPluginPanels.swift", "case .waiting: SkeletonLines(lines: 3).accessibilityHidden(true)", "while the first read has not ended only bars stand, never a figure"),
        ("UnitPluginPanels.swift", "case .unread(let failure): Text(Ja.Plugins.unread(because: failure))", "a panel that cannot be read says the node's reason, and draws no figure"),
        ("UnitPluginPanels.swift", "case .stale(let readAt, let parts): staleNotice(readAt) blocks(parts)", "the last good answer is drawn only under the words that say when it was read"),
        ("UnitPluginPanels.swift", "Text(readAt.map { Ja.Plugins.stale(readAt: JaFormat.dateTime($0)) } ?? Ja.Plugins.staleUndated)", "the notice says when the answer was read, or that it is an earlier one"),
        ("UnitPluginPanels.swift", "let canAdd = !store.attachable.isEmpty", "the way to add a plugin is offered only where the node lists one that can be attached"),
        ("UnitPluginPanels.swift", "onSettings: PluginSettingsDraft(panel: panel, in: unit) == nil ? nil : { settingsOf = panel.plugin }", "the settings are offered only for a panel of the unit's own attachment that gave it back"),
        ("UnitPluginPanels.swift", "if let onSettings { Button(Ja.Plugins.settings, action: onSettings)", "the button of the settings is drawn only when they are offered, beside 外す, which a reference has neither of"),
        ("PluginSettingsSheet.swift", "Toggle(Ja.Plugins.markOption, isOn: $draft.marks)", "the mark of a broken rule is always the owner's to set"),
        ("PluginSettingsSheet.swift", "if draft.offersActions { Toggle(Ja.Plugins.notifyOption, isOn: $draft.notifies)", "notify and request are offered only where the node lists ruleActions, which refuses an attachment that names them otherwise"),
        ("PluginSettingsSheet.swift", "Toggle(Ja.Plugins.requestOption, isOn: $draft.requests).font(.subheadline).frame(minHeight: 44) Text(Ja.Plugins.requestNote)", "the request says beside it that the team's agents and the nodes that read the team see it, and what they see"),
        ("UnitPluginPanels.swift", "offersActions: store.offersRuleActions", "what the node lists decides what the sheet offers"),
        ("PluginSettingsSheet.swift", "failure = await store.save(org: org, unit: unit, plugin: plugin, draft: draft)", "a save sends the draft, which resends what the node gave back"),
        ("PluginSettingsSheet.swift", "ForEach($draft.rules) { $field in RuleLimitRow(field: $field) }", "a field of a limit is drawn for each rule the draft offers one for, and for no other"),
        ("PluginSettingsSheet.swift", ".disabled(isSaving || !draft.canSave)", "a save with a figure the node would refuse is not offered"),
        ("RuleLimitRow.swift", "if let problem = field.problem { Text(Ja.PluginLimits.problem(problem))", "a figure that is not taken says why under its field"),
        ("PluginSettingsSheet.swift", "ForEach($draft.settings) { $field in SettingFieldRow(field: $field) }", "a field is drawn for each setting the plugin describes that the draft offers one for, and for no other"),
        ("PluginSettingsSheet.swift", "if draft.settingsChanged { Text(Ja.PluginSettings.changed)", "a plugin that changed its settings says that the attachment cannot be read as it is"),
        ("SettingFieldRow.swift", "if let problem = field.problem { Text(Ja.PluginSettings.problem(problem))", "a value that is not taken says why under its field"),
        ("UnitPluginPanels.swift", ".disabled(isTaken || isSaving)", "a plugin already attached to the unit is not to be chosen"),
        ("PluginRulesSection.swift", "if let beyond { Text(PanelRules.beyondLine(beyond))", "the names that break a rule are drawn under it, from the node's names, only when the model says the rule is broken and named some"),
        ("PluginRulesSection.swift", "Text(Ja.Plugins.beyondCount(beyond.count)).font(.footnote.weight(.bold)).foregroundStyle(Theme.warning)", "the count the node gives stands at the right end in bold amber, in the place of the state's word"),
        ("PluginRulesSection.swift", "case .kept: Theme.good", "a rule that is kept says so in green"),
        ("PluginRulesSection.swift", "if !hasTargets { Text(Ja.Plugins.rulesScope)", "a unit with no KPI target says that its rules are what it keeps to"),
        ("PluginRulesSection.swift", ".coveredWhenInactive()", "the rules, which hold what a plugin read, are covered whenever the iPhone app is not in front"),
        ("PluginRulesSection.swift", "if rule.standing == .broken { Theme.warning.frame(width: Theme.ruleWidth)", "only a rule the node says is broken has the amber rule"),
        ("PluginRulesSection.swift", "+ PanelRules.figures(of: rule.rule)).joined(separator: \" · \")", "the figures under a rule are the node's, and only where it gave them"),
    ]

    @Test("every line that keeps a plugin read covered and drawn from the node's word is there")
    func linesAreThere() throws {
        var missing: [String] = []
        for item in Self.required where !(try Self.code(item.file)).contains(item.code) { missing.append("\(item.file): \(item.why)") }
        #expect(missing.isEmpty, Comment(rawValue: "taken out: \(missing)"))
    }

    @Test("a tone of the node is drawn on a text and on a cell, in the grid and in the stacked rows, warn bold and amber and good green")
    func tones() throws {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let source = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift"), encoding: .utf8)
        let code = TicketsScreenGuardTests.code(source).split(whereSeparator: \.isWhitespace).joined(separator: " ")
        for line in [
            "case .text(let title, let text, let tone):", ".toned(tone).wrapping()",
            ".toned(tone(row: at, column: 0)).wrapping()", ".toned(tone(row: at, column: index)).wrapping()",
            ".toned(tone(row: at, column: index)).fixedSize(horizontal: false, vertical: true)",
            "case .warn: bold().foregroundStyle(Theme.warning)", "case .good: foregroundStyle(Theme.good)",
        ] {
            #expect(code.contains(line), "ExplanationView lacks: \(line)")
        }
    }
}
