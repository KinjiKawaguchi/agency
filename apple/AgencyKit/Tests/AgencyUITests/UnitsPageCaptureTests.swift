#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The org screen's page of units drawn whole, from a node's answers (agency#1577), offscreen in a hosted window and never in an app: the tree with people and agents (with and without
/// the dots the teams' views give), a deep branch, a unit with many children, and the page of a chosen unit on a phone (pushed over the tree) and from 720 points (beside it), light
/// and dark. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at; the checks only say that the page is drawn.
@MainActor
@Suite("The page of units, rendered", .serialized)
struct UnitsPageCaptureTests {
    private final class Source: OrgChartSource, @unchecked Sendable {
        let chart: OrgChartAnswer
        let snapshots: [TeamSnapshot]
        init(chart: OrgChartAnswer, snapshots: [TeamSnapshot]) { (self.chart, self.snapshots) = (chart, snapshots) }

        func about() async throws -> About { About(capabilities: ["orgChart"]) }
        func orgChart(org: String) async throws -> OrgChartAnswer { chart }
        func orgDefinition(org: String) async throws -> OrgDefinition { OrgDefinition(org: "acme", label: "Acme", departments: [], people: [], teams: []) }
        func me() async throws -> Me {
            try JSONDecoder().decode(Me.self, from: Data(#"""
            {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":true,"teams":[{"id":"app","label":"App","location":"local","viewer":"owner"}]}]}
            """#.utf8))
        }
        func teamSnapshot(org: String, team: String) async throws -> TeamSnapshot {
            guard let snapshot = snapshots.first else { throw NodeError.http(status: 500, message: nil) }
            return snapshot
        }
    }

    // MARK: A made-up org

    private func unit(_ id: String, _ label: String, parent: String? = nil, head: String? = nil) -> String {
        #"{"id":"\#(id)","label":"\#(label)","parent":\#(parent.map { "\"\($0)\"" } ?? "null"),"head":\#(head.map { "\"\($0)\"" } ?? "null"),"holds":{"people":1,"agents":2}}"#
    }

    private func member(_ id: String, _ label: String, _ kind: String, unit: String?, team: String? = nil) -> String {
        let teamField = team.map { #","team":"\#($0)""# } ?? ""
        return #"{"id":"\#(id)","label":"\#(label)","kind":"\#(kind)","unit":\#(unit.map { "\"\($0)\"" } ?? "null"),"heads":[]\#(teamField)}"#
    }

    private func chart(units: [String], members: [String]) -> OrgChartAnswer {
        let json = #"{"org":"acme","label":"Acme","version":1,"head":null,"units":[\#(units.joined(separator: ","))],"members":[\#(members.joined(separator: ","))],"shape":2}"#
        return try! JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
    }

    private var people: OrgChartAnswer {
        chart(
            units: [unit("product", "Product", head: "lead"), unit("app", "App", parent: "product", head: "lead"), unit("platform", "Platform", parent: "product")],
            members: [
                member("lead", "Lead", "agent", unit: "app"), member("swe", "Swe", "agent", unit: "product"), member("qa", "Qa", "agent", unit: "app"),
                member("ann", "Ann", "person", unit: "product", team: "app"), member("bob", "Bob", "person", unit: "platform", team: "app"),
            ]
        )
    }

    private var deep: OrgChartAnswer {
        let names = ["product", "web", "client", "screens", "forms", "fields", "inputs", "masks"]
        return chart(units: names.enumerated().map { unit($1, $1.capitalized, parent: $0 == 0 ? nil : names[$0 - 1]) }, members: [])
    }

    private var many: OrgChartAnswer {
        chart(units: [unit("platform", "Platform")] + (1...25).map { unit("service\($0)", "Service \($0)", parent: "platform") }, members: [member("swe", "Swe", "agent", unit: "platform")])
    }

    private var snapshot: TeamSnapshot {
        func person(_ id: String, _ state: String, since: String? = nil, status: String = "") -> String {
            #"{"id":"\#(id)","label":"\#(id)","kind":"agent","role":"member","state":"\#(state)","since":\#(since.map { "\"\($0)\"" } ?? "null"),"status":"\#(status)","holding":[]}"#
        }
        let json = #"""
        {"view":{"org":"acme","team":"app","label":"App","generatedAt":"2026-12-02T12:00:00Z","people":[\#(person("lead-rt", "away")), \#(person("swe-rt", "working", since: "2026-12-02T09:30:00Z", status: "reviewing the open pull request")), \#(person("qa-rt", "idle")), \#(person("ann-rt", "working"))],
        "requests":[],"work":[],"epics":[]},"viewer":"owner","mine":[],"waitingOnViewer":[],
        "agentParties":[{"name":"lead-rt","id":"lead"},{"name":"swe-rt","id":"swe"},{"name":"qa-rt","id":"qa"}],"personParties":[{"name":"ann-rt","id":"ann"}],"source":{"kind":"local"}}
        """#
        return try! JSONDecoder().decode(TeamSnapshot.self, from: Data(json.utf8))
    }

    private func talkEntry() -> TalkEntry {
        func agent(_ id: String) -> TalkableAgent {
            let json = #"{"org":"acme","team":"app","teamLabel":"App","talkWith":"\#(id)-rt","label":"\#(id)","orgAgent":"\#(id)","isAwaitingReply":false,"takesCustody":["hardware"]}"#
            return try! JSONDecoder().decode(TalkableAgent.self, from: Data(json.utf8))
        }
        return TalkEntry(agents: ["lead", "swe", "qa"].map(agent), open: { _ in })
    }

    private func store(_ chart: OrgChartAnswer, states: Bool) async -> OrgChartStore {
        let store = OrgChartStore(source: Source(chart: chart, snapshots: states ? [snapshot] : []), retry: .never)
        await store.refresh()
        await store.chartSettled()
        return store
    }

    // MARK: Hosting

    private func capture<Content: View>(_ name: String, _ content: Content, scheme: ColorScheme, width: CGFloat, height: CGFloat) -> NSBitmapImageRep {
        let root = content.frame(width: width, height: height, alignment: .topLeading).background(scheme == .dark ? Color(white: 0.08) : Color.white)
        let host = NSHostingView(rootView: root)
        host.appearance = NSAppearance(named: scheme == .dark ? .darkAqua : .aqua)
        host.frame = CGRect(x: 0, y: 0, width: width, height: height)
        let window = NSWindow(contentRect: host.frame, styleMask: [.borderless], backing: .buffered, defer: true)
        window.appearance = host.appearance
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.4))
        host.layoutSubtreeIfNeeded()
        let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) ?? NSBitmapImageRep()
        host.cacheDisplay(in: host.bounds, to: rep)
        if let directory = Snapshot.outputDirectory, let data = rep.representation(using: .png, properties: [:]) {
            try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            try? data.write(to: directory.appendingPathComponent("\(name)-\(Int(width))-\(scheme == .dark ? "dark" : "light").png"))
        }
        return rep
    }

    /// Whether anything is drawn in the box, against the colour of the bottom right corner, where nothing is.
    private func isDrawn(_ rep: NSBitmapImageRep, x: ClosedRange<Int>, y: ClosedRange<Int>) -> Bool {
        func at(_ x: Int, _ y: Int) -> [CGFloat] {
            let color = rep.colorAt(x: x, y: y)?.usingColorSpace(.sRGB) ?? .magenta
            return [color.redComponent, color.greenComponent, color.blueComponent]
        }
        let background = at(rep.pixelsWide - 10, rep.pixelsHigh - 10)
        for column in x { for row in y where zip(at(column, row), background).map({ abs($0 - $1) }).reduce(0, +) > 0.05 { return true } }
        return false
    }

    private func page(_ store: OrgChartStore, selected: String? = nil, inStack: Bool = false) -> AnyView {
        let page = UnitsPage(store: store, talk: talkEntry(), selected: selected, onSignInAgain: {})
        return inStack ? AnyView(NavigationStack { page }) : AnyView(page)
    }

    @Test("the tree with its people and agents is drawn, with the dots the teams gave and without them, on a phone")
    func peopleOnAPhone() async {
        let with = await store(people, states: true)
        let without = await store(people, states: false)
        for scheme in [ColorScheme.light, .dark] {
            let one = capture("units-people", page(with), scheme: scheme, width: 390, height: 640)
            #expect(isDrawn(one, x: 20...300, y: 20...400), "the tree is drawn (\(scheme))")
            let two = capture("units-people-no-states", page(without), scheme: scheme, width: 390, height: 640)
            #expect(isDrawn(two, x: 20...300, y: 20...400), "the tree is drawn without the dots (\(scheme))")
        }
    }

    @Test("a deep branch and a unit with many children are drawn on a phone")
    func deepAndMany() async {
        let deepStore = await store(deep, states: true)
        let manyStore = await store(many, states: true)
        for scheme in [ColorScheme.light, .dark] {
            #expect(isDrawn(capture("units-deep", page(deepStore), scheme: scheme, width: 390, height: 700), x: 20...300, y: 20...500), "a deep branch (\(scheme))")
            #expect(isDrawn(capture("units-many", page(manyStore), scheme: scheme, width: 390, height: 1750), x: 20...300, y: 1500...1700), "the rows down to the one that shows more (\(scheme))")
        }
    }

    private final class Link: @unchecked Sendable { var route: UnitRoute? }

    @Test("a unit a link names is chosen, and the link is let go once taken; one of an org the account has not is never taken")
    func unitOfALink() async {
        let store = await store(people, states: true)
        let link = Link()
        link.route = UnitRoute(org: "acme", unit: "app")
        let binding = Binding(get: { link.route }, set: { link.route = $0 })
        let opened = capture(
            "units-page-link", UnitsPage(store: store, talk: talkEntry(), toOpen: binding, onSignInAgain: {}), scheme: .light, width: 760, height: 640
        )
        #expect(isDrawn(opened, x: 400...700, y: 10...120), "the unit the link names is drawn beside the tree")
        #expect(link.route == nil, "the link is let go once the page has taken it")
        link.route = UnitRoute(org: "elsewhere", unit: "app")
        _ = capture("units-page-link-other", UnitsPage(store: store, talk: talkEntry(), toOpen: binding, onSignInAgain: {}), scheme: .light, width: 760, height: 640)
        #expect(link.route == UnitRoute(org: "elsewhere", unit: "app"), "an org the account has not is not chosen, and the link waits for the node to say")
    }

    @Test("the page of a chosen unit stands beside the tree from 720 points, and is pushed over it on a phone")
    func pageOfAUnit() async {
        let store = await store(people, states: true)
        for scheme in [ColorScheme.light, .dark] {
            let beside = capture("units-page-beside", page(store, selected: "app"), scheme: scheme, width: 760, height: 640)
            #expect(isDrawn(beside, x: 400...700, y: 10...120), "the unit's name is drawn beside the tree (\(scheme))")
            let pushed = capture("units-page-pushed", page(store, selected: "app", inStack: true), scheme: scheme, width: 390, height: 640)
            #expect(isDrawn(pushed, x: 10...380, y: 10...200), "the page is drawn (\(scheme))")
            let none = capture("units-page-none-chosen", page(store), scheme: scheme, width: 760, height: 640)
            #expect(isDrawn(none, x: 360...700, y: 10...120), "the words that ask for a unit are drawn (\(scheme))")
        }
    }

    @Test("the state tab lists the agents under the unit, with the states the teams gave and with the words that say none was read")
    func stateTab() async {
        let with = await store(people, states: true)
        let without = await store(people, states: false)
        for scheme in [ColorScheme.light, .dark] {
            let beside = capture("units-state-tab", page(with, selected: "product"), scheme: scheme, width: 760, height: 640)
            #expect(isDrawn(beside, x: 380...740, y: 170...300), "the agents of the unit are listed beside the tree (\(scheme))")
            let pushed = capture("units-state-tab-pushed", page(with, selected: "product", inStack: true), scheme: scheme, width: 390, height: 640)
            #expect(isDrawn(pushed, x: 10...380, y: 170...300), "the agents are listed on a phone (\(scheme))")
            let unread = capture("units-state-tab-unread", page(without, selected: "product"), scheme: scheme, width: 760, height: 640)
            #expect(isDrawn(unread, x: 380...740, y: 170...300), "an agent no team named says its state cannot be read (\(scheme))")
            let unreadPushed = capture("units-state-tab-unread-pushed", page(without, selected: "product", inStack: true), scheme: scheme, width: 390, height: 640)
            #expect(isDrawn(unreadPushed, x: 10...380, y: 170...300), "and on a phone (\(scheme))")
        }
    }

    @Test("while the teams are read, the agents' names stand and only their states are bars")
    func stateTabWhileReading() {
        let agents = people.members.filter { $0.kind == .agent }
        let rows = UnitAgentList.rows(of: agents, states: MemberStates())
        for scheme in [ColorScheme.light, .dark] {
            for width in [CGFloat(390), 760] {
                let rep = capture("units-state-tab-loading", UnitStateTab(rows: rows, isReading: true), scheme: scheme, width: width, height: 360)
                #expect(isDrawn(rep, x: 10...(Int(width) - 10), y: 60...220), "the names and the bars are drawn at \(Int(width)) (\(scheme))")
            }
        }
    }
}
#endif
