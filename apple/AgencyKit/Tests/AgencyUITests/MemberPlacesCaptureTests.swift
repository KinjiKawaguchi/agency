#if canImport(SwiftUI) && os(macOS)
@testable import AgencyAPI
@testable import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The places of a member on their page (agency#2291) drawn offscreen from made-up data, on a phone and a Mac window's width (1100 points), light and dark: a member in one unit, and one who sits in a unit and heads it and another.
/// With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at.
@MainActor
@Suite("The places of a member, rendered", .serialized)
struct MemberPlacesCaptureTests {
    private let unit = ChartUnit(id: "dev", label: "Development", holds: ChartHolds(people: 1, agents: 1))

    private func hosted(_ name: String, places: [MemberPlace], scheme: ColorScheme, width: CGFloat) -> NSBitmapImageRep {
        let member = ChartMember(id: "lead", label: "Lead", kind: .agent, unit: "dev", team: "dev")
        let page = MemberPage(member: member, head: MemberPage.Head(word: .idle, since: nil), note: "", awaited: [], isStateAwaited: false, hasReading: true)
        let root = MemberPageView(page: page, backUnit: unit, talk: nil, onBack: {}, onTalk: { _ in }, now: nil, onOpenRequest: { _ in }, places: places)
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

    @Test("one unit, and a main unit with two heads: a phone's width and a wide one, light and dark")
    func drawn() {
        let one = [MemberPlace(unit: "dev", label: "Development", tags: [])]
        let several = [
            MemberPlace(unit: "dev", label: "Development", tags: [Ja.UnitPerson.Where.main, Ja.UnitPerson.Where.head]),
            MemberPlace(unit: "web", label: "Web", tags: [Ja.UnitPerson.Where.also, Ja.UnitPerson.Where.head]),
        ]
        for scheme in [ColorScheme.light, .dark] {
            for width in [Snapshot.phoneWidth, 1100] {
                #expect(hosted("places-one", places: one, scheme: scheme, width: width).pixelsWide > 0)
                #expect(hosted("places-several", places: several, scheme: scheme, width: width).pixelsWide > 0)
            }
        }
    }
}
#endif
