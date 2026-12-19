import Foundation
import Testing

/// What is touched on the unit's タスク tab is at least 44 points high (agency#4689), and the switch between its tasks and its projects is underline tabs, as the switches between views of
/// one page are. The views are SwiftUI, which no test here compiles, so the source is read, as `UnitTreeGuardTests` does.
@Suite("The unit's tasks tab has targets of 44 points and switches by underline tabs")
struct UnitTasksTargetGuardTests {
    private static func code(_ file: String) throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let text = try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/\(file)"), encoding: .utf8)
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("OrgUnits/UnitTasksTab.swift", "UnderlineTabs( items: [Shown.tasks, .projects],", "the switch between tasks and projects is underline tabs, like the unit's own tabs"),
        ("OrgUnits/UnitTasksTab.swift", "label: Ja.UnitTasks.switchLabel, selection: $shown", "the switch is named for VoiceOver and chooses what the tab shows"),
        ("OrgUnits/UnitTasksTab.swift", "Text(\"\\(title) \\(current.1)\").lineLimit(1) Image(systemName: \"chevron.down\").font(.caption2.weight(.semibold)).accessibilityHidden(true) } .font(.subheadline).frame(minHeight: Theme.minTarget).contentShape(Rectangle())", "a filter menu is a target of 44 points"),
        ("OrgUnits/UnitTasksTab.swift", "Button(Ja.UnitTasks.Filters.remove) { filters = .none } .font(.subheadline).buttonStyle(.plain).foregroundStyle(Color.accentColor).frame(minHeight: Theme.minTarget).contentShape(Rectangle())", "the button that takes the narrowings off is a target of 44 points"),
        ("OrgUnits/UnitTasksTab.swift", "Button(Ja.UnitTasks.NoMatch.remove) { self.filters = .none } .font(.subheadline).buttonStyle(.plain).foregroundStyle(Color.accentColor).frame(minHeight: Theme.minTarget).contentShape(Rectangle())", "the button of an empty narrowing is a target of 44 points"),
        ("UnderlineTabs.swift", "minHeight: Theme.minTarget)", "a tab is a target of 44 points"),
    ]

    @Test("each of them is in the source")
    func inTheSource() throws {
        var missing: [String] = []
        for item in Self.required where !(try Self.code(item.file)).contains(item.code) { missing.append("\(item.file): \(item.why)") }
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }

    @Test("the tab draws no pill for the switch between its tasks and its projects")
    func noPill() throws {
        let code = try Self.code("OrgUnits/UnitTasksTab.swift")
        let switcher = try #require(code.range(of: "private func switcher(")?.lowerBound)
        let afterSwitcher = String(code[switcher...].prefix(400))
        #expect(!afterSwitcher.contains("ChoiceStyle"), "the switch is not a pill")
    }
}
