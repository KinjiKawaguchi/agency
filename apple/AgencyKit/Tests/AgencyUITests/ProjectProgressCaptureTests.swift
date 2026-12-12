#if canImport(SwiftUI) && os(macOS)
@testable import AgencyAPI
@testable import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The bars of each project's progress drawn from made-up counts (agency#3154), offscreen and never in an app: the bars with a stalled project, one that did not move and a team that could
/// not be read, a window and the stalled projects picked, the teams cut, the rows while the node is asked, a failed read and the list of a node without the progress; light and dark, on a
/// phone and at a wide width. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at; the checks only say that it is drawn.
@MainActor
@Suite("The projects' progress, rendered", .serialized)
struct ProjectProgressCaptureTests {
    private final class Source: ProjectsProgressSource, @unchecked Sendable {
        let result: Result<ProjectsProgress, Error>
        let capabilities: [String]
        init(_ result: Result<ProjectsProgress, Error>, capabilities: [String] = ["projectProgress"]) { (self.result, self.capabilities) = (result, capabilities) }
        func about() async throws -> About { About(capabilities: capabilities) }
        func projectsProgress(org: String) async throws -> ProjectsProgress { try result.get() }
    }

    /// A project with `total` tasks of which `done` are done.
    private static func project(_ team: String, _ ref: String, _ title: String, pulls: Int = 0, done: Int = 0, total: Int = 0) -> UnitProject {
        let requests = (0..<pulls).map { OpenPullRequest(repo: "acme/app", number: 100 + $0, title: "t") }
        let tasks = (0..<total).map { Ticket(ref: "\(ref)-\($0)", title: "Task \($0)", status: $0 < done ? .done : .next, pullRequests: []) }
        return UnitProject(key: UnitTaskItems.key(team: team, ref: ref), team: team, epic: TicketEpic(ticket: Ticket(ref: ref, title: "Epic: \(title)", status: .inProgress, pullRequests: requests), children: tasks))
    }

    // app#1: 9 of 14 done, 3 of them in the day; app#2: the node says 9 in the day but the tickets have 4 done, so the colour is all 4; app#3 is not listed by the node, so none in the day; app#4 has no
    // tasks and web#1's team was not read: no bar for either.
    private static let projects = [
        project("app", "app#1", "Sign-in forms", pulls: 2, done: 9, total: 14), project("app", "app#2", "Billing export", pulls: 1, done: 4, total: 10), project("app", "app#3", "Release checklist", done: 2, total: 6),
        project("app", "app#4", "A project whose title is long enough to need more than one line on a phone"), project("web", "web#1", "Landing page", done: 1, total: 3),
    ]

    private static func answer(cut: [String] = []) -> ProjectsProgress {
        let json = #"""
        {"org":"acme","generatedAt":"2026-12-07T12:00:00Z","windowHours":[1,3,5,12,24],"cut":\#(cut.map { "\"\($0)\"" }),
         "projects":[
          {"team":"app","project":"app#1","counts":[3,2,1,0,2],"lastAt":"2026-12-07T11:50:00Z","doneIn24Hours":3},
          {"team":"app","project":"app#2","counts":[0,0,1,6,4],"lastAt":"2026-12-07T08:20:00Z","doneIn24Hours":9},
          {"team":"app","project":"app#4","counts":[0,1,0,0,0],"lastAt":"2026-12-07T10:00:00Z","doneIn24Hours":0}],
         "unavailable":[{"team":"web","reason":"the node did not answer"}]}
        """#
        return try! JSONDecoder().decode(ProjectsProgress.self, from: Data(json.utf8))
    }

    private var schemes: [ColorScheme] { Snapshot.outputDirectory == nil ? [.light] : [.light, .dark] }
    private var widths: [CGFloat] { Snapshot.outputDirectory == nil ? [390] : [390, 760] }

    private func capture<Content: View>(_ name: String, _ content: Content, scheme: ColorScheme, width: CGFloat, height: CGFloat) -> NSBitmapImageRep {
        let root = content.padding(.horizontal, Theme.gutter).frame(width: width, height: height, alignment: .topLeading).background(scheme == .dark ? Color(white: 0.08) : Color.white)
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

    private func isDrawn(_ rep: NSBitmapImageRep, x: ClosedRange<Int>, y: ClosedRange<Int>) -> Bool {
        func at(_ x: Int, _ y: Int) -> [CGFloat] {
            let color = rep.colorAt(x: x, y: y)?.usingColorSpace(.sRGB) ?? .magenta
            return [color.redComponent, color.greenComponent, color.blueComponent]
        }
        let background = at(rep.pixelsWide - 10, rep.pixelsHigh - 10)
        for column in x { for row in y where zip(at(column, row), background).map({ abs($0 - $1) }).reduce(0, +) > 0.05 { return true } }
        return false
    }

    private func store(_ result: Result<ProjectsProgress, Error>, capabilities: [String] = ["projectProgress"], reads: Bool = true) async -> ProjectsProgressStore {
        let store = ProjectsProgressStore(source: Source(result, capabilities: capabilities))
        if reads { await store.refresh(org: "acme") }
        return store
    }

    private func section(_ store: ProjectsProgressStore?) -> ProjectProgressSection {
        ProjectProgressSection(projects: Self.projects, teamName: { $0 }, progress: store, org: "acme", teams: ["app", "web"])
    }

    @Test("the bars, the picks, the teams cut, the rows while the node is asked, a failed read, and the list where the node has no progress")
    func states() async {
        let answered = await store(.success(Self.answer()))
        let cut = await store(.success(Self.answer(cut: ["app", "elsewhere"])))
        let failed = await store(.failure(NodeError.http(status: 500, message: "boom")))
        let loading = await store(.success(Self.answer()), reads: false)
        // `loading` has not read: it says the plain list. A store whose read is under way has an entry with nothing in it.
        let waiting = ProjectsProgressStore(source: Source(.failure(CancellationError())))
        await waiting.refresh(org: "acme")
        let old = await store(.success(Self.answer()), capabilities: ["tickets"])
        let rows = ProjectProgressRows.rows(of: Self.projects, answer: Self.answer())
        let cases: [(String, AnyView, Bool)] = [
            ("progress-bars", AnyView(section(answered)), true),
            ("progress-cut", AnyView(section(cut)), true),
            ("progress-picked-window", AnyView(ProjectProgressBars(rows: rows, answer: Self.answer(), cut: [], picked: .window(0))), true),
            ("progress-picked-stalled", AnyView(ProjectProgressBars(rows: rows, answer: Self.answer(), cut: [], picked: .stalled)), true),
            ("progress-loading", AnyView(section(waiting)), true),
            ("progress-failed", AnyView(section(failed)), true),
            ("progress-plain", AnyView(section(old)), true),
            ("progress-not-read-yet", AnyView(section(loading)), true),
        ]
        for scheme in schemes {
            for width in widths {
                for (name, view, _) in cases {
                    let rep = capture(name, view, scheme: scheme, width: width, height: 640)
                    #expect(isDrawn(rep, x: 16...(Int(width) - 16), y: 8...120), "\(name) at \(Int(width)) (\(scheme))")
                }
            }
        }
    }
}
#endif
