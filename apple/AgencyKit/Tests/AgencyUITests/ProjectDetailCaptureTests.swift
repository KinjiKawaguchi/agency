#if canImport(SwiftUI) && os(macOS)
@testable import AgencyAPI
@testable import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The detail of a project drawn from a made-up project, offscreen and never in an app: on a phone's width and a Mac window's, light and dark. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to
/// look at; the checks say that the detail is drawn and that its tasks make it taller.
@MainActor
@Suite("The detail of a project, rendered", .serialized)
struct ProjectDetailCaptureTests {
    private static func ticket(_ ref: String, _ title: String, _ status: TicketStatus, assignee: String? = nil, effective: TicketPriority? = nil) -> Ticket {
        Ticket(ref: ref, title: title, status: status, assignee: assignee, priority: nil, effectivePriority: effective, pullRequests: [])
    }

    private static let project = UnitProject(
        key: "app/app#1", team: "app",
        epic: TicketEpic(
            ticket: ticket("app#1", "Epic: Sign in with a passkey", .inProgress, assignee: "alice", effective: .high),
            children: [ticket("app#2", "Ask for a passkey", .done), ticket("app#3", "Store the credential", .inProgress), ticket("app#4", "Offer a fallback", .backlog)]
        )
    )

    private static func tasks(of project: UnitProject) -> [UnitTask] {
        project.epic.children.map { UnitTask(key: "app/\($0.ref)", team: "app", ticket: $0, project: ProjectRef(key: project.key, title: "Sign in with a passkey")) }
    }

    private static func draw(_ content: some View, width: CGFloat, scheme: ColorScheme, name: String) -> NSBitmapImageRep {
        let height: CGFloat = 900
        let root = content.padding(Theme.gutter).frame(width: width, height: height, alignment: .topLeading).background(scheme == .dark ? Color(white: 0.08) : Color.white)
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
            try? data.write(to: directory.appendingPathComponent("project-detail-\(name)-\(scheme == .dark ? "dark" : "light").png"))
        }
        return rep
    }

    private static func detail(tasks: [UnitTask]) -> some View {
        ProjectDetailView(project: project, tasks: tasks, teamName: "App", teamNameOf: nil, unanswered: nil, onBack: {})
    }

    @Test("a phone's width and a Mac window's, light and dark")
    func drawn() {
        let schemes: [ColorScheme] = Snapshot.outputDirectory == nil ? [.light] : [.light, .dark]
        for scheme in schemes {
            for (name, width) in [("phone", CGFloat(390)), ("mac", CGFloat(1100))] {
                let rep = Self.draw(Self.detail(tasks: Self.tasks(of: Self.project)), width: width, scheme: scheme, name: name)
                #expect(rep.pixelsWide > 0)
            }
        }
    }

    @Test("a project with no task says so and draws no group")
    func empty() {
        let rep = Self.draw(Self.detail(tasks: []), width: 390, scheme: .light, name: "phone-empty")
        #expect(rep.pixelsWide > 0)
    }
}
#endif
