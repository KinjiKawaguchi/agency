#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AgencyProtocol
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// Who may write to a team's agents on the 状態 tab (agency#3628), offscreen and never in an app: each state of the section, above 「いまの動き」, light and dark. With
/// `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at; the checks only say that something is drawn.
@MainActor
@Suite("The talk custody section, rendered", .serialized)
struct TalkCustodyCaptureTests {
    private struct Source: TalkCustodySource {
        var held: [String] = []
        var isDown = false

        func about() async throws -> About { About(capabilities: ["talkCustodyChanges"]) }
        func me() async throws -> Me {
            if isDown { throw NodeError.http(status: 503, message: "The node is not answering.") }
            let json = #"{"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":true,"teams":[]}],"rootChanges":[\#(held.joined(separator: ","))]}"#
            return try JSONDecoder().decode(Me.self, from: Data(json.utf8))
        }
        func setTalkCustody(org: String, team: String, custody: [Custody]) async throws -> TalkCustodyAnswer { throw NodeError.http(status: 503, message: nil) }
    }

    private func scope(_ source: Source, custody: [Custody]?, isRead: Bool = true, isFailed: Bool = false) async -> TalkCustodyScope {
        let store = TalkCustodyStore(source: source)
        if isRead { await store.refresh(org: "acme") }
        if isFailed { await store.send(org: "acme", team: "dev", letsBrowsers: true) }
        return TalkCustodyScope(store: store, org: "acme", team: "dev", custody: custody, onChartStale: {})
    }

    private func capture<Content: View>(_ name: String, _ content: Content, scheme: ColorScheme, width: CGFloat) -> NSBitmapImageRep {
        let size = NSSize(width: width, height: 520)
        let view = NSHostingView(rootView: content.frame(width: size.width, height: size.height).background(Color(nsColor: .windowBackgroundColor)))
        view.appearance = NSAppearance(named: scheme == .dark ? .darkAqua : .aqua)
        view.frame = NSRect(origin: .zero, size: size)
        let window = NSWindow(contentRect: view.frame, styleMask: [.borderless], backing: .buffered, defer: false)
        window.contentView = view
        view.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.3))
        let rep = view.bitmapImageRepForCachingDisplay(in: view.bounds)!
        view.cacheDisplay(in: view.bounds, to: rep)
        if let directory = ProcessInfo.processInfo.environment["AGENCY_SNAPSHOT_DIR"], let data = rep.representation(using: .png, properties: [:]) {
            try? data.write(to: URL(fileURLWithPath: directory).appendingPathComponent("\(name)-\(Int(width))-\(scheme == .dark ? "dark" : "light").png"))
        }
        return rep
    }

    private func isDrawn(_ rep: NSBitmapImageRep) -> Bool {
        func at(_ x: Int, _ y: Int) -> [CGFloat] {
            let color = rep.colorAt(x: x, y: y)?.usingColorSpace(.sRGB) ?? .magenta
            return [color.redComponent, color.greenComponent, color.blueComponent]
        }
        let background = at(rep.pixelsWide - 4, rep.pixelsHigh - 4)
        return stride(from: 0, to: rep.pixelsWide, by: 3).contains { column in
            stride(from: 0, to: rep.pixelsHigh / 2, by: 3).contains { row in zip(at(column, row), background).map { abs($0 - $1) }.reduce(0, +) > 0.05 }
        }
    }

    @Test("each state of the section: nothing decided, hardware only, browsers too, waiting for the signature, failed, loading and unreadable")
    func states() async {
        let waiting = #"{"id":"c1","org":"acme","what":"x","receivedAt":"2026-12-24T10:00:00Z","kind":"setTalkCustody","team":"dev","custody":["hardware","browser"]}"#
        let scopes: [(String, TalkCustodyScope)] = [
            ("undecided", await scope(Source(), custody: nil)),
            ("hardware", await scope(Source(), custody: [.hardware])),
            ("browsers", await scope(Source(), custody: [.hardware, .browser])),
            ("waiting", await scope(Source(held: [waiting]), custody: [.hardware])),
            ("busy", await scope(Source(), custody: [.hardware], isFailed: true)),
            ("loading", await scope(Source(), custody: nil, isRead: false)),
            ("unreadable", await scope(Source(isDown: true), custody: nil)),
        ]
        for scheme in [ColorScheme.light, .dark] {
            for width in [CGFloat(390), 760] {
                for (name, scope) in scopes {
                    let tab = UnitStateTab(participants: UnitParticipants.make(teams: []) { _ in nil }, custody: scope, onTryAgain: {})
                    #expect(isDrawn(capture("talk-custody-\(name)", tab, scheme: scheme, width: width)), "\(name) at \(Int(width)) (\(scheme))")
                }
            }
        }
    }
}
#endif
