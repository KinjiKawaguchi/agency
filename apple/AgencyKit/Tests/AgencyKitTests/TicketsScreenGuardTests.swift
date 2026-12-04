import Foundation
import Testing

/// The tickets page is in the organization tab only once the node lets the owner read it (`TicketsStore.isAvailable`), and the store is read
/// when the tab opens. Those rules are tested in `AgencyModel` (`OrganizationPage.pages`/`shown`); the lines that use them are in SwiftUI
/// files, which no test on Linux compiles. A tab that never reads the store never offers the page, and one that lists every page or switches on
/// the raw choice offers a page the node refused, so the source is read here, as `KeptDecisionsGuardTests` does.
@Suite("The organization tab offers the tickets page by the node's answer")
struct TicketsScreenGuardTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    /// The text without comment lines and with every run of whitespace as one space, so that wrapping never matters.
    static func code(_ text: String) -> String {
        text.split(separator: "\n", omittingEmptySubsequences: false)
            .filter { !$0.trimmingCharacters(in: .whitespaces).hasPrefix("//") }
            .joined(separator: " ")
            .replacingOccurrences(of: #"\s+"#, with: " ", options: .regularExpression)
    }

    /// What the organization screen has to say, each with why.
    static let required: [(code: String, why: String)] = [
        (".task { await tickets.refresh() await outcomes?.refresh() await talk?.store.refresh() }", "the stores are read when the tab opens; without it `isAvailable` never turns true and the page is never offered"),
        ("switch shownPage {", "the page drawn is the one on offer, never the raw choice"),
        ("UnderlineTabs( items: OrganizationPage.pages(isTicketsAvailable: tickets.isAvailable, hasUnits: orgChart.hasUnits), title: \\.title,", "the switch lists only the pages on offer"),
        ("OrganizationPage.shown(page, isTicketsAvailable: tickets.isAvailable, hasUnits: orgChart.hasUnits)", "the choice falls back to the chart when the tickets are not on offer"),
        ("case .tickets: TicketsPage(store: tickets", "the tickets page draws the store the tab reads"),
        ("case .units: UnitsPage(store: orgChart", "the tree of units draws the chart the org chart page reads, and is on offer only once that chart has come"),
    ]

    static func missing(in text: String) -> [String] {
        let code = Self.code(text)
        return required.filter { !code.contains($0.code) }.map { "\($0.code): \($0.why)" }
    }

    @Test("the organization screen reads the store, lists the pages on offer, and draws the one shown")
    func organizationScreen() throws {
        let text = try String(contentsOf: Self.root().appendingPathComponent("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift"), encoding: .utf8)
        #expect(Self.missing(in: text).isEmpty, Comment(rawValue: Self.missing(in: text).joined(separator: "\n")))
        #expect(!Self.code(text).contains("switch page {"), "the screen switches on the raw choice")
    }

    @Test("the app makes the store and gives it to the organization screen")
    func wired() throws {
        let session = try String(contentsOf: Self.root().appendingPathComponent("Shared/Native/NativeSession.swift"), encoding: .utf8)
        let shell = try String(contentsOf: Self.root().appendingPathComponent("Shared/Shell/ShellScreen.swift"), encoding: .utf8)
        #expect(Self.code(session).contains("tickets = TicketsStore(source: client"), "the store reads the home node's client")
        #expect(Self.code(shell).contains("tickets: session.tickets"))
    }

    @Test("the scan sees a screen that misses a line, one that has them all however it is wrapped, and not a line in a comment")
    func scanSees() {
        let whole = """
        UnderlineTabs(
            items: OrganizationPage.pages(isTicketsAvailable: tickets.isAvailable, hasUnits: orgChart.hasUnits), title: \\.title,
            selection: Binding(get: { shownPage }, set: { page = $0 })
        )
        switch shownPage {
        case .units:
            UnitsPage(store: orgChart, talk: t, onSignInAgain: s)
        case .tickets:
            TicketsPage(store: tickets, onSignInAgain: s)
        }
        .task {
            await tickets.refresh()
            await outcomes?.refresh()
            await talk?.store.refresh()
        }
        private var shownPage: OrganizationPage { OrganizationPage.shown(page, isTicketsAvailable: tickets.isAvailable, hasUnits: orgChart.hasUnits) }
        """
        #expect(Self.missing(in: whole).isEmpty)
        #expect(Self.missing(in: whole.replacingOccurrences(of: "await tickets.refresh()", with: "")).count == 1)
        #expect(Self.missing(in: "// .task { await tickets.refresh() await outcomes?.refresh() await talk?.store.refresh() }").count == Self.required.count, "a comment is not the line")
    }
}
