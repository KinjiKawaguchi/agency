import Foundation
import Testing

/// The unit page decides its tabs once (the web's `UnitPage`, #1604) and draws nothing the node has not given. The view is SwiftUI, which no test here compiles, so the source is
/// read, as `FlatThemeGuardTests` does.
@Suite("The unit page has the web's rules")
struct UnitPageGuardTests {
    private static func code() throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: url.appendingPathComponent("AgencyKit/Sources/AgencyUI/OrgUnits/UnitPageView.swift"), encoding: .utf8))
    }

    static let required: [(code: String, why: String)] = [
        ("let row = UnitTabRow(access: access, hasWaitedOut: hasWaitedOut)", "which tabs there are is decided once, by what each needs"),
        ("try? await Task.sleep(for: UnitTabRow.patience) hasWaitedOut = true", "a slow answer holds the row only for a while"),
        ("if row.isReady {", "the row is not drawn while an answer is awaited"),
        ("row.shown(requested: requested)", "a tab asked for that is not there opens the first one that is"),
        ("if let drawn = row.drawn(requested: requested) { frame(drawn)", "the shown tab's content comes with its own answer, not with the whole row"),
        ("items: row.tabs, title: \\.title, label: Ja.OrgUnits.Page.tabsLabel(unit.label),", "the tabs are only the ones the viewer has, and the group is named"),
        ("Text(Ja.OrgUnits.Page.notFoundTitle)", "a unit the chart does not have is said, not drawn empty"),
    ]

    @Test("every line that decides and draws the page's tabs is there")
    func linesAreThere() throws {
        let code = try Self.code()
        let flat = code.split(whereSeparator: \.isWhitespace).joined(separator: " ")
        let missing = Self.required.filter { !flat.contains($0.code) }.map(\.why)
        #expect(missing.isEmpty, Comment(rawValue: missing.joined(separator: "\n")))
    }
}
