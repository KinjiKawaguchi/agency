#if canImport(SwiftUI) && os(macOS)
import AgencyModel
import AgencyWidget
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The screens of the settings rows drawn the way the redesign wants them (agency#1626), on an iPhone, an iPad and a Mac, light and dark: blocks told apart by a hairline and
/// space, with no card fill and no frame behind them. They are hosted in a window (a switch is a control that an offscreen renderer draws as a placeholder), and read from the
/// pixels: the two edges of the blocks are bare except where a hairline crosses them. With `AGENCY_SNAPSHOT_DIR` set, each rendering leaves a PNG to look at.
@MainActor
@Suite("Settings screens, drawn flat", .serialized)
struct SettingsFlatCaptureTests {
    struct Device {
        let name: String
        /// The width the screen of a row has: the whole screen on an iPhone, and what is left of the window beside the list (340 points) on an iPad and a Mac.
        let pageWidth: CGFloat
        let windowWidth: CGFloat
    }

    static let devices = [
        Device(name: "iphone", pageWidth: 390, windowWidth: 390), Device(name: "ipad", pageWidth: 480, windowWidth: 820), Device(name: "mac", pageWidth: 760, windowWidth: 1100),
    ]
    static let schemes: [ColorScheme] = [.light, .dark]
    private static let height: CGFloat = 820
    /// The longest stretch, in points, that a letter can draw down the left edge of a block. The title's first character draws 10.5 with the SDK of Xcode 26 and 15.5 with the SDK of Xcode 27,
    /// which draws the text larger; a frame or a fill at the edge is the whole block, 68 for the card of `seesACardFill`. The number stays between the two: below 15.5 the check fails on
    /// Xcode 27, and from 68 `seesACardFill` fails.
    static let longestGlyphRun: CGFloat = 20

    private struct MemoryWidgets: WidgetPreferencesStorage {
        func load() -> WidgetPreferences { .standard }
        func save(_ preferences: WidgetPreferences) {}
    }

    private final class MemoryNotices: NotificationPreferencesStorage, @unchecked Sendable {
        func load() -> NotificationPreferences? { nil }
        func save(_ preferences: NotificationPreferences) {}
    }

    private final class Recognizer: SpeechInput, @unchecked Sendable {
        func permission() async -> SpeechPermission { .granted }
        func availability(of language: SpeechLanguage) -> SpeechAvailability { .onDevice }
        func listen(in language: SpeechLanguage, mayUseServers: Bool) -> AsyncStream<SpeechEvent> { AsyncStream { _ in } }
        func stop() {}
        func leave() {}
    }

    /// The screen of each row that the package holds, with what it needs.
    private func page(_ name: String) -> AnyView {
        switch name {
        case "account": AnyView(AccountSettingsPage(account: .named("Alice")))
        case "account-unread": AnyView(AccountSettingsPage(account: .unread))
        case "confirm": AnyView(ConfirmationSettingsPage(confirmation: DecisionConfirmation()))
        case "notice":
            AnyView(NoticeSettingsPage(
                notifications: NotificationPreferencesStore(storage: MemoryNotices()), widgets: WidgetPreferencesStore(storage: MemoryWidgets()), nodeSendsPushKinds: true,
                pushKinds: PushKind.offered(by: nil), system: SystemNoticeAccess(authorization: .authorized, onAsk: {}, onOpenSettings: {})
            ))
        default:
            AnyView(VoiceSettingsPage(voice: VoiceSettingsStore(input: Recognizer(), preferences: MemorySpeechPreferences(language: .japanese, accepted: [.japanese]))))
        }
    }

    /// A view hosted in a window of its own size, drawn with the appearance of the scheme.
    private func hosted<Content: View>(_ name: String, _ content: Content, width: CGFloat, scheme: ColorScheme) -> Pixels {
        let root = content.frame(width: width, height: Self.height, alignment: .topLeading)
            .background(scheme == .dark ? Color(white: 0.08) : Color.white)
            .environment(\.colorScheme, scheme)
        let host = NSHostingView(rootView: root)
        host.appearance = NSAppearance(named: scheme == .dark ? .darkAqua : .aqua)
        host.frame = CGRect(x: 0, y: 0, width: width, height: Self.height)
        let window = NSWindow(contentRect: host.frame, styleMask: [.borderless], backing: .buffered, defer: true)
        window.appearance = host.appearance
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.4))
        host.layoutSubtreeIfNeeded()
        // At a scale of 2, as `Pixels` reads it, whatever the display the tests run on has.
        let rep = NSBitmapImageRep(
            bitmapDataPlanes: nil, pixelsWide: Int(width * 2), pixelsHigh: Int(Self.height * 2), bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
            colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0
        ) ?? NSBitmapImageRep()
        rep.size = host.bounds.size
        host.cacheDisplay(in: host.bounds, to: rep)
        let png = rep.representation(using: .png, properties: [:]) ?? Data()
        if let directory = Snapshot.outputDirectory {
            try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            try? png.write(to: directory.appendingPathComponent("\(name)-\(scheme == .dark ? "dark" : "light").png"))
        }
        return Pixels(Snapshot.Result(size: CGSize(width: width, height: Self.height), png: png))
    }

    /// The longest stretch, in points, of drawn pixels going down a column: a hairline crossing it is 1 point, a frame or a fill at the edge of a block is the whole block.
    static func longestRun(of pixels: Pixels, atX x: CGFloat) -> CGFloat {
        var (longest, current): (CGFloat, CGFloat) = (0, 0)
        var y: CGFloat = 0
        while y < pixels.size.height {
            current = pixels.isDrawn(x, y) ? current + 0.5 : 0
            longest = max(longest, current)
            y += 0.5
        }
        return longest
    }

    @Test("the screens of the rows have no card fill and no frame at either edge of a block, on every device, light and dark", arguments: ["account", "account-unread", "confirm", "notice", "voice"])
    func noFrameNoFill(row: String) {
        for device in Self.devices {
            for scheme in Self.schemes {
                let pixels = hosted("settings-\(row)-\(device.name)", page(row), width: device.pageWidth, scheme: scheme)
                let (left, right) = (Self.longestRun(of: pixels, atX: 16.5), Self.longestRun(of: pixels, atX: device.pageWidth - 16.5))
                #expect(pixels.isDrawn(device.pageWidth / 2, 20) || pixels.anyDrawn(x: 16...Int(device.pageWidth) - 16, y: 16...200), "\(row) is drawn (\(device.name), \(scheme))")
                // The voice screen's first line has a short label: its switch is at the right end only if the line puts it there (between the hairlines of that line).
                if row == "voice" {
                    #expect(pixels.anyDrawn(x: Int(device.pageWidth) - 60...Int(device.pageWidth) - 30, y: 88...140), "voice: the switch stands at the right end of its line (\(device.name), \(scheme))")
                }
                #expect(right <= 3, "\(row): the right edge of the blocks is drawn for \(right) points on end (\(device.name), \(scheme))")
                #expect(left <= Self.longestGlyphRun, "\(row): the left edge of the blocks is drawn for \(left) points on end (\(device.name), \(scheme))")
            }
        }
    }

    @Test("the check sees a block with a card fill: its edge is drawn for the whole block, far longer than a hairline", arguments: [ColorScheme.light, .dark])
    func seesACardFill(scheme: ColorScheme) {
        let card = VStack(alignment: .leading, spacing: 12) {
            Text("A switch")
            Text("Another")
        }
        .padding(12)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(Theme.card)
        .padding(16)
        let pixels = hosted("settings-card-fill", card, width: 390, scheme: scheme)
        #expect(Self.longestRun(of: pixels, atX: 16.5) > Self.longestGlyphRun)
        #expect(Self.longestRun(of: pixels, atX: 390 - 16.5) > Self.longestGlyphRun)
    }

    @Test("from 720 points the list stands beside the screen of the open row, on an iPad and a Mac, light and dark", arguments: [ColorScheme.light, .dark])
    func beside(scheme: ColorScheme) {
        let values = SettingsValues(deviceCount: 3, isConfirmationRequired: true, isNoticeOn: true, homeNodeHost: "home.acme.example")
        for device in Self.devices where device.windowWidth >= 720 {
            let screen = SettingsScreen(values: values, open: .constant(SettingsOpen(row: .notice))) { _ in page("notice") }
            let pixels = hosted("settings-beside-\(device.name)", screen, width: device.windowWidth, scheme: scheme)
            #expect(pixels.anyDrawn(x: 16...300, y: 16...200), "the list is drawn (\(device.name), \(scheme))")
        }
    }
}
#endif
