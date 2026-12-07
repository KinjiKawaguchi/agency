import Foundation
import Testing

/// The rules of the owner's numbers on the goal tab are tested in `AgencyModel`; the lines that put them on the screen are read here, because a card that does not draw them fails no other
/// test: a head with no way to open the history or to enter a number, or a viewer who is offered them, would pass every rule.
@Suite("The goal tab offers the owner the numbers of a KPI")
struct GoalNumbersWiringGuardTests {
    /// Lines that have to be in a file, each with why.
    static let required: [(file: String, code: String, why: String)] = [
        ("UnitGoalTab.swift", "let numbers = store?.goalNumbers(of: goal.id, in: org)", "what is offered for a KPI is what the owner's numbers have for it, so a viewer is offered nothing"),
        ("UnitGoalTab.swift", "if let store, let numbers { GoalNumbersHead(label: goal.label, numbers: numbers, org: org, store: store)", "the owner's card has the head that opens the history and enters a number"),
        ("UnitGoalTab.swift", "if let store, let numbers, let history = numbers.history { GoalNumberHistory(state: history, org: org, kpi: numbers.kpi.id, store: store) }", "the history is drawn under the card while it is open"),
        ("GoalKpiNumbers.swift", "Task { await store.showHistory(org: org, kpi: numbers.kpi) }", "opening the history reads it"),
        ("GoalKpiNumbers.swift", "store.hideHistory(org: org, kpi: numbers.kpi.id)", "closing the history lets it go"),
        ("GoalKpiNumbers.swift", "await store.enter(org: org, kpi: numbers.kpi, form: form)", "the sheet enters the number through the store, which checks it and asks the node once"),
        ("GoalKpiNumbers.swift", "EnterNumberSheet(label: label, unit: numbers.kpi.unit, today: numbers.today)", "the sheet starts at the node's today and says in which unit to write"),
        ("GoalKpiNumbers.swift", ".coveredWhenInactive()", "the numbers entered are covered whenever the iPhone app is not in front"),
        ("EnterNumberSheet.swift", ".coveredWhenInactive()", "the sheet is covered whenever the iPhone app is not in front"),
        ("EnterNumberSheet.swift", "let outcome = await onSave(form)", "a save says what came of it"),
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

    @Test("every line that offers the owner the history and the entering of a number is in the goal tab")
    func wired() throws {
        let missing = Self.missing(in: try Self.sources())
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }

    @Test("the scan sees a file that misses a line, however it is wrapped, and not a line in a comment")
    func scanSees() {
        var whole: [String: String] = [:]
        for one in Self.required { whole[one.file, default: ""] += one.code + "\n" }
        #expect(Self.missing(in: whole).isEmpty)
        whole["UnitGoalTab.swift"] = whole["UnitGoalTab.swift"]?.replacingOccurrences(of: "GoalNumbersHead(", with: "Text(")
        #expect(Self.missing(in: whole).count == 1)
        #expect(Self.missing(in: ["UnitGoalTab.swift": "// let numbers = store?.goalNumbers(of: goal.id, in: org)"]).count == Self.required.count, "a comment is not the line")
    }
}
