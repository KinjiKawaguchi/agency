#if canImport(SwiftUI) && os(macOS)
@testable import AgencyAPI
@testable import AgencyModel
import AgencyProtocol
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The priority row of a task's detail (agency#2208) drawn from made-up tasks, offscreen and never in an app: a priority of its own, one that follows the project's, deferred work, and a task
/// with none. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at; the checks only say that it is drawn.
@MainActor
@Suite("The priority row of a task, rendered", .serialized)
struct TaskPriorityCaptureTests {
    private final class Source: TicketsSource, @unchecked Sendable {
        let capabilities = ["tickets", "prioritize"]
        func me() async throws -> Me {
            try JSONDecoder().decode(Me.self, from: Data(#"{"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":false,"teams":[]}],"rootChanges":[]}"#.utf8))
        }
        func about() async throws -> About { About(capabilities: capabilities) }
        func orgTickets(org: String) async throws -> OrgTicketsAnswer { OrgTicketsAnswer(org: "acme", generatedAt: "2026-12-06T10:00:00Z", teams: [], unavailable: []) }
    }

    private struct NoSigner: DeskSigner {
        func sign(_ decision: PreparedDecision) async throws -> SignedDecision { throw SigningFailure.cancelled }
    }

    private struct NoSubmitter: DecisionSubmitter {
        func submit(_ decision: SignedDecision, org: String, team: String) async throws -> DecisionResult { DecisionResult(outcome: .applied, message: nil) }
    }

    private static func task(_ ref: String, own: TicketPriority?, effective: TicketPriority?, inProject: Bool) -> UnitTask {
        UnitTask(
            key: "app/\(ref)", team: "app",
            ticket: Ticket(ref: ref, title: "Task \(ref)", status: .next, priority: own, effectivePriority: effective, prioritizeWith: "target"),
            project: inProject ? ProjectRef(key: "app/E-1", title: "Forms") : nil
        )
    }

    /// Drawn in a window, where a menu is the button it is on a screen; `ImageRenderer` draws it as a placeholder.
    private static func draw<Content: View>(_ content: Content, scheme: ColorScheme) -> NSBitmapImageRep {
        let width: CGFloat = 390, height: CGFloat = 1620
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
            try? data.write(to: directory.appendingPathComponent("priority-row-\(scheme == .dark ? "dark" : "light").png"))
        }
        return rep
    }

    @Test("four tasks, light and dark")
    func drawn() async {
        let store = TicketsStore(source: Source(), signer: NoSigner(), outbox: DecisionOutbox(storage: MemoryOutboxStorage(), submitter: NoSubmitter()), retry: .never)
        await store.refresh()
        let tasks = [
            Self.task("T-1", own: .low, effective: .low, inProject: false),
            Self.task("T-2", own: nil, effective: .high, inProject: true),
            Self.task("T-3", own: .deferred, effective: .deferred, inProject: true),
            Self.task("T-4", own: nil, effective: nil, inProject: false),
        ]
        let schemes: [ColorScheme] = Snapshot.outputDirectory == nil ? [.light] : [.light, .dark]
        for scheme in schemes {
            let column = VStack(alignment: .leading, spacing: 0) {
                ForEach(tasks) { task in
                    UnitTaskDetailView(task: task, teamName: "App", unanswered: nil, priority: (org: "acme", store: store), onBack: {})
                    Divider()
                }
            }
            let rep = Self.draw(column, scheme: scheme)
            #expect(rep.pixelsWide > 0)
        }
    }
}
#endif
