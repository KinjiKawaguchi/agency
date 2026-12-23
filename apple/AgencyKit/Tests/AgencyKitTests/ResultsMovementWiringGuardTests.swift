import Foundation
import Testing

/// The rules of what a results KPI says of its movement are tested in `AgencyModel`; the lines that put them on the screen are read here, because a screen that does not draw them fails no
/// other test: a row that drew the number without the way that is better, or without its movement, would pass every rule.
@Suite("The results tab draws the movement of a KPI")
struct ResultsMovementWiringGuardTests {
    private static let file = "AgencyKit/Sources/AgencyUI/OrgUnits/UnitResultsTab.swift"

    /// Lines that have to be in the source, each with why.
    static let required: [(code: String, why: String)] = [
        ("if let betterWhen = row.betterWhen { Text(betterWhen)", "a KPI says which way is better when the node says"),
        ("KpiCourse(row: row, move: row.move)", "the results tab gives the course the movement of the row"),
        ("if let sourceUnread = row.sourceUnread { Text(sourceUnread)", "the course says that the plugin the number comes from cannot be read"),
        ("if let move { MoveLine(move: move) }", "the course draws the movement between the number and its trend"),
        ("Text(Ja.Outcomes.whole(word)).bold().foregroundStyle(move.tone == .better ? Color.green : Theme.danger)", "the word of better or worse is written whole and coloured as the tone says"),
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

    @Test("every line that draws the movement of a KPI is in the results tab")
    func wired() throws {
        let missing = Self.missing(in: try Self.source())
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }

    @Test("the scan sees a row that misses a line, however the file is wrapped, and not a line in a comment")
    func scanSees() {
        let whole = Self.required.map(\.code).joined(separator: "\n")
        #expect(Self.missing(in: whole).isEmpty)
        #expect(Self.missing(in: whole.replacingOccurrences(of: "KpiCourse(row: row, move: row.move)", with: "KpiCourse(row: row)")).count == 1)
        #expect(Self.missing(in: "// KpiCourse(row: row, move: row.move)").count == Self.required.count, "a comment is not the line")
    }
}
