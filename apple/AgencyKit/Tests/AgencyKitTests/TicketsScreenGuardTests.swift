import Foundation
import Testing

/// The organization entry opens the tree of units, and holds the costs until a unit's page carries them. The stores that a unit's page reads (the tasks, the numbers, the talk) are
/// read when the entry opens, because whether the tasks tab and "Talk to" are offered is known only after the node has answered the owner. The lines that do it are in SwiftUI files,
/// which no test on Linux compiles, so the source is read here, as `KeptDecisionsGuardTests` does. The screens the entry once held are gone, and no line may lead to one.
@Suite("The organization entry opens the tree of units")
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
        (".task { await tickets.refresh() await outcomes?.refresh() await talk?.store.refresh() }", "the stores are read when the tab opens; without it the tasks tab and \"Talk to\" are never offered"),
        ("UnderlineTabs( items: OrganizationPage.allCases, title: \\.title,", "the switch lists the two pages the entry has"),
        ("case .units: UnitsPage(store: orgChart, tickets: tickets", "the tree of units draws the chart the entry reads and the tasks it reads"),
        ("case .costs: CostsPage(store: costs", "the costs are a page of the entry until a unit's page carries them"),
    ]

    /// What no line of the entry or of the shell may name: the screens that were removed from the organization entry.
    static let removed = [
        "OverviewScreen", "PeopleScreen", "ResultsScreen", "TicketsPage", "OrgChartScreen", "OrgChartPage", "EvaluationScreen", "OutcomesPage",
        "case .overview", "case .people", "case .results", "case .tickets", "case .orgChart",
    ]

    static func leftOver(in text: String) -> [String] {
        let code = Self.code(text)
        return removed.filter { code.contains($0) }
    }

    static func missing(in text: String) -> [String] {
        let code = Self.code(text)
        return required.filter { !code.contains($0.code) }.map { "\($0.code): \($0.why)" }
    }

    @Test("the organization screen reads the stores, lists its two pages, and draws the one chosen")
    func organizationScreen() throws {
        let text = try String(contentsOf: Self.root().appendingPathComponent("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift"), encoding: .utf8)
        #expect(Self.missing(in: text).isEmpty, Comment(rawValue: Self.missing(in: text).joined(separator: "\n")))
        #expect(Self.leftOver(in: text).isEmpty, Comment(rawValue: Self.leftOver(in: text).joined(separator: "\n")))
    }

    @Test("the shell, the router and the notifications lead to no screen that was removed from the organization entry")
    func noRemovedScreen() throws {
        for path in ["Shared/Shell/ShellScreen.swift", "AgencyKit/Sources/AgencyModel/Shell/ShellRouter.swift", "AgencyKit/Sources/AgencyModel/Notifications/NewsStore.swift"] {
            let text = try String(contentsOf: Self.root().appendingPathComponent(path), encoding: .utf8)
            #expect(Self.leftOver(in: text).isEmpty, Comment(rawValue: "\(path): \(Self.leftOver(in: text).joined(separator: ", "))"))
        }
    }

    @Test("the app makes the store and gives it to the organization screen")
    func wired() throws {
        let session = try String(contentsOf: Self.root().appendingPathComponent("Shared/Native/NativeSession.swift"), encoding: .utf8)
        let shell = try String(contentsOf: Self.root().appendingPathComponent("Shared/Shell/ShellScreen.swift"), encoding: .utf8)
        #expect(Self.code(session).contains("tickets = TicketsStore(source: client"), "the store reads the home node's client")
        #expect(Self.code(shell).contains("tickets: session.tickets"))
    }

    @Test("the scan sees a screen that misses a line, one that has them all however it is wrapped, a removed screen, and not a line in a comment")
    func scanSees() {
        let whole = """
        UnderlineTabs(
            items: OrganizationPage.allCases, title: \\.title,
            label: Ja.Tabs.organization, selection: Binding(get: { page }, set: { unitToOpen = nil; page = $0 })
        )
        switch page {
        case .units:
            UnitsPage(store: orgChart, tickets: tickets, outcomes: outcomes, talk: t, toOpen: $unitToOpen, onSignInAgain: s)
        case .costs:
            CostsPage(store: costs, onSignInAgain: s)
        }
        .task {
            await tickets.refresh()
            await outcomes?.refresh()
            await talk?.store.refresh()
        }
        """
        #expect(Self.missing(in: whole).isEmpty && Self.leftOver(in: whole).isEmpty)
        #expect(Self.missing(in: whole.replacingOccurrences(of: "await tickets.refresh()", with: "")).count == 1)
        #expect(Self.leftOver(in: whole + "\ncase .people: PeopleScreen(store: people)") == ["PeopleScreen", "case .people"])
        #expect(Self.missing(in: "// .task { await tickets.refresh() await outcomes?.refresh() await talk?.store.refresh() }").count == Self.required.count, "a comment is not the line")
        #expect(Self.leftOver(in: "// case .overview: OverviewScreen(store: overview)").isEmpty, "a comment is not a line")
    }
}
