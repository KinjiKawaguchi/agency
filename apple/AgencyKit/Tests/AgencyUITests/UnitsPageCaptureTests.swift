#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AgencyProtocol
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


    /// The owner's tickets of the made-up org: two teams that answer and one that does not, so that the tab says which is missing.
    private final class FakeTickets: TicketsSource, @unchecked Sendable {
        private let lock = NSLock()
        private var isDown = false
        private var hasSignInEnded = false
        /// From now the read fails, as a node that went away does.
        func goDown() { lock.withLock { isDown = true } }
        /// From now the Access session has ended.
        func endSignIn() { lock.withLock { hasSignInEnded = true } }

        /// Whether the node lists the capability that takes priorities, for the detail that decides one.
        var takesPriorities = false
        func about() async throws -> About { About(capabilities: takesPriorities ? ["tickets", "prioritize"] : ["tickets"]) }
        func me() async throws -> Me {
            if lock.withLock({ hasSignInEnded }) { throw NodeError.sessionExpired }
            return try JSONDecoder().decode(Me.self, from: Data(#"""
            {"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":true,"teams":[{"id":"app","label":"App","location":"local","viewer":"owner"}]}]}
            """#.utf8))
        }
        func orgTickets(org: String) async throws -> OrgTicketsAnswer {
            if lock.withLock({ isDown }) { throw NodeError.http(status: 503, message: nil) }
            func ticket(
                _ ref: String, _ title: String, _ status: String, priority: String? = nil, inherited: String? = nil, assignee: String? = nil, pull: Int? = nil, points: Int? = nil
            ) -> String {
                var fields = [#""ref":"\#(ref)""#, #""title":"\#(title)""#, #""status":"\#(status)""#]
                if let priority { fields.append(#""priority":"\#(priority)","effectivePriority":"\#(priority)""#) }
                if let inherited { fields.append(#""effectivePriority":"\#(inherited)""#) }
                if let assignee { fields.append(#""assignee":"\#(assignee)""#) }
                if ref == "T-101" { fields.append(#""prioritizeWith":"\#(ref)""#) }
                if let points { fields.append(#""points":\#(points)"#) }
                let pulls = pull.map { #"[{"repo":"acme/app","number":\#($0),"title":"A change"}]"# } ?? "[]"
                fields.append(#""pullRequests":\#(pulls)"#)
                return "{" + fields.joined(separator: ",") + "}"
            }
            func epic(_ base: String, _ children: [String]) -> String { String(base.dropLast()) + #","children":[\#(children.joined(separator: ","))]}"# }
            let app = #"""
            {"org":"acme","team":"app","generatedAt":"2026-12-02T12:00:00Z","epics":[\#(epic(ticket("E-1", "Epic: Sign-in screens", "inProgress", priority: "high", assignee: "lead"), [
              ticket("T-101", "Build the sign-in form", "inProgress", priority: "highest", assignee: "swe", pull: 41, points: 5), ticket("T-102", "Add the reset link", "next", inherited: "high"),
              ticket("T-103", "Draw the empty state", "done", priority: "low", assignee: "qa")]))],
            "withoutEpic":[\#(ticket("T-110", "Fix the crash on launch with a very long title that needs more than one line on a phone", "backlog", priority: "high"))]}
            """#
            let platform = #"""
            {"org":"acme","team":"platform","generatedAt":"2026-12-02T12:00:00Z","epics":[\#(epic(ticket("E-2", "feat(api): Rate limits", "next", priority: "medium"), [
              ticket("P-201", "Count calls per key", "inProgress", priority: "medium", assignee: "swe"), ticket("P-202", "Return the limit in a header", "done")]))],
            "withoutEpic":[\#(ticket("P-210", "Rotate the keys", "backlog", priority: "deferred"))]}
            """#
            let json = #"{"org":"acme","generatedAt":"2026-12-02T12:00:00Z","teams":[\#(app),\#(platform)],"unavailable":[{"team":"site","reason":"the team's node does not answer"}]}"#
            return try JSONDecoder().decode(OrgTicketsAnswer.self, from: Data(json.utf8))
        }
    }

    // MARK: A made-up org

    private func unit(_ id: String, _ label: String, parent: String? = nil, head: String? = nil, isTeam: Bool = false) -> String {
        let team = isTeam ? #","team":{"node":"https://node.example"}"# : ""
        return #"{"id":"\#(id)","label":"\#(label)","parent":\#(parent.map { "\"\($0)\"" } ?? "null"),"head":\#(head.map { "\"\($0)\"" } ?? "null")\#(team),"holds":{"people":1,"agents":2}}"#
    }

    private func member(_ id: String, _ label: String, _ kind: String, unit: String?, team: String? = nil) -> String {
        let teamField = team.map { #","team":"\#($0)""# } ?? ""
        return #"{"id":"\#(id)","label":"\#(label)","kind":"\#(kind)","unit":\#(unit.map { "\"\($0)\"" } ?? "null"),"heads":[]\#(teamField)}"#
    }

    private func seat(_ id: String, _ label: String, unit: String?) -> String {
        #"{"id":"\#(id)","label":"\#(label)"\#(unit.map { ",\"unit\":\"\($0)\"" } ?? "")}"#
    }

    private func chart(units: [String], members: [String], seats: [String] = []) -> OrgChartAnswer {
        let json = #"{"org":"acme","label":"Acme","version":1,"head":null,"units":[\#(units.joined(separator: ","))],"members":[\#(members.joined(separator: ","))],"seats":[\#(seats.joined(separator: ","))],"shape":2}"#
        return try! JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
    }

    private var people: OrgChartAnswer {
        chart(
            units: [unit("product", "Product", head: "lead"), unit("app", "App", parent: "product", head: "lead"), unit("platform", "Platform", parent: "product")],
            members: [
                member("lead", "Lead", "agent", unit: "app"), member("swe", "Swe", "agent", unit: "product"), member("qa", "Qa", "agent", unit: "app"),
                member("ann", "Ann", "person", unit: "product", team: "app"), member("bob", "Bob", "person", unit: "platform", team: "app"),
            ],
            seats: [seat("frank", "Frank", unit: "app"), seat("grace", "Grace", unit: "platform"), seat("heidi", "Heidi", unit: nil)]
        )
    }

    /// Product, which no harness runs, over App, which one does: the 状態 tab of Product tells the participants of App's team.
    private var staffed: OrgChartAnswer {
        chart(
            units: [unit("product", "Product", head: "lead"), unit("app", "App", parent: "product", head: "lead", isTeam: true)],
            members: [member("lead", "Lead", "agent", unit: "app"), member("swe", "Swe", "agent", unit: "product"), member("qa", "Qa", "agent", unit: "app")]
        )
    }

    /// Three teams under one unit that no harness runs: the tab of Product tells the tasks of all three.
    private var teamed: OrgChartAnswer {
        func team(_ id: String, _ label: String, parent: String? = nil) -> String {
            #"{"id":"\#(id)","label":"\#(label)","parent":\#(parent.map { "\"\($0)\"" } ?? "null"),"head":null,"team":{"node":"https://node.example"},"holds":{"people":0,"agents":0}}"#
        }
        return chart(units: [unit("product", "Product"), team("app", "App", parent: "product"), team("platform", "Platform", parent: "product"), team("site", "Site", parent: "product")], members: [])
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

    /// The owner's tickets, read once the page's own store has been (the tab row waits for the answer of each tab).
    private let tickets = TicketsStore(source: FakeTickets(), retry: .never)

    private func store(_ chart: OrgChartAnswer, states: Bool) async -> OrgChartStore {
        let store = OrgChartStore(source: Source(chart: chart, snapshots: states ? [snapshot] : []), retry: .never)
        await store.refresh()
        await store.chartSettled()
        await tickets.refresh()
        return store
    }

    // MARK: Hosting

    /// A run that leaves no pictures draws light only, and at one width: each drawing holds the main thread for a moment, and the WebKit suites that run beside this one wait on it.
    /// With `AGENCY_SNAPSHOT_DIR` set every scheme and width is drawn, for the pictures.
    private var schemes: [ColorScheme] { Snapshot.outputDirectory == nil ? [.light] : [.light, .dark] }
    private var widths: [CGFloat] { Snapshot.outputDirectory == nil ? [390] : [390, 760] }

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

    private func page(_ store: OrgChartStore, selected: String? = nil, tab: UnitTab? = nil, inStack: Bool = false) -> AnyView {
        let page = UnitsPage(store: store, unitPage: UnitPageKit(tickets: tickets), talk: talkEntry(), selected: selected, tab: tab, onSignInAgain: {})
        return inStack ? AnyView(NavigationStack { page }) : AnyView(page)
    }

    @Test("the tree with its people and agents is drawn, with the dots the teams gave and without them, on a phone")
    func peopleOnAPhone() async {
        let with = await store(people, states: true)
        let without = await store(people, states: false)
        for scheme in schemes {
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
        for scheme in schemes {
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
            "units-page-link", UnitsPage(store: store, unitPage: UnitPageKit(tickets: tickets), talk: talkEntry(), toOpen: binding, onSignInAgain: {}), scheme: .light, width: 760, height: 640
        )
        #expect(isDrawn(opened, x: 400...700, y: 10...120), "the unit the link names is drawn beside the tree")
        #expect(link.route == nil, "the link is let go once the page has taken it")
        link.route = UnitRoute(org: "elsewhere", unit: "app")
        _ = capture("units-page-link-other", UnitsPage(store: store, unitPage: UnitPageKit(tickets: tickets), talk: talkEntry(), toOpen: binding, onSignInAgain: {}), scheme: .light, width: 760, height: 640)
        #expect(link.route == UnitRoute(org: "elsewhere", unit: "app"), "an org the account has not is not chosen, and the link waits for the node to say")
    }

    @Test("the page of a chosen unit stands beside the tree from 720 points, and is pushed over it on a phone")
    func pageOfAUnit() async {
        let store = await store(people, states: true)
        for scheme in schemes {
            let beside = capture("units-page-beside", page(store, selected: "app"), scheme: scheme, width: 760, height: 640)
            #expect(isDrawn(beside, x: 400...700, y: 10...120), "the unit's name is drawn beside the tree (\(scheme))")
            let pushed = capture("units-page-pushed", page(store, selected: "app", inStack: true), scheme: scheme, width: 390, height: 640)
            #expect(isDrawn(pushed, x: 10...380, y: 10...200), "the page is drawn (\(scheme))")
            let none = capture("units-page-none-chosen", page(store), scheme: scheme, width: 760, height: 640)
            #expect(isDrawn(none, x: 360...700, y: 10...120), "the words that ask for a unit are drawn (\(scheme))")
        }
    }

    @Test("the state tab draws the participants of the unit's teams by what they are doing, and a team that could not be read says so")
    func stateTab() async {
        let with = await store(staffed, states: true)
        let without = await store(staffed, states: false)
        for scheme in schemes {
            let beside = capture("units-state-tab", page(with, selected: "product"), scheme: scheme, width: 760, height: 640)
            #expect(isDrawn(beside, x: 380...740, y: 170...300), "the participants of the unit are drawn beside the tree (\(scheme))")
            let pushed = capture("units-state-tab-pushed", page(with, selected: "product", inStack: true), scheme: scheme, width: 390, height: 640)
            #expect(isDrawn(pushed, x: 10...380, y: 170...300), "the participants are drawn on a phone (\(scheme))")
            let unread = capture("units-state-tab-unread", page(without, selected: "product"), scheme: scheme, width: 760, height: 640)
            #expect(isDrawn(unread, x: 380...740, y: 170...300), "a team that could not be read says so (\(scheme))")
            let unreadPushed = capture("units-state-tab-unread-pushed", page(without, selected: "product", inStack: true), scheme: scheme, width: 390, height: 640)
            #expect(isDrawn(unreadPushed, x: 10...380, y: 170...300), "and on a phone (\(scheme))")
        }
    }

    @Test("while a team is read, its place in the lanes is a bar")
    func stateTabWhileReading() {
        let place = UnitTeam(org: "acme", team: "app", label: "App")
        let participants = UnitParticipants.make(teams: [place]) { _ in .loading }
        for scheme in schemes {
            for width in widths {
                let rep = capture(
                    "units-state-tab-loading", UnitStateTab(participants: participants, onTryAgain: {}), scheme: scheme, width: width, height: 360
                )
                #expect(isDrawn(rep, x: 10...(Int(width) - 10), y: 60...220), "the bar is drawn at \(Int(width)) (\(scheme))")
            }
        }
    }

    // MARK: The tasks tab

    private func tasksView(
        _ chart: OrgChartAnswer, unit: String, shown: UnitTasksView.Shown = .tasks, filters: TaskFilters = .none, layout: UnitTasksView.Layout = .list, showDone: Bool = false
    ) async throws -> some View {
        let answer = try await FakeTickets().orgTickets(org: "acme")
        return UnitTasksView(chart: chart, tree: UnitTree(units: chart.units), unit: unit, answer: answer, shown: shown, filters: filters, layout: layout, showDone: showDone)
    }

    @Test("the tasks tab is a tab of the unit's page, and lists the tasks of the teams under it by state")
    func tasksOnThePage() async {
        let store = await store(teamed, states: false)
        for scheme in schemes {
            let beside = capture("units-tasks-tab", page(store, selected: "product", tab: .tasks), scheme: scheme, width: 760, height: 900)
            #expect(isDrawn(beside, x: 380...740, y: 150...600), "the tasks are drawn beside the tree (\(scheme))")
            let pushed = capture("units-tasks-tab-pushed", page(store, selected: "product", tab: .tasks, inStack: true), scheme: scheme, width: 390, height: 1000)
            #expect(isDrawn(pushed, x: 10...380, y: 150...700), "the tasks are drawn on a phone (\(scheme))")
        }
    }

    @Test("the tasks and the projects of a unit, the filters that match nothing, a team that did not answer, and a unit with no team, on a phone and wide")
    func tasksViews() async throws {
        for scheme in schemes {
            for width in widths {
                let tasks = capture("units-tasks", try await tasksView(teamed, unit: "product"), scheme: scheme, width: width, height: 900)
                #expect(isDrawn(tasks, x: 20...(Int(width) - 20), y: 20...600), "the list by state at \(Int(width)) (\(scheme))")
                let projects = capture("units-tasks-projects", try await tasksView(teamed, unit: "product", shown: .projects), scheme: scheme, width: width, height: 560)
                #expect(isDrawn(projects, x: 20...(Int(width) - 20), y: 80...400), "the projects with how far each is at \(Int(width)) (\(scheme))")
                let none = capture("units-tasks-no-match", try await tasksView(teamed, unit: "product", filters: TaskFilters(priority: .only(.deferred), assignee: .only("swe"))), scheme: scheme, width: width, height: 360)
                #expect(isDrawn(none, x: 20...(Int(width) - 20), y: 100...260), "the words that say nothing matches, and the way back (\(scheme))")
                let noTeam = capture("units-tasks-no-team", try await tasksView(people, unit: "product"), scheme: scheme, width: width, height: 200)
                #expect(isDrawn(noTeam, x: 20...(Int(width) - 20), y: 20...120), "a unit with no team says so, not that it has no tasks (\(scheme))")
            }
        }
    }

    @Test("the board: a column for each state with its head and its tasks, the finished ones only when asked for, on a phone and wide")
    func taskBoard() async throws {
        for scheme in schemes {
            for width in widths {
                let board = capture("units-tasks-board", try await tasksView(teamed, unit: "product", layout: .board), scheme: scheme, width: width, height: 700)
                #expect(isDrawn(board, x: 20...(Int(width) - 20), y: 150...400), "the columns' heads and their tasks at \(Int(width)) (\(scheme))")
                let done = capture("units-tasks-board-done", try await tasksView(teamed, unit: "product", layout: .board, showDone: true), scheme: scheme, width: width, height: 700)
                #expect(isDrawn(done, x: 20...(Int(width) - 20), y: 150...400), "the board with the finished column at \(Int(width)) (\(scheme))")
            }
            // Wide enough for every column, the finished one too.
            let all = capture("units-tasks-board-all", try await tasksView(teamed, unit: "product", layout: .board, showDone: true), scheme: scheme, width: 1180, height: 520)
            #expect(isDrawn(all, x: 960...1160, y: 180...300), "the finished column is drawn at the right of the others (\(scheme))")
        }
    }

    /// The detail of a task of the made-up org, opened over the tab. `without` takes a team's answer out of the read (the team did not answer), so that what shows is the task as it was last read.
    private func detailView(_ ref: String, without team: String? = nil, isWhole: Bool = true, store: TicketsStore? = nil) async throws -> some View {
        let full = try await FakeTickets().orgTickets(org: "acme")
        let task = try #require(UnitTaskItems.items(of: full.teams).tasks.first { $0.ticket.ref == ref })
        let answer = team.map { gone in
            OrgTicketsAnswer(
                org: full.org, generatedAt: full.generatedAt, teams: full.teams.filter { $0.team != gone }, unavailable: [TicketsUnavailable(team: gone, reason: "the team's node does not answer")]
            )
        } ?? full
        return UnitTasksView(chart: teamed, tree: UnitTree(units: teamed.units), unit: "product", answer: answer, isWhole: isWhole, opened: task, store: store)
    }

    @Test("a task's detail: its text and its properties, beside each other from 1000 points and one under the other below, with what the node left out said as the list says it")
    func taskDetail() async throws {
        for scheme in schemes {
            for width in [390, 760, 1180] as [CGFloat] {
                let full = capture("units-task-detail", try await detailView("T-101"), scheme: scheme, width: width, height: 560)
                #expect(isDrawn(full, x: 20...(Int(width) - 20), y: 20...300), "the way back, the reference, the title and the properties at \(Int(width)) (\(scheme))")
                let bare = capture("units-task-detail-bare", try await detailView("T-110"), scheme: scheme, width: width, height: 560)
                #expect(isDrawn(bare, x: 20...(Int(width) - 20), y: 20...300), "a task with no assignee, no project and no points at \(Int(width)) (\(scheme))")
                let inherited = capture("units-task-detail-project-priority", try await detailView("T-102"), scheme: scheme, width: width, height: 560)
                #expect(isDrawn(inherited, x: 20...(Int(width) - 20), y: 20...300), "a priority that is the project's says so at \(Int(width)) (\(scheme))")
                let kept = capture("units-task-detail-team-unanswered", try await detailView("T-101", without: "app"), scheme: scheme, width: width, height: 620)
                #expect(isDrawn(kept, x: 20...(Int(width) - 20), y: 20...360), "a team that did not answer is named above, and the task stays as it was last read at \(Int(width)) (\(scheme))")
            }
        }
    }

    private struct StandInSigner: DeskSigner {
        let failure: (any Error)?
        func sign(_ decision: PreparedDecision) async throws -> SignedDecision {
            if let failure { throw failure }
            let envelope = decision.envelope(id: String(format: "%032x", 1), account: "alice", at: Timestamp.string(from: Date()))
            return SignedDecision(envelope: envelope, signer: "d-0123456789ab", signature: "AAAA", title: decision.title, choiceLabel: decision.choiceLabel)
        }
    }

    private struct NotYetSubmitter: DecisionSubmitter {
        let error: NodeError
        func submit(_ decision: SignedDecision, org: String, team: String) async throws -> DecisionResult { throw error }
    }

    @Test("the priority of a task in its detail: a choice where it can be decided, the sentence where it cannot, nothing claimed where it is not known, and the line under it while a decision is kept or when it failed")
    func taskPriority() async throws {
        let states = ["choice", "cannot-change", "not-known", "sending", "waiting", "refused", "no-key"]
        for scheme in schemes {
            for width in [390, 1180] as [CGFloat] {
                for name in states {
                    let source = FakeTickets()
                    source.takesPriorities = name != "cannot-change"
                    let submitter = NotYetSubmitter(error: .http(status: name == "refused" ? 403 : 503, message: "the node's own words"))
                    let signer = StandInSigner(failure: name == "no-key" ? CannotSignError(message: Ja.Key.Unusable.cannotDecide) : nil)
                    let outbox = DecisionOutbox(storage: MemoryOutboxStorage(), submitter: submitter)
                    let store = TicketsStore(source: source, signer: signer, outbox: outbox, retry: .never)
                    if name != "not-known" { await store.refresh() }
                    let full = try await FakeTickets().orgTickets(org: "acme")
                    let task = try #require(UnitTaskItems.items(of: full.teams).tasks.first { $0.ticket.ref == "T-101" })
                    if ["sending", "waiting", "refused", "no-key"].contains(name) {
                        await store.setPriority(.low, of: task, in: "acme")
                        if name != "sending" && name != "no-key" { for _ in 0..<300 where outbox.entries.first?.failure == nil { try await Task.sleep(for: .milliseconds(10)) } }
                    }
                    let rep = capture("units-task-priority-\(name)", try await detailView("T-101", store: store), scheme: scheme, width: width, height: 560)
                    #expect(isDrawn(rep, x: 20...(Int(width) - 20), y: 20...360), "the properties at \(Int(width)) (\(name), \(scheme))")
                }
            }
        }
    }

    @Test("a task opened from a member's page has its way back named for the member, and the detail is drawn as from the list")
    func taskDetailFromAMember() async throws {
        let full = try await FakeTickets().orgTickets(org: "acme")
        let task = try #require(UnitTaskItems.items(of: full.teams).tasks.first { $0.ticket.ref == "T-101" })
        for scheme in schemes {
            let start = TaskStart(task: task, backName: "Lead", onLeave: {})
            let view = UnitTasksView(chart: teamed, tree: UnitTree(units: teamed.units), unit: "product", answer: full, isWhole: true, start: start)
            let rep = capture("units-task-detail-from-member", view, scheme: scheme, width: 390, height: 560)
            #expect(isDrawn(rep, x: 20...370, y: 20...360), "the detail is drawn (\(scheme))")
        }
    }

    @Test("a task that a whole answer no longer has closes its detail, and the list is drawn in its place")
    func taskDetailGone() async throws {
        let full = try await FakeTickets().orgTickets(org: "acme")
        let task = try #require(UnitTaskItems.items(of: full.teams).tasks.first { $0.ticket.ref == "T-101" })
        let app = try #require(full.teams.first { $0.team == "app" })
        let without = TeamTickets(
            org: app.org, team: app.team, generatedAt: app.generatedAt, epics: app.epics.map { TicketEpic(ticket: $0.ticket, children: $0.children.filter { $0.ref != "T-101" }) }, withoutEpic: app.withoutEpic
        )
        let answer = OrgTicketsAnswer(org: full.org, generatedAt: full.generatedAt, teams: [without] + full.teams.filter { $0.team != "app" }, unavailable: full.unavailable)
        for scheme in schemes {
            let rep = capture("units-task-detail-gone", UnitTasksView(chart: teamed, tree: UnitTree(units: teamed.units), unit: "product", answer: answer, isWhole: true, opened: task), scheme: scheme, width: 390, height: 700)
            #expect(isDrawn(rep, x: 20...370, y: 20...400), "the list is drawn where the detail was (\(scheme))")
        }
    }

    @Test("tasks that are the earlier ones say so with when they were read, and a sign-in that ended in the read says so with the way to sign in again")
    func tasksTabSaysWhatTheReadSaid() async throws {
        let chart = teamed
        let tree = UnitTree(units: chart.units)
        let source = FakeTickets()
        let store = TicketsStore(source: source, retry: .never)
        await store.refresh()
        source.goDown()
        await store.refresh()
        for scheme in schemes {
            for width in widths {
                let tab = UnitTasksTab(org: "acme", chart: chart, tree: tree, unit: "product", tickets: store, onSignInAgain: {})
                let stale = capture("units-tasks-stale", tab, scheme: scheme, width: width, height: 700)
                #expect(isDrawn(stale, x: 20...(Int(width) - 20), y: 20...120), "the line that says the tasks are the earlier ones is drawn above them at \(Int(width)) (\(scheme))")
            }
        }
        #expect(store.orgs.first?.isStale == true && store.needsSignIn == false)
        source.endSignIn()
        await store.refresh()
        #expect(store.needsSignIn)
        for scheme in schemes {
            let tab = UnitTasksTab(org: "acme", chart: chart, tree: tree, unit: "product", tickets: store, onSignInAgain: {})
            let ended = capture("units-tasks-sign-in", tab, scheme: scheme, width: 390, height: 700)
            #expect(isDrawn(ended, x: 20...370, y: 20...100), "the sign-in line and its button are drawn (\(scheme))")
        }
    }

    @Test("while the tickets are read, the tab's words stand and its values are bars")
    func tasksWhileReading() {
        for scheme in schemes {
            for width in widths {
                let rep = capture("units-tasks-loading", UnitTasksSkeleton().padding(16), scheme: scheme, width: width, height: 360)
                #expect(isDrawn(rep, x: 20...(Int(width) - 20), y: 20...260), "the switch and the bars at \(Int(width)) (\(scheme))")
            }
        }
    }
}
#endif
