#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The tasks tab of a unit whose own team reads the whole board and whose child team reads a part of it, drawn offscreen in a hosted window: each project and each task is one row that names the
/// team nearest it, and the counts above the list count each once. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at.
@MainActor
@Suite("A board item several teams list, rendered", .serialized)
struct SharedBoardCaptureTests {
    private static func ticket(_ ref: String, _ title: String, _ status: String) -> String {
        #"{"ref":"\#(ref)","title":"\#(title)","status":"\#(status)","pullRequests":[]}"#
    }

    private static func epic(_ ref: String, _ title: String, _ status: String, children: [String]) -> String {
        String(ticket(ref, title, status).dropLast()) + #","children":[\#(children.joined(separator: ","))]}"#
    }

    private static func team(_ id: String, epics: [String], loose: [String] = []) -> TeamTickets {
        let json = #"{"org":"acme","team":"\#(id)","generatedAt":"2026-12-02T12:00:00Z","epics":[\#(epics.joined(separator: ","))],"withoutEpic":[\#(loose.joined(separator: ","))]}"#
        return try! JSONDecoder().decode(TeamTickets.self, from: Data(json.utf8))
    }

    private static var chart: OrgChartAnswer {
        func unit(_ id: String, _ label: String, parent: String?) -> String {
            #"{"id":"\#(id)","label":"\#(label)","parent":\#(parent.map { "\"\($0)\"" } ?? "null"),"head":null,"team":{"node":"https://node.example"},"holds":{"people":0,"agents":0}}"#
        }
        let json = #"{"org":"acme","label":"Acme","version":1,"head":null,"units":[\#(unit("app", "App", parent: nil)),\#(unit("web", "Web", parent: "app"))],"members":[],"shape":2}"#
        return try! JSONDecoder().decode(OrgChartAnswer.self, from: Data(json.utf8))
    }

    /// App reads the whole board; Web reads the sign-in project, which App lists too.
    private static var answer: OrgTicketsAnswer {
        let signIn = { (children: [String]) in epic("app#1", "Epic: Sign-in", "inProgress", children: children) }
        let app = team("app", epics: [signIn([ticket("app#2", "Add the form", "inProgress"), ticket("app#3", "Send the mail", "next")]), epic("app#7", "Epic: Billing", "next", children: [])], loose: [ticket("app#9", "Fix the logo", "backlog")])
        let web = team("web", epics: [signIn([ticket("app#2", "Add the form", "inProgress"), ticket("app#4", "Style the page", "next")])])
        return OrgTicketsAnswer(org: "acme", generatedAt: "2026-12-02T12:00:00Z", teams: [app, web], unavailable: [])
    }

    private func capture(_ name: String, shown: UnitTasksView.Shown, scheme: ColorScheme) -> NSBitmapImageRep {
        let chart = Self.chart
        let view = UnitTasksView(chart: chart, tree: UnitTree(units: chart.units), unit: "app", answer: Self.answer, shown: shown)
        let size = CGSize(width: 390, height: 520)
        let root = view.frame(width: size.width, height: size.height, alignment: .topLeading).background(scheme == .dark ? Color(white: 0.08) : Color.white)
        let host = NSHostingView(rootView: root)
        host.appearance = NSAppearance(named: scheme == .dark ? .darkAqua : .aqua)
        host.frame = CGRect(origin: .zero, size: size)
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
            try? data.write(to: directory.appendingPathComponent("\(name)-\(scheme == .dark ? "dark" : "light").png"))
        }
        return rep
    }

    @Test("the tasks and the projects of a unit whose teams read one board are drawn, each item once")
    func sharedBoard() {
        for scheme in [ColorScheme.light, .dark] {
            let tasks = capture("shared-board-tasks", shown: .tasks, scheme: scheme)
            let projects = capture("shared-board-projects", shown: .projects, scheme: scheme)
            #expect(tasks.pixelsWide > 0 && projects.pixelsWide > 0, "both are drawn (\(scheme))")
        }
        let items = UnitTaskItems.items(of: Self.answer.teams, nodes: UnitTaskItems.nodes(of: Self.chart))
        #expect(items.projects.count == 2 && items.tasks.count == 4, "two projects and four tasks, not the three and six the teams list")
    }
}
#endif
