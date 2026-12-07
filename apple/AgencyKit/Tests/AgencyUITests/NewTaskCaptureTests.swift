#if canImport(SwiftUI) && os(macOS)
@testable import AgencyAPI
import AgencyModel
import AgencyProtocol
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The new task's sheet and its action in the head of a unit's page drawn from made-up teams (agency#3017), offscreen and never in an app: light and dark, on a phone and at a wide width.
/// With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at; the checks only say that it is drawn.
@MainActor
@Suite("The new task, rendered", .serialized)
struct NewTaskCaptureTests {
    private final class Source: TicketsSource, @unchecked Sendable {
        let answer: OrgTicketsAnswer
        let capabilities: [String]
        init(_ answer: OrgTicketsAnswer, capabilities: [String]) { (self.answer, self.capabilities) = (answer, capabilities) }
        func me() async throws -> Me {
            try JSONDecoder().decode(Me.self, from: Data(#"{"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":false,"teams":[]}],"rootChanges":[]}"#.utf8))
        }
        func about() async throws -> About { About(capabilities: capabilities) }
        func orgTickets(org: String) async throws -> OrgTicketsAnswer { answer }
    }

    private struct NoSigner: DeskSigner {
        func sign(_ decision: PreparedDecision) async throws -> SignedDecision { throw SigningFailure.cancelled }
    }

    private struct NoSubmitter: DecisionSubmitter {
        func submit(_ decision: SignedDecision, org: String, team: String) async throws -> DecisionResult { DecisionResult(outcome: .applied, message: nil) }
    }

    private static let tree = UnitTree(units: [
        ChartUnit(id: "dev", label: "Dev", team: ChartTeam(node: "https://node.example"), holds: ChartHolds(people: 1, agents: 2)),
    ])

    private static func team(_ id: String, createWith: String?, projects: [(String, String?)] = []) -> TeamTickets {
        TeamTickets(
            org: "acme", team: id, generatedAt: "2026-12-06T10:00:00Z",
            epics: projects.map { TicketEpic(ticket: Ticket(ref: $0.0, title: "Epic: \($0.0) forms", status: .inProgress), children: [], createWith: $0.1) }, withoutEpic: [], createWith: createWith
        )
    }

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

    private func isDrawn(_ rep: NSBitmapImageRep, x: ClosedRange<Int>, y: ClosedRange<Int>) -> Bool {
        func at(_ x: Int, _ y: Int) -> [CGFloat] {
            let color = rep.colorAt(x: x, y: y)?.usingColorSpace(.sRGB) ?? .magenta
            return [color.redComponent, color.greenComponent, color.blueComponent]
        }
        let background = at(rep.pixelsWide - 10, rep.pixelsHigh - 10)
        for column in x { for row in y where zip(at(column, row), background).map({ abs($0 - $1) }).reduce(0, +) > 0.05 { return true } }
        return false
    }

    private func store(_ teams: [TeamTickets], capabilities: [String] = ["tickets", "createTicket"], reads: Bool = true) async -> TicketsStore {
        let answer = OrgTicketsAnswer(org: "acme", generatedAt: "2026-12-06T10:00:00Z", teams: teams, unavailable: [])
        let store = TicketsStore(source: Source(answer, capabilities: capabilities), signer: NoSigner(), outbox: DecisionOutbox(storage: MemoryOutboxStorage(), submitter: NoSubmitter()), retry: .never)
        if reads { await store.refresh() }
        return store
    }

    private func sheet(_ teams: [NewTask.Team], title: String = "", failure: String? = nil, isSending: Bool = false) -> NewTaskSheet {
        NewTaskSheet(teams: teams, teamName: { $0.uppercased() }, title: title, failure: failure, isSending: isSending, onCreate: { _, _, _, _ in }, onCancel: {})
    }

    @Test("the sheet: one team with projects, one with none, two teams, a title that is too long, a title that hides text, a request being sent, and a refusal")
    func sheets() {
        let withProjects = [NewTask.Team(team: "dev", places: [NewTask.Place(target: "dev"), NewTask.Place(target: "dev#1", project: "dev#1 forms")])]
        let own = [NewTask.Team(team: "dev", places: [NewTask.Place(target: "dev")])]
        let two = withProjects + [NewTask.Team(team: "ops", places: [NewTask.Place(target: "ops")])]
        let cases: [(String, NewTaskSheet)] = [
            ("new-task-projects", sheet(withProjects, title: "Fix the sign-in link")), ("new-task-empty", sheet(own)),
            ("new-task-two-teams", sheet(two, title: "Rotate the keys")), ("new-task-long", sheet(own, title: String(repeating: "題", count: 201))),
            ("new-task-hidden", sheet(own, title: "two\nlines")), ("new-task-sending", sheet(own, title: "Fix the link", isSending: true)),
            ("new-task-failed", sheet(own, title: "Fix the link", failure: Ja.NewTask.refusal(status: 403))),
        ]
        for scheme in schemes {
            for width in widths {
                for (name, view) in cases {
                    let rep = capture(name, view, scheme: scheme, width: width, height: 520)
                    #expect(isDrawn(rep, x: 16...(Int(width) - 16), y: 16...200), "\(name) at \(Int(width)) (\(scheme))")
                }
            }
        }
    }

    @Test("the head of a unit's page holds the action in a group named for the unit, only once the tasks are read, the node takes the kind, and a team gave a place")
    func head() async {
        let offered = await store([Self.team("dev", createWith: "dev", projects: [("dev#1", "dev#1")])])
        let notRead = await store([Self.team("dev", createWith: "dev")], reads: false)
        let oldNode = await store([Self.team("dev", createWith: "dev")], capabilities: ["tickets"])
        let noPlace = await store([Self.team("dev", createWith: nil)])
        let cases: [(String, TicketsStore, Bool)] = [("new-task-head", offered, true), ("new-task-head-not-read", notRead, false), ("new-task-head-old-node", oldNode, false), ("new-task-head-no-place", noPlace, false)]
        for scheme in schemes {
            for width in widths {
                for (name, tickets, isShown) in cases {
                    let page = UnitPageView(
                        unit: Self.tree.units["dev"], head: nil, access: { _ in .available }, requested: .constant(.tasks),
                        actions: { one in NewTaskHeadAction(tickets: tickets, org: "acme", unit: one.id, tree: Self.tree) }, frame: { _ in Color.clear }
                    )
                    let rep = capture(name, page, scheme: scheme, width: width, height: 160)
                    #expect(isDrawn(rep, x: 16...(Int(width) - 16), y: 8...60), "\(name) at \(Int(width)) (\(scheme)): the unit's name is drawn")
                    #expect(isDrawn(rep, x: (Int(width) - 70)...(Int(width) - 16), y: 4...36) == isShown, "\(name) at \(Int(width)) (\(scheme)): the action is \(isShown ? "" : "not ")drawn")
                }
            }
        }
    }
}
#endif
