#if canImport(SwiftUI) && os(macOS)
import AgencyModel
import AppKit
import SwiftUI
import Testing
@testable import AgencyUI

/// The question before speech first leaves the device, drawn for an iPhone, an iPad and a Mac, light and dark: the picture standing still (what reduced motion shows), and
/// two moments of its round. With `AGENCY_SNAPSHOT_DIR` set, each rendering leaves a PNG to look at.
@MainActor
@Suite("The question before speech leaves the device", .serialized)
struct VoiceConsentCaptureTests {
    private static let widths: [(device: VoiceConsentDevice, width: CGFloat)] = [(.iPhone, 390), (.iPad, 480), (.mac, 420)]

    /// A view hosted in a window as tall as it needs, so that the buttons are drawn as buttons.
    private func hosted<Content: View>(_ name: String, _ content: Content, width: CGFloat, scheme: ColorScheme) -> CGSize {
        let root = content.frame(width: width).background(scheme == .dark ? Color(white: 0.08) : Color.white).environment(\.colorScheme, scheme)
        let host = NSHostingView(rootView: root)
        host.appearance = NSAppearance(named: scheme == .dark ? .darkAqua : .aqua)
        let size = host.fittingSize
        host.frame = CGRect(origin: .zero, size: size)
        let window = NSWindow(contentRect: host.frame, styleMask: [.borderless], backing: .buffered, defer: true)
        window.appearance = host.appearance
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        RunLoop.current.run(until: Date().addingTimeInterval(0.4))
        host.layoutSubtreeIfNeeded()
        if let directory = Snapshot.outputDirectory, let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) {
            host.cacheDisplay(in: host.bounds, to: rep)
            try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            try? rep.representation(using: .png, properties: [:])?.write(to: directory.appendingPathComponent("\(name)-\(scheme == .dark ? "dark" : "light").png"))
        }
        return size
    }

    private func question(_ device: VoiceConsentDevice) -> some View {
        VStack(spacing: Theme.spacing) {
            VoiceConsentWords(device: device, isStill: true)
            VoiceConsentButtons(onAgree: {}, onCancel: {})
        }
        .padding(Theme.gutter)
        .roundControls()
    }

    @Test("the question fits the width of its sheet on every device, light and dark")
    func fits() {
        for (device, width) in Self.widths {
            for scheme in [ColorScheme.light, .dark] {
                let size = hosted("voice-consent-\(device.name.lowercased())", question(device), width: width, scheme: scheme)
                #expect(size.width == width && size.height > 200, "\(device.name): \(size.width) by \(size.height) points")
            }
        }
    }

    @Test("the picture fits the narrowest iPhone the app runs on")
    func narrow() {
        let size = NSHostingView(rootView: WhereSpeechGoes(device: .iPhone, isStill: true)).fittingSize
        #expect(size.width <= 375 - 2 * Theme.gutter, "\(size.width) points wide")
    }

    @Test("two moments of the round are drawn: the speech going out, and the text coming back")
    func moments() {
        for (name, time) in [("out", 1.5), ("back", 4.4)] {
            let picture = WhereSpeechGoes(device: .iPhone, isStill: false).drawing(.at(time)).padding(Theme.gutter)
            #expect(hosted("voice-consent-\(name)", picture, width: 390, scheme: .light).height > 80)
        }
    }

    @Test("on the Mac, the question's sheet is a sheet wide and tall enough to read")
    func macSheet() {
        let size = NSHostingView(rootView: VoiceConsentSheet(device: .mac, onAgree: {}, onCancel: {})).fittingSize
        #expect(size.width == 420, "\(size.width) by \(size.height) points")
        #expect(size.height >= 440, "\(size.width) by \(size.height) points")
    }

    @Test("the round: speech goes out first, then comes back as text, and the still picture shows both ways and the words")
    func round() {
        let still = SpeechRound.still
        #expect(still.outOpacity == 1 && still.backOpacity == 1 && still.written == 1 && still.wordsOpacity == 1 && still.ringOpacity == 0)
        let out = SpeechRound.at(1.5)
        #expect(out.outOpacity == 1 && out.backOpacity == 0 && out.written == 0)
        let back = SpeechRound.at(4.4)
        #expect(back.backOpacity == 1 && back.outOpacity == 0 && back.written == 0)
        let written = SpeechRound.at(6.0)
        #expect(written.written == 1 && written.wordsOpacity == 1 && written.outOpacity == 0 && written.backOpacity == 0)
        #expect(SpeechRound.at(1.5 + SpeechRound.seconds) == out, "it goes round again")
    }
}
#endif
