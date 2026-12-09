#if canImport(SwiftUI) && os(macOS)
@testable import AgencyAPI
@testable import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The permissions of a member on their page (agency#2290) drawn offscreen from made-up data, on a phone and a Mac window's width (1100 points), light and dark: an agent, a person, and the viewer on the node that holds the root key.
/// With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at.
@MainActor
@Suite("The permissions of a member, rendered", .serialized)
struct MemberPermissionsCaptureTests {
    private let unit = ChartUnit(id: "dev", label: "Development", holds: ChartHolds(people: 1, agents: 1))

    private func hosted(_ name: String, kind: ChartMember.Kind, permissions: [MemberPermission], scheme: ColorScheme, width: CGFloat) -> NSBitmapImageRep {
        let member = ChartMember(id: "lead", label: "Lead", kind: kind, unit: "dev", team: "dev")
        let page = MemberPage(member: member, head: MemberPage.Head(word: .idle, since: nil), note: "", awaited: [], isStateAwaited: false, hasReading: true)
        let root = MemberPageView(page: page, backUnit: unit, talk: nil, onBack: {}, onTalk: { _ in }, now: nil, onOpenRequest: { _ in }, permissions: permissions)
            .frame(width: width, height: 300, alignment: .topLeading).background(scheme == .dark ? Color(white: 0.08) : Color.white)
        let host = NSHostingView(rootView: root)
        host.appearance = NSAppearance(named: scheme == .dark ? .darkAqua : .aqua)
        host.frame = CGRect(x: 0, y: 0, width: width, height: 300)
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

    @Test("an agent, a person and the viewer on the root's node: a phone's width and a Mac window's, light and dark")
    func drawn() {
        let member = ChartMember(id: "lead", label: "Lead", kind: .agent, unit: "dev", team: "dev")
        let cases: [(String, ChartMember.Kind, [MemberPermission])] = [
            ("permissions-agent", .agent, MemberPermissions.of(member, isViewer: false, isRootNode: false)),
            ("permissions-person", .person, MemberPermissions.of(ChartMember(id: "bob", label: "Bob", kind: .person, unit: "dev", team: "dev"), isViewer: false, isRootNode: true)),
            ("permissions-viewer", .person, MemberPermissions.of(ChartMember(id: "alice", label: "Alice", kind: .person, unit: "dev", team: "dev"), isViewer: true, isRootNode: true)),
        ]
        for scheme in [ColorScheme.light, .dark] {
            for width in [Snapshot.phoneWidth, 1100] {
                for (name, kind, lines) in cases { #expect(hosted(name, kind: kind, permissions: lines, scheme: scheme, width: width).pixelsWide > 0) }
            }
        }
    }
}
#endif
