import Foundation
import Testing

/// The chart is one recursive view: a tap on a node roots it there, the way back is a breadcrumb, and the screens a team is reached from are links on its heading. The
/// rules are tested in `AgencyModel`; the lines that connect them to a tap are in SwiftUI and app files that no test here compiles. A line that is
/// missing leaves a node that does nothing when tapped, or a team whose pages cannot be reached, and nothing else fails, so the source is read here, as
/// `TicketsScreenGuardTests` does.
@Suite("The app wires the chart's focus")
struct ChartFocusGuardTests {
    private static func rootURL(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static func read(_ path: String) throws -> String {
        TicketsScreenGuardTests.code(try String(contentsOf: rootURL().appendingPathComponent(path), encoding: .utf8))
    }

    static let required: [(file: String, code: String, why: String)] = [
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "onGo: { store.go(to: $0) }", "a tap on a node roots the chart there"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "onOpenCrumb: { store.open($0) }", "a step of the breadcrumb is a way back up"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "crumbs: store.crumbs, isFocusMissing: store.isFocusMissing", "the screen is given where the viewer is, and whether the node is the org's"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "if !crumbs.isEmpty { ChartCrumbsView(crumbs: crumbs, onOpen: onOpenCrumb) }", "the breadcrumb is drawn"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "ChartNoSuchFocusView { selected.map { onGo?(ChartTarget(org: $0)) } }", "a node the org does not have is said, with the way back to the org"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "OrgChartRowView(row: row, screenLinks: screenLinks, onGo: onGo)", "a row of the definition's chart roots the chart at its node, and the focused team's box has its pages"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "onFocus: onGo.flatMap { go in selected.map { org in { go(ChartTarget(org: org, focus: .unit($0))) } } }", "a unit of the chart of people roots the chart at it"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift", "screenLinks: screenLinks,", "the chart of people is given the pages of the focused team"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/PeopleChartView.swift", "Button { onFocus(area.unit.id) } label: { content }", "the name and the text of a unit root the chart at it"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/PeopleChartView.swift", "Button { onToggleFold?(area.unit.id) } label: { chevron.contentShape(Rectangle()) }", "the chevron alone folds the unit"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/PeopleChartView.swift", "if text.isTeam, let screenLinks { ChartScreenLinksView(links: screenLinks)", "the links to the screens are on the heading of the team the chart is rooted at"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/ChartFocusViews.swift", "Button(Ja.OrgChart.everything(Ja.Tabs.people), action: links.openPeople)", "the participants' link says it is all of them: the page is not scoped to the team"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/ChartFocusViews.swift", "Button(Ja.OrgChart.everything(Ja.Tabs.desk), action: links.openDesk)", "the desk link says it is the whole desk, which has no team filter"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/ChartFocusViews.swift", "Button(Ja.OrgChart.everything(Ja.Tabs.results), action: links.openResults)", "the results link says it is all the results, which are not scoped to the org"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/ChartFocusViews.swift", ".accessibilityLabel(Ja.OrgChart.screenLinks)", "the group is not called the team's pages"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartRowView.swift", "TeamBox(node: node, onOpen: go)", "a team's box in a list roots the chart at the team"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartRowView.swift", "TeamBox(node: node, onOpen: nil) if let screenLinks { ChartScreenLinksView(links: screenLinks) }", "the box of the focused team goes nowhere and has the links to the screens"),
        ("AgencyKit/Sources/AgencyUI/OrgChart/OrgChartRowView.swift", "return Tappable(action: go) { content }", "an org and a department of a list root the chart at themselves"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "ChartScreenLinks(openPeople: { page = .people }, openDesk: onOpenDesk, openResults: onOpenResults)", "the pages of a team: its participants and their work on the participants' page, its requests on the desk, its results on the results screen"),
        ("AgencyKit/Sources/AgencyUI/Organization/OrganizationScreen.swift", "OrgChartPage(store: orgChart, talk: talkEntry, screenLinks: screenLinks,", "the chart is given them"),
        ("Shared/Shell/ShellScreen.swift", "onOpenResults: { model.router.tab = .results }", "the results are the results tab"),
        ("Shared/Shell/ShellScreen.swift", "onOpenDesk: { model.router.tab = .desk }", "the requests are the desk"),
    ]

    static func missing(in files: [String: String]) -> [String] {
        required.filter { !(files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    @Test("every line that connects the chart's focus is in the app")
    func wired() throws {
        var files: [String: String] = [:]
        for path in Set(Self.required.map(\.file)) { files[path] = try Self.read(path) }
        #expect(Self.missing(in: files).isEmpty, Comment(rawValue: Self.missing(in: files).joined(separator: "\n")))
    }

    @Test("the scan sees a file that misses a line, and not a line in a comment")
    func scanSees() {
        let complete = Dictionary(grouping: Self.required, by: \.file).mapValues { $0.map(\.code).joined(separator: " ") }
        #expect(Self.missing(in: complete).isEmpty)
        var without = complete
        without["Shared/Shell/ShellScreen.swift"] = complete["Shared/Shell/ShellScreen.swift"]?.replacingOccurrences(of: "onOpenResults: { model.router.tab = .results }", with: "")
        #expect(Self.missing(in: without).count == 1)
        var commented = complete
        commented["AgencyKit/Sources/AgencyUI/OrgChart/OrgChartScreen.swift"] = TicketsScreenGuardTests.code("// onGo: { store.go(to: $0) }")
        #expect(Self.missing(in: commented).count >= 1)
    }
}
