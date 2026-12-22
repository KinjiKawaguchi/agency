#if canImport(SwiftUI) && os(macOS)
import AppKit
import AgencyAPI
import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

private final class NoSource: UnitPluginsSource, @unchecked Sendable {
    func about() async throws -> About { About(capabilities: ["plugins"]) }
    func plugins() async throws -> PluginList { throw NodeError.http(status: 500, message: nil) }
    func orgPlugins(org: String) async throws -> OrgPlugins { throw NodeError.http(status: 500, message: nil) }
    func unitPlugins(org: String, unit: String) async throws -> UnitPlugins { throw NodeError.http(status: 500, message: nil) }
    func attachPlugin(org: String, unit: String, plugin: String, input: PluginAttachInput) async throws -> PluginAttachment { throw NodeError.http(status: 500, message: nil) }
    func detachPlugin(org: String, unit: String, plugin: String) async throws {}
}

/// The 「守る決まり」 part of a plugin's settings sheet (agency#3778), drawn offscreen from made-up data: a rule with a limit of the owner's own, a duration, and one the owner has not decided
/// (with the plugin's own limit as the hint), and one with a figure that is not taken. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at.
@MainActor
@Suite("The limits of a plugin's rules, rendered", .serialized)
struct RuleLimitsSnapshotTests {
    private static func panel() throws -> Panel {
        let rules = #"""
        [{"rule":"open","label":"開いている警告","kind":"atMost","unit":"count","state":"ok","measure":"2","limit":"3"},
         {"rule":"age","label":"更新の遅れ","kind":"atMost","unit":"seconds","state":"ok","measure":"3600","limit":"172800"},
         {"rule":"cover","label":"テストの網羅率","kind":"atLeast","unit":"percent","state":"ok","measure":"96","limit":"95"}]
        """#
        return try JSONDecoder().decode(Panel.self, from: Data(#"{"plugin":"maintenance","label":"リポジトリの状態","reads":"GitHub","unit":"app","everySeconds":3600,"state":"ok","parts":[],"rules":\#(rules),"onBroken":["mark"],"limits":[{"rule":"open","limit":"3"},{"rule":"age","limit":"172800"}]}"#.utf8))
    }

    private var schemes: [ColorScheme] { Snapshot.outputDirectory == nil ? [.light] : [.light, .dark] }
    private var widths: [CGFloat] { Snapshot.outputDirectory == nil ? [Snapshot.phoneWidth] : [Snapshot.phoneWidth, 760] }

    private func sheet(_ draft: PluginSettingsDraft) -> some View {
        PluginSettingsSheet(store: UnitPluginsStore(source: NoSource()), org: "acme", unit: "app", plugin: "maintenance", name: "リポジトリの状態", draft: draft).roundControls()
    }

    @Test("the rules of the plugin each have a field: one with the owner's limit, a duration in its largest whole unit, and one left to the plugin's own limit")
    func drawn() throws {
        let draft = try #require(PluginSettingsDraft(panel: Self.panel(), in: "app"))
        #expect(draft.rules.map(\.entry) == ["3", "2", ""])
        #expect(draft.rules[1].duration == .day)
        for scheme in schemes {
            for width in widths {
                #expect(hosted("rule-limits-sheet", sheet(draft), scheme: scheme, width: width, height: width > 500 ? 760 : 1_000).pixelsWide > 0)
            }
        }
    }

    @Test("a figure that is not taken says why under its field")
    func problem() throws {
        var draft = try #require(PluginSettingsDraft(panel: Self.panel(), in: "app"))
        draft.rules[0].entry = "2.5"
        draft.rules[2].entry = "ninety"
        #expect(draft.rules.map(\.problem) == [.notWhole, nil, .notANumber])
        #expect(!draft.canSave)
        for scheme in schemes {
            #expect(hosted("rule-limits-problem", sheet(draft), scheme: scheme, width: Snapshot.phoneWidth, height: 1_000).pixelsWide > 0)
        }
    }

    /// The sheet is a scroll view with real controls in it, which `ImageRenderer` leaves blank: it is put in a window and drawn from there.
    private func hosted<Content: View>(_ name: String, _ content: Content, scheme: ColorScheme, width: CGFloat, height: CGFloat) -> NSBitmapImageRep {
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
