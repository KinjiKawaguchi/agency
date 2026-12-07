import Foundation
import Testing

/// The rules of what the readings say are tested in `AgencyModel`; the lines that put them on the goal tab are read here, because a tab that does not draw them fails no other test: a section
/// that is never drawn, or one that draws a viewer a heading, would pass every rule.
@Suite("The goal tab draws the readings of the aims")
struct GoalReadingsWiringGuardTests {
    /// Lines that have to be in a file, each with why.
    static let required: [(file: String, code: String, why: String)] = [
        ("UnitGoalTab.swift", "if let store { UnitReadingsSection(content: store.unitReadings(of: org, unit: unit, tree: tree, labels: labels)) }", "the tab draws the readings of the unit's teams from the owner's numbers"),
        ("GoalReadings.swift", "case .hidden: EmptyView()", "a viewer the node refuses them to has no section: no heading, no bar, no sentence"),
        ("GoalReadings.swift", "case .teams(let teams): section { ForEach(teams) { GoalReadingTeam(team: $0) } }", "each team's readings are drawn under its own heading"),
        ("GoalReadings.swift", "case .none: section { Text(Ja.UnitGoal.readingsNone)", "a unit whose teams have no aim says so"),
        ("GoalReadings.swift", "case .unread: Text(Ja.UnitGoal.readingsUnread)", "readings that could not be read are said"),
        ("GoalReadings.swift", "case .loading: section { SkeletonCard(lines: 3) }", "the readings are a bar while they are awaited"),
        ("GoalReadings.swift", "if let movement = row.movement, let text = row.movementText { GoalReadingMove(movement: movement, text: text) }", "the movement of a reading is drawn with its words"),
        ("GoalReadings.swift", "if let overlap { Text(overlap)", "the works that cannot be told apart from a reading are named"),
        ("GoalReadings.swift", "if let note = row.note { Text(note)", "the line that says a reading is not a cause is drawn with it"),
        ("GoalReadings.swift", ".coveredWhenInactive()", "the readings are covered whenever the iPhone app is not in front"),
    ]

    static func missing(in sources: [String: String]) -> [String] {
        required.filter { !TicketsScreenGuardTests.code(sources[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    private static func sources() throws -> [String: String] {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        let directory = url.appendingPathComponent("AgencyKit/Sources/AgencyUI/OrgUnits")
        return Dictionary(uniqueKeysWithValues: try Set(required.map(\.file)).map { ($0, try String(contentsOf: directory.appendingPathComponent($0), encoding: .utf8)) })
    }

    @Test("every line that draws the readings is in the goal tab")
    func wired() throws {
        let missing = Self.missing(in: try Self.sources())
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }

    @Test("the scan sees a file that misses a line, however it is wrapped, and not a line in a comment")
    func scanSees() {
        var whole: [String: String] = [:]
        for one in Self.required { whole[one.file, default: ""] += one.code + "\n" }
        #expect(Self.missing(in: whole).isEmpty)
        whole["GoalReadings.swift"] = whole["GoalReadings.swift"]?.replacingOccurrences(of: "case .hidden: EmptyView()", with: "case .hidden: Text(\"\")")
        #expect(Self.missing(in: whole).count == 1)
        #expect(Self.missing(in: ["UnitGoalTab.swift": "// \(Self.required[0].code)"]).count == Self.required.count, "a comment is not the line")
    }
}
