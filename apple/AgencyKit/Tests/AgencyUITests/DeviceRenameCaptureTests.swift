#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The devices list with its rename buttons, what is said of a rename, and the field that asks for the name, drawn from made-up devices at an iPhone's, an iPad's and a Mac window's
/// width, light and dark. With `AGENCY_SNAPSHOT_DIR` set, each test leaves a PNG to look at; the checks say that it is drawn and that it never widens the screen.
@MainActor
@Suite("Device rename renderings", .serialized)
struct DeviceRenameCaptureTests {
    private let widths: [CGFloat] = [Snapshot.phoneWidth, 820, 1100]

    private func device(_ id: String, _ key: String, _ label: String) -> String {
        #"{"addedAt":"2026-11-24T12:00:00Z","id":"\#(id)","label":"\#(label)","publicKey":"\#(key)"}"#
    }

    private func list(_ orgs: [(String, [String])]) -> DeviceList {
        let body = orgs.map { #"{"org":"\#($0.0)","devices":[\#($0.1.joined(separator: ","))]}"# }.joined(separator: ",")
        return try! JSONDecoder().decode(DeviceList.self, from: Data(#"{"orgs":[\#(body)],"requests":[]}"#.utf8))
    }

    private var devices: DeviceList {
        let own = device("d-own000000001", "own-key", "iPhone of Erin")
        let old = device("d-old000000002", "old-key", "Old phone")
        let long = device("d-long00000003", "long-key", UIFixtures.longJapaneseTitle)
        return list([("acme", [own, old, long]), ("beta", [own, device("d-old000000002", "old-key", "Phone"), long])])
    }

    private func support(_ list: DeviceList, renaming: Set<String> = [], lines: [String: [String]] = [:], failures: [String: String] = [:]) -> RenameSupport {
        RenameSupport(
            plan: { DeviceRenamePlan(for: $0.publicKey, in: list, ownKey: "own-key", typed: $1) }, renaming: renaming, lines: { lines[$0.id] ?? [] },
            failures: failures, onRename: { _, _ in }
        )
    }

    private func expectFits(_ result: Snapshot.Result, _ name: String, width: CGFloat) {
        #expect(!result.png.isEmpty, "\(name) was not drawn")
        #expect(result.size.width == width, "\(name) is \(result.size.width) points wide, the screen is \(width)")
    }

    @Test("the list with a rename button for each device, one being saved, what the root's node holds, a failure, and orgs that give different names")
    func list() {
        let list = devices
        let rows = DeviceFacts.rows(list, ownKey: "own-key")
        let old = "d-old000000002", long = "d-long00000003"
        let states: [(String, RenameSupport)] = [
            ("device-rename-buttons", support(list)),
            ("device-rename-saving", support(list, renaming: [old])),
            ("device-rename-held", support(list, lines: [old: [
                Ja.Devices.Rename.pendingRoot(command: RootChangeNotice.command), Ja.Devices.Rename.stillOld("acme、beta"),
            ]])),
            ("device-rename-failed", support(list, lines: [old: [Ja.Devices.Rename.failedIn("beta", reason: "ノードが受け付けませんでした: 「no such device」"), Ja.Devices.Rename.stillOld("beta")]], failures: [long: Ja.Devices.Rename.failed("HTTP 502")])),
            ("device-rename-apart", support(list, lines: [old: [Ja.Devices.Rename.apart([("Old phone", "acme"), ("Phone", "beta")])]])),
        ]
        for (name, rename) in states {
            for scheme in [ColorScheme.light, .dark] {
                for width in widths {
                    expectFits(Snapshot.capture(name, YourDevicesCard(rows: rows, now: Date(), rename: rename).padding(Theme.gutter), scheme: scheme, width: width), name, width: width)
                }
            }
        }
    }

    @Test("a device this app is not added beside offers no button and says so")
    func notAdded() {
        let list = list([("acme", [device("d-own000000001", "own-key", "iPhone of Erin"), device("d-old000000002", "old-key", "Old phone")]), ("beta", [device("d-old000000002", "old-key", "Old phone"), device("d-x", "x-key", "Laptop")])])
        let rows = DeviceFacts.rows(list, ownKey: "own-key")
        let laptop = rows.first { $0.id == "d-x" }!
        let rename = support(list, lines: [laptop.id: [Ja.Devices.Rename.notAddedIn("beta")]])
        #expect(rename.plan(laptop, "")?.canSign == false)
        for scheme in [ColorScheme.light, .dark] {
            expectFits(Snapshot.capture("device-rename-not-added", YourDevicesCard(rows: rows, now: Date(), rename: rename).padding(Theme.gutter), scheme: scheme), "not added", width: Snapshot.phoneWidth)
        }
    }

    @Test("the field with the name: as it opens, with a name that is too long, and with none")
    func sheet() {
        let list = devices
        let rows = DeviceFacts.rows(list, ownKey: "own-key")
        let old = rows.first { $0.id == "d-old000000002" }!
        func row(labelled label: String) -> DeviceFacts.Row {
            DeviceFacts.rows(self.list([("acme", [device("d-own000000001", "own-key", "iPhone of Erin"), device("d-old000000002", "old-key", label)])]), ownKey: "own-key").first { $0.id == "d-old000000002" }!
        }
        let longRow = row(labelled: String(repeating: "a", count: 81)), emptyRow = row(labelled: "")
        for (name, row) in [("device-rename-sheet", old), ("device-rename-sheet-long", longRow), ("device-rename-sheet-empty", emptyRow)] {
            for scheme in [ColorScheme.light, .dark] {
                for width in widths {
                    let sheet = RenameSheet(row: row, plan: { DeviceRenamePlan(for: row.publicKey, in: list, ownKey: "own-key", typed: $0) }, onSave: { _ in }, onCancel: {})
                    let drawn = hosted(name, sheet.roundControls(), scheme: scheme, width: width)
                    #expect(drawn.pixelsWide > 0 && drawn.pixelsHigh > 0, "\(name) was not drawn")
                }
            }
        }
    }

    /// The sheet in a window of its own, drawn the way the system draws a field: `ImageRenderer` stands a placeholder in for it.
    private func hosted<Content: View>(_ name: String, _ content: Content, scheme: ColorScheme, width: CGFloat) -> NSBitmapImageRep {
        let height: CGFloat = 340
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
}
#endif
