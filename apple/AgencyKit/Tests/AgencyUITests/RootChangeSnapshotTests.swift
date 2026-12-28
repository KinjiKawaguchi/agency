#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AgencyProtocol
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The item for what waits for the root key's signature, drawn at phone width. The rule checked is the owner's: nothing is wider
/// than the screen, even with a long member name, an unbroken id and several changes. With `AGENCY_SNAPSHOT_DIR` set, each
/// test leaves a PNG to look at.
@MainActor
@Suite("Root change renderings", .serialized)
struct RootChangeSnapshotTests {
    private func notice(_ changes: [String]) -> RootChangeNotice {
        let json = #"{"account":{"id":"alice","label":"A","fingerprint":"f"},"funding":[],"orgs":[{"id":"acme","label":"アクミ","isRoot":true,"teams":[]}],"rootChanges":[\#(changes.joined(separator: ","))]}"#
        return RootChangeNotice(me: try! JSONDecoder().decode(Me.self, from: Data(json.utf8)))!
    }

    private func change(_ fields: String, org: String = "acme") -> String {
        #"{"id":"c\#(fields.count)","org":"\#(org)","receivedAt":"2026-11-26T09:00:00Z"\#(fields)}"#
    }

    @Test("one change, several kinds with a long name, and the node's own words for a kind the app does not know")
    func drawn() {
        let now = Timestamp.date(from: "2026-11-26T12:00:00Z")!
        let one = notice([change(#","kind":"addMember","member":"carol","label":"Carol""#)])
        let many = notice([
            change(#","kind":"addDevice","member":"bob","label":"iPhone 17 Pro, the one in the drawer""#),
            change(#","kind":"removeDevice","member":"bob","device":"\#(UIFixtures.unbrokenID)""#),
            change(#","kind":"renameDevice","member":"bob","label":"Work phone, the one with the cracked screen","device":"d-71857d1d2d3d""#),
            change(#","what":"add member carol (Carol)","kind":"somethingNew""#, org: UIFixtures.unbrokenID),
        ])
        for scheme in [ColorScheme.light, .dark] {
            let view = VStack(alignment: .leading, spacing: 12) { ForEach(one.items + many.items) { SignatureCard(item: $0, now: now) } }
            let result = Snapshot.capture("root-changes", view, scheme: scheme)
            #expect(!result.png.isEmpty)
            #expect(result.size.width == Snapshot.phoneWidth, "\(result.size.width) points wide, the screen is \(Snapshot.phoneWidth)")
        }
    }

    /// A change of one paragraph: a line break in the node's words is shown as `?`, so that the length alone decides the height.
    private func item(changes: Int) -> RootChangeNotice.Item {
        let what = (1...changes).map { "change number \($0)" }.joined(separator: ", ")
        return notice([change(#","what":"\#(what)","kind":"somethingNew""#)]).items[0]
    }

    @Test("on the Mac, what a card opens is a sheet wide and tall enough to read, however long the change is")
    func macSheet() throws {
        let now = Timestamp.date(from: "2026-11-26T12:00:00Z")!
        let host = NSHostingView(rootView: RootChangeSheet(item: item(changes: 30), now: now, onClose: {}).background(Color.white))
        host.appearance = NSAppearance(named: .aqua)
        let size = host.fittingSize
        #expect(size.width == 420, "\(size.width) points wide")
        #expect(size.height >= 420, "\(size.height) points tall")
        host.frame = CGRect(origin: .zero, size: size)
        let window = NSWindow(contentRect: host.frame, styleMask: [.borderless], backing: .buffered, defer: true)
        window.appearance = host.appearance
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.4))
        let rep = try #require(host.bitmapImageRepForCachingDisplay(in: host.bounds))
        host.cacheDisplay(in: host.bounds, to: rep)
        if let directory = Snapshot.outputDirectory, let data = rep.representation(using: .png, properties: [:]) {
            try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            try data.write(to: directory.appendingPathComponent("root-change-mac-sheet-light.png"))
        }
    }

    @Test("what a card opens says the whole change: it grows with every change listed, where the card stops at two lines")
    func whole() {
        let now = Timestamp.date(from: "2026-11-26T12:00:00Z")!
        func opened(_ changes: Int) -> CGFloat {
            Snapshot.capture("root-change-opened-\(changes)", RootChangeContent(item: item(changes: changes), now: now, onClose: {})).size.height
        }
        func card(_ changes: Int) -> CGFloat { Snapshot.render(SignatureCard(item: item(changes: changes), now: now)).size.height }

        #expect(card(30) == card(8), "the card stays short")
        #expect(opened(30) - opened(8) > 100, "\(opened(30) - opened(8)) points more for 22 more changes")
    }
}
#endif
