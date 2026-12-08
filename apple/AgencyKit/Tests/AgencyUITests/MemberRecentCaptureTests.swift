#if canImport(SwiftUI) && os(macOS)
@testable import AgencyAPI
@testable import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The recent activity of a member on their page (agency#2288) drawn offscreen from made-up data, on a phone and a Mac window's width (1100 points), light and dark: a list of every kind of event
/// in one team and in two, the wait while the teams are read, nothing that moved, a team that could not be read, and no team to read. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at.
@MainActor
@Suite("The recent activity of a member, rendered", .serialized)
struct MemberRecentCaptureTests {
    private let now = ISO8601DateFormatter().date(from: "2026-11-24T12:00:00Z")!
    private let unit = ChartUnit(id: "dev", label: "Development", holds: ChartHolds(people: 1, agents: 1))
    private let app = UnitTeam(org: "acme", team: "app", label: "App")
    private let docs = UnitTeam(org: "acme", team: "docs", label: "Docs")

    private func instant(minutesAgo: Int) -> Instant {
        let date = now.addingTimeInterval(TimeInterval(-minutesAgo * 60))
        return try! JSONDecoder().decode(Instant.self, from: Data("\"\(ISO8601DateFormatter().string(from: date))\"".utf8))
    }

    private func said(_ id: String, _ minutesAgo: Int, team: String = "app", _ kind: ActivityEvent.Kind) -> TaggedActivity {
        TaggedActivity(org: "acme", team: team, event: ActivityEvent(id: id, at: instant(minutesAgo: minutesAgo), kind: kind))
    }

    private var events: [TaggedActivity] {
        [
            said("m1", 4, .message(from: "lead-rt", to: "dev-rt", summary: "Review the release notes")),
            said("m2", 19, .message(from: "dev-rt", to: "lead-rt", summary: "")),
            said("a1", 33, team: "docs", .itemAdded(ref: "docs#12", title: "Write the install page", assignee: "lead-rt", epic: nil)),
            said("s1", 47, .statusChanged(ref: "app#7", title: "Sign the build", from: .next, to: .inProgress, epic: nil)),
            said("p1", 95, .prOpened(ref: "app#31", title: "Keep the draft", by: "lead-rt", issue: nil, epic: nil)),
            said("p2", 180, .prMerged(ref: "app#30", title: "Name the unit in the title", by: "lead-rt", issue: nil, epic: nil, leadSeconds: nil)),
        ]
    }

    private func section(teams: [UnitTeam], failing: [String] = [], pending: [String] = [], events: [TaggedActivity]) -> MemberRecent.Section {
        let page = MemberPage(
            member: ChartMember(id: "lead", label: "Lead", kind: .agent, unit: "dev", team: "dev"), head: MemberPage.Head(word: .idle, since: nil), note: "", awaited: [], isStateAwaited: false,
            hasReading: true, names: ["acme/app": "lead-rt", "acme/docs": "lead-rt"]
        )
        return MemberRecent.section(
            of: page, teams: teams, stream: MemberRecent.Stream(events: events, failing: failing, unreported: [], pending: pending), held: MemberRecent.Held(refs: ["app#7"], isReading: false), now: now
        )
    }

    private func hosted(_ name: String, _ recent: MemberRecent.Section, scheme: ColorScheme, width: CGFloat) -> NSBitmapImageRep {
        let member = ChartMember(id: "lead", label: "Lead", kind: .agent, unit: "dev", team: "dev")
        let page = MemberPage(member: member, head: MemberPage.Head(word: .idle, since: nil), note: "", awaited: [], isStateAwaited: false, hasReading: true)
        let root = MemberPageView(page: page, backUnit: unit, talk: nil, onBack: {}, onTalk: { _ in }, now: nil, onOpenRequest: { _ in }, recent: recent)
            .frame(width: width, height: 560, alignment: .topLeading).background(scheme == .dark ? Color(white: 0.08) : Color.white)
        let host = NSHostingView(rootView: root)
        host.appearance = NSAppearance(named: scheme == .dark ? .darkAqua : .aqua)
        host.frame = CGRect(x: 0, y: 0, width: width, height: 560)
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

    @Test("a list in one team and in two, the wait, nothing, a team that could not be read, and no team: a phone's width and a Mac window's, light and dark")
    func drawn() {
        let cases: [(String, MemberRecent.Section)] = [
            ("recent-one-team", section(teams: [app], events: events.filter { $0.team == "app" })),
            ("recent-two-teams", section(teams: [app, docs], events: events)),
            ("recent-awaited", section(teams: [app], pending: ["acme/app"], events: [])),
            ("recent-empty", section(teams: [app], events: [])),
            ("recent-unread", section(teams: [app, docs], failing: ["acme/docs"], events: events.filter { $0.team == "app" })),
            ("recent-no-team", section(teams: [], events: [])),
        ]
        for scheme in [ColorScheme.light, .dark] {
            for width in [Snapshot.phoneWidth, 1100] {
                for (name, recent) in cases { #expect(hosted(name, recent, scheme: scheme, width: width).pixelsWide > 0) }
            }
        }
    }

    @Test("the model gives the rows the screen draws: newest first, the held task's move among them, the other team tagged")
    func rowsDrawn() {
        guard case .known(let rows, _, _) = section(teams: [app, docs], events: events) else {
            Issue.record("the events are shown")
            return
        }
        #expect(rows.map(\.id) == ["acme/app/m1", "acme/app/m2", "acme/docs/a1", "acme/app/s1", "acme/app/p1", "acme/app/p2"])
        #expect(rows.map(\.team) == ["App", "App", "Docs", "App", "App", "App"])
    }
}
#endif
