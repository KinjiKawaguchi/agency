#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// The chart of people and agents drawn at phone width from the node's own sample (`testdata/orgchart.sample.json`): units as nested areas,
/// folded or open, nodes with their marks, and the lines of "reports to". The rule checked is the owner's: nothing is wider than the screen.
@MainActor
@Suite("People chart renderings", .serialized)
struct PeopleChartSnapshotTests {
    private let width = Snapshot.phoneWidth

    private func sample(from file: String = #filePath) -> OrgChartAnswer {
        // Tests/AgencyUITests/PeopleChartSnapshotTests.swift: five levels up is the repository root.
        var url = URL(fileURLWithPath: file)
        for _ in 0..<5 { url.deleteLastPathComponent() }
        let data = try! Data(contentsOf: url.appendingPathComponent("testdata/orgchart.sample.json"))
        return try! JSONDecoder().decode(OrgChartAnswer.self, from: data)
    }

    private func check(_ name: String, folded: Set<String>, chart: OrgChartAnswer? = nil, sourceLocation: SourceLocation = #_sourceLocation) {
        let drawing = ChartDrawing(chart ?? sample(), folded: folded)
        for scheme in [ColorScheme.light, .dark] {
            let result = Snapshot.capture(name, PeopleChartView(drawing: drawing), scheme: scheme)
            #expect(!result.png.isEmpty, "\(name) was not drawn", sourceLocation: sourceLocation)
            #expect(result.size.width == width, "\(name) is \(result.size.width) points wide, the screen is \(width)", sourceLocation: sourceLocation)
        }
    }

    @Test("the org as it opens: every unit open")
    func opening() {
        check("people-chart-open", folded: [])
    }

    @Test("one unit folded: it shows its head, what it holds and what waits in it, and the lines into it end on its header")
    func oneFolded() {
        check("people-chart-dev-folded", folded: ["dev"])
    }

    @Test("every unit folded: only the units at the top, each with its counts")
    func allFolded() {
        check("people-chart-folded", folded: Set(sample().units.map(\.id)))
    }

    private func checkRooted(_ name: String, at unit: String, sourceLocation: SourceLocation = #_sourceLocation) {
        let drawing = ChartDrawing(sample(), folded: [], focus: unit)
        let pages = ChartScreenLinks(openPeople: {}, openDesk: { _ in }, openResults: { _ in })
        for scheme in [ColorScheme.light, .dark] {
            let result = Snapshot.capture(name, PeopleChartView(drawing: drawing, screenLinks: pages, org: "acme", onFocus: { _ in }), scheme: scheme)
            #expect(!result.png.isEmpty, "\(name) was not drawn", sourceLocation: sourceLocation)
            #expect(result.size.width == width, "\(name) is \(result.size.width) points wide, the screen is \(width)", sourceLocation: sourceLocation)
        }
    }

    @Test("rooted at a department: its own cards, the units in it, no fold button on the root")
    func rootedAtADepartment() {
        checkRooted("people-chart-rooted-department", at: "dev")
    }

    @Test("rooted at a team: its people and agents as cards, and its pages as links on its heading")
    func rootedAtATeam() {
        checkRooted("people-chart-rooted-team", at: "web")
    }

    @Test("long names and a deep nesting still fit the screen")
    func stress() {
        let long = "来年度のクラウド基盤をマネージドサービスへ全面的に移行する部門とそのチーム"
        var units: [ChartUnit] = []
        var parent: String?
        for level in 0..<6 {
            let id = "u\(level)"
            units.append(ChartUnit(id: id, label: "\(long) \(level)", parent: parent, head: "m\(level)", team: level % 2 == 0 ? ChartTeam(node: "https://n.example.com") : nil, holds: ChartHolds(people: 3, agents: 12), waiting: level * 11))
            parent = id
        }
        let members = (0..<6).map { ChartMember(id: "m\($0)", label: "feature-branch-with-a-very-long-name-and-no-spaces-\($0)-0123456789", kind: $0 % 2 == 0 ? .person : .agent, unit: "u\($0)", reportsTo: $0 == 0 ? nil : "m\($0 - 1)", heads: ["u\($0)"]) }
        check("people-chart-stress", folded: [], chart: OrgChartAnswer(org: "o", label: "O", version: 1, head: "m0", units: units, members: members))
    }
}
#endif
