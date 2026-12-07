#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The page of a member drawn offscreen (agency#2254), on a phone and wide, light and dark: an agent that works since a time, a person who waits for the viewer's answer (the request is a
/// link, and the rest are counted), a member the chart does not have, and a state still being read, which is a bar. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at.
@MainActor
@Suite("The page of a member, rendered", .serialized)
struct MemberPageSnapshotTests {
    private static let schemes: [ColorScheme] = [.light, .dark]
    private static let widths: [CGFloat] = [Snapshot.phoneWidth, 720]

    private let unit = ChartUnit(id: "app", label: "App", holds: ChartHolds(people: 1, agents: 1))
    private let lead = ChartMember(id: "lead", label: "Lead", kind: .agent, unit: "app", team: "app")

    private func page(_ member: ChartMember, head: MemberPage.Head?, note: String = "", awaited: [AwaitedRequest] = [], isAwaited: Bool = false) -> MemberPage {
        MemberPage(member: member, head: head, note: note, awaited: awaited, isStateAwaited: isAwaited, hasReading: head != nil)
    }

    /// The page in a hosted window (a ScrollView is not drawn by `ImageRenderer`), and the picture of it.
    private func hosted(_ name: String, _ page: MemberPage?, now: MemberNow? = nil, held: HeldSection = .hidden, scheme: ColorScheme, width: CGFloat) -> NSBitmapImageRep {
        let root = MemberPageView(page: page, backUnit: unit, talk: nil, onBack: {}, onTalk: { _ in }, now: now, onOpenRequest: { _ in }, held: held)
            .frame(width: width, height: 340, alignment: .topLeading).background(scheme == .dark ? Color(white: 0.08) : Color.white)
        let host = NSHostingView(rootView: root)
        host.appearance = NSAppearance(named: scheme == .dark ? .darkAqua : .aqua)
        host.frame = CGRect(x: 0, y: 0, width: width, height: 340)
        let window = NSWindow(contentRect: host.frame, styleMask: [.borderless], backing: .buffered, defer: true)
        window.appearance = host.appearance
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.3))
        host.layoutSubtreeIfNeeded()
        let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) ?? NSBitmapImageRep()
        host.cacheDisplay(in: host.bounds, to: rep)
        if let directory = Snapshot.outputDirectory, let data = rep.representation(using: .png, properties: [:]) {
            try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            let sized = width == Snapshot.phoneWidth ? name : "\(name)-\(Int(width))"
            try? data.write(to: directory.appendingPathComponent("\(sized)-\(scheme == .dark ? "dark" : "light").png"))
        }
        return rep
    }

    /// Whether anything other than the panel's own colour is drawn in the top rows: the way back, the name, the kind.
    private func isDrawn(_ rep: NSBitmapImageRep, rows: Int = 200) -> Bool {
        let background = rep.colorAt(x: rep.pixelsWide - 5, y: rep.pixelsHigh - 5)?.usingColorSpace(.sRGB)
        for x in stride(from: 0, to: min(rep.pixelsWide, 600), by: 2) {
            for y in 0..<min(rep.pixelsHigh, rows) {
                guard let color = rep.colorAt(x: x, y: y)?.usingColorSpace(.sRGB), let background else { continue }
                if abs(color.redComponent - background.redComponent) + abs(color.greenComponent - background.greenComponent) + abs(color.blueComponent - background.blueComponent) > 0.1 { return true }
            }
        }
        return false
    }

    private func request(_ id: String, _ title: String) -> AwaitedRequest { AwaitedRequest(org: "acme", team: "app", request: id, title: title) }

    @Test("a working agent, a person who waits for the viewer's answer, a member the chart lacks and a state being read are each drawn, light and dark, on a phone and wide")
    func drawn() {
        let at = Date(timeIntervalSince1970: 1_796_000_000)
        let waits = page(
            ChartMember(id: "bob", label: "Bob", kind: .person, unit: "app", team: "app"), head: MemberPage.Head(word: .needsYou, since: nil),
            awaited: [request("r-1", "Which database should the app use in production?"), request("r-2", "Drop the old export?")]
        )
        let cases: [(String, MemberPage?)] = [
            ("member-working", page(lead, head: MemberPage.Head(word: .working, since: at), note: "Reviewing app#12")),
            ("member-needs-you", waits),
            ("member-missing", nil),
            ("member-awaited", page(lead, head: nil, isAwaited: true)),
        ]
        for scheme in Self.schemes {
            for width in Self.widths {
                for (name, member) in cases {
                    #expect(isDrawn(hosted(name, member, scheme: scheme, width: width)), "\(name) is drawn (\(scheme), \(Int(width)))")
                }
            }
        }
    }

    @Test("the viewer's own page says what waits for their answer, by team, with the way to the inbox; a loading read is a bar; a member with no state says why")
    func now() {
        let owner = ChartMember(id: "alice", label: "Alice", kind: .person, unit: "app", team: "app")
        let own = page(owner, head: MemberPage.Head(word: .idle, since: nil))
        let known = WaitingOnYou.known(perTeam: [.init(team: "App", count: 2), .init(team: "Docs", count: 1)], unread: ["Site"])
        let cases: [(String, MemberPage, MemberNow)] = [
            ("now-waiting", own, MemberNow(isViewer: true, waiting: known, unknown: nil)),
            ("now-none", own, MemberNow(isViewer: true, waiting: .known(perTeam: [], unread: []), unknown: nil)),
            ("now-loading", own, MemberNow(isViewer: true, waiting: .loading, unknown: nil)),
            ("now-unreadable", page(lead, head: nil), MemberNow(isViewer: false, waiting: nil, unknown: .unreadable)),
            ("now-team-failed", page(lead, head: nil), MemberNow(isViewer: false, waiting: nil, unknown: .teamFailed)),
        ]
        for scheme in Self.schemes {
            for width in Self.widths {
                for (name, member, now) in cases {
                    #expect(isDrawn(hosted(name, member, now: now, scheme: scheme, width: width), rows: 300), "\(name) is drawn (\(scheme), \(Int(width)))")
                }
            }
        }
    }

    private func ticket(_ ref: String, _ title: String, _ status: String) -> String {
        #"{"ref":"\#(ref)","title":"\#(title)","status":"\#(status)","assignee":"lead-rt","pullRequests":[]}"#
    }

    private func held() -> HeldTasks {
        let epic = String(ticket("E-1", "Epic: The export", "inProgress").dropLast()) + #","children":[\#(ticket("T-1", "feat(export): stream the archive", "inProgress")),\#(ticket("T-2", "Write the migration", "next"))]}"#
        let json = #"{"org":"acme","team":"app","generatedAt":"2026-12-02T12:00:00Z","epics":[\#(epic)],"withoutEpic":[\#(ticket("T-3", "Fix the nightly job", "release")),\#(ticket("T-4", "Old idea", "backlog"))]}"#
        let team = try! JSONDecoder().decode(TeamTickets.self, from: Data(json.utf8))
        return HeldTasks.of(OrgTicketsAnswer(org: "acme", generatedAt: "2026-12-02T12:00:00Z", teams: [team], unavailable: []), names: ["acme/app": "lead-rt"])
    }

    @Test("the tasks a member holds: by project and state with the backlog counted, and each of its other states, light and dark, on a phone and wide")
    func heldSections() {
        let page = page(lead, head: MemberPage.Head(word: .working, since: nil))
        let cases: [(String, HeldSection)] = [
            ("held-known", .known(held(), unread: ["Site"])),
            ("held-empty", .known(HeldTasks(groups: [], backlog: [], unread: []), unread: [])),
            ("held-unnamed", .unnamed(isAgent: true, unread: [])),
            ("held-awaited", .awaited),
            ("held-failed", .failed("HTTP 502")),
        ]
        for scheme in Self.schemes {
            for width in Self.widths {
                for (name, section) in cases {
                    #expect(isDrawn(hosted(name, page, held: section, scheme: scheme, width: width), rows: 300), "\(name) is drawn (\(scheme), \(Int(width)))")
                }
            }
        }
    }
}
#endif
