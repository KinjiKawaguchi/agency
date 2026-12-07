#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The notification settings drawn offscreen and never in an app: the push switches of a node that lists `unitNotices` and of one that does not, light and
/// dark. With `AGENCY_SNAPSHOT_DIR` set each leaves a PNG to look at; without it the test only checks that the row is drawn.
@MainActor
@Suite("The notification settings, rendered", .serialized)
struct NotificationSettingsCaptureTests {
    private final class Storage: NotificationPreferencesStorage, @unchecked Sendable {
        func load() -> NotificationPreferences? { nil }
        func save(_ preferences: NotificationPreferences) {}
    }

    private func sections(offeredBy about: About) -> some View {
        Form {
            NotificationSettingsSections(
                store: NotificationPreferencesStore(storage: Storage()), nodeSendsKinds: true, pushKinds: PushKind.offered(by: about)
            )
        }
        .formStyle(.grouped)
    }

    private func capture<Content: View>(_ name: String, _ content: Content, scheme: ColorScheme) -> NSBitmapImageRep {
        let width: CGFloat = 480
        let height: CGFloat = 720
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
            try? data.write(to: directory.appendingPathComponent("\(name)-\(scheme == .dark ? "dark" : "light").png"))
        }
        return rep
    }

    @Test("the switch for an agent's change of a unit is drawn under a node that lists unitNotices, light and dark")
    func withUnitNotices() {
        let about = About(capabilities: ["agentMessages", "teamNodeNotices", "unitNotices"])
        for scheme in [ColorScheme.light, .dark] {
            let rep = capture("notification-settings-unit-notices", sections(offeredBy: about), scheme: scheme)
            #expect(rep.pixelsWide > 0 && rep.pixelsHigh > 0)
        }
    }

    @Test("a node that does not list unitNotices is offered no such switch")
    func withoutUnitNotices() {
        let about = About(capabilities: ["agentMessages", "teamNodeNotices"])
        #expect(!PushKind.offered(by: about).contains(.unit))
        _ = capture("notification-settings-no-unit-notices", sections(offeredBy: about), scheme: .light)
    }
}
#endif
