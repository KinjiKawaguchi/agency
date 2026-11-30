import Foundation
import Testing

/// The tickets page is drawn from an org's content that the store worked out when it was read, a group of more than `foldAbove` lines is folded to its
/// count, and the rows of a group are drawn lazily. The rules are tested in `AgencyModel` and by the renderings; these are the lines that connect them to
/// the page, which no test compiles on its own: a line that goes back to working the content out in the page's body, or to a plain stack, leaves a page
/// that builds every ticket of a team with thousands when it opens, and nothing else fails.
@Suite("The tickets page draws long lists as they should be drawn")
struct TicketsPageGuardTests {
    private static let page = "AgencyKit/Sources/AgencyUI/Tickets/TicketsPage.swift"

    private static func read() throws -> String {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return TicketsScreenGuardTests.code(try String(contentsOf: url.appendingPathComponent(page), encoding: .utf8))
    }

    /// What the page has to say, each with why.
    static let required: [(code: String, why: String)] = [
        ("OrgTicketsView(content: store.content(of: org),", "the content is the store's, worked out when the orgs were read"),
        ("if section.isFolded { DisclosureGroup(section.foldedTitle, isExpanded: isOpen(section.group, in: $openLooseGroups)) { looseLines(section.openLines) }", "more than a hundred open tickets of a group are folded to their count"),
        ("else if !section.openLines.isEmpty { looseLines(section.openLines) }", "fewer are drawn as they are"),
        ("if !section.doneLines.isEmpty { DisclosureGroup(section.doneTitle, isExpanded: isOpen(section.group, in: $openDoneGroups)) { looseLines(section.doneLines) }", "the done tickets of a group are apart, folded to their count"),
        ("if section.isFolded { DisclosureGroup(section.foldedTitle, isExpanded: isOpen(section.group, in: $openEpicGroups)) { LazyVStack(alignment: .leading, spacing: Theme.spacing) { ForEach(section.lines) { EpicView(epic: $0, store: store) } } }", "a long group of epics is folded to its count, and its rows are built as they come on screen"),
        ("fileprivate func looseLines(_ lines: [TicketLine]) -> some View { LazyVStack(alignment: .leading, spacing: 8) { ForEach(lines) { TicketView(ticket: $0, store: store) } } .card() }", "the rows are built as they come on screen"),
    ]

    /// What the page must not say: the content worked out in its body, at every redraw.
    static let forbidden = ["TicketsScreenContent("]

    static func problems(in code: String) -> [String] {
        required.filter { !code.contains($0.code) }.map { "missing: \($0.code) (\($0.why))" }
            + forbidden.filter { code.contains($0) }.map { "must not say: \($0)" }
    }

    @Test("the page has every line, and does not work the content out itself")
    func wired() throws {
        let problems = Self.problems(in: try Self.read())
        #expect(problems.isEmpty, Comment(rawValue: problems.joined(separator: "\n")))
    }

    @Test("the scan sees a missing line and a forbidden one, and not a comment")
    func scanSees() {
        let complete = Self.required.map(\.code).joined(separator: " ")
        #expect(Self.problems(in: complete).isEmpty)
        let lazy = Self.required.filter { $0.code.contains("LazyVStack(") }.count
        #expect(lazy == 2 && Self.problems(in: complete.replacingOccurrences(of: "LazyVStack(", with: "VStack(")).count == lazy, "each of the two lazy stacks is a line")
        #expect(Self.problems(in: complete + " TicketsScreenContent(org)").count == 1)
        #expect(Self.problems(in: TicketsScreenGuardTests.code("// \(complete)")).count == Self.required.count)
    }
}
