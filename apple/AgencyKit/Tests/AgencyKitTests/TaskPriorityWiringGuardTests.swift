import Foundation
import Testing

/// The rules of what the priority row says are tested in `AgencyModel`; the lines that put them on the screen are read here, because a row that does not draw them fails no other test: a menu
/// without the entry that clears a priority, or a row that never says the work is not handed out, would pass every rule.
@Suite("The priority row of a task draws the clear entry and the note")
struct TaskPriorityWiringGuardTests {
    private static let file = "AgencyKit/Sources/AgencyUI/OrgUnits/PriorityControl.swift"

    /// Lines that have to be in the source, each with why.
    static let required: [(code: String, why: String)] = [
        ("if let entry = TaskPriorityRow.clearEntry(of: task) {", "the menu offers the entry that clears a priority only where the model says it is offered"),
        ("Task { await store.setPriority(.clear, of: task, in: org) }", "the entry sends the decision that clears the priority"),
        ("if TaskPriorityRow.isNotHandedOut(task.ticket) {", "the row says that work is not handed out where the model says so"),
        ("Text(Ja.UnitTasks.Detail.notHandedOut)", "the note is the web's sentence"),
    ]

    static func missing(in text: String) -> [String] {
        let code = TicketsScreenGuardTests.code(text)
        return required.filter { !code.contains($0.code) }.map { "\($0.code) (\($0.why))" }
    }

    private static func source() throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return try String(contentsOf: url.appendingPathComponent(file), encoding: .utf8)
    }

    @Test("every line that draws the clear entry and the note is in the priority row")
    func wired() throws {
        let missing = Self.missing(in: try Self.source())
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }

    @Test("the scan sees a row that misses a line, however the file is wrapped, and not a line in a comment")
    func scanSees() {
        let whole = Self.required.map(\.code).joined(separator: "\n")
        #expect(Self.missing(in: whole).isEmpty)
        #expect(Self.missing(in: whole.replacingOccurrences(of: "Text(Ja.UnitTasks.Detail.notHandedOut)", with: "Text(\"\")")).count == 1)
        #expect(Self.missing(in: "// if let entry = TaskPriorityRow.clearEntry(of: task) {").count == Self.required.count, "a comment is not the line")
    }
}
