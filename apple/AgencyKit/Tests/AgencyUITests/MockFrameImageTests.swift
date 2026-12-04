#if canImport(SwiftUI) && canImport(WebKit) && os(macOS)
import AgencyAPI
import AgencyModel
import AppKit
import SwiftUI
import Testing
import WebKit
@testable import AgencyUI

/// The frame of a mock, read from the pixels of renderings made offscreen (agency#1644), and left as PNGs to look at when `AGENCY_SNAPSHOT_DIR` is set: the frame alone, with the
/// page drawn in it, and inside a short and a long explanation, at the width of an iPhone (390) and of a Mac window (640), light and dark. The renderings are of the same views the
/// app draws; the page is a snapshot of the web view the app draws it with, put in the frame, because a SwiftUI renderer draws nothing of a web view.
@MainActor
@Suite("A mock's frame, rendered", .serialized)
struct MockFrameImageTests {
    private static let schemes: [ColorScheme] = [.light, .dark]
    private static let longWords = (1...40).map { "Line \($0) of the author's words about what the page shows." }.joined(separator: "\n")

    /// A view drawn as a window draws it (a SwiftUI renderer draws nothing of a scroll view, and the frame's words scroll), offscreen: hosted in a window that is never shown.
    private struct Hosted {
        let rep: NSBitmapImageRep
        let size: CGSize
        var scale: CGFloat { CGFloat(rep.pixelsWide) / size.width }

        /// The colour at a point, in 0 to 1.
        func at(_ x: CGFloat, _ y: CGFloat) -> [CGFloat] {
            let color = rep.colorAt(x: Int(x * scale), y: Int(y * scale))?.usingColorSpace(.sRGB) ?? .magenta
            return [color.redComponent, color.greenComponent, color.blueComponent]
        }

        var background: [CGFloat] { at(1, 1) }
        func isDrawn(_ x: CGFloat, _ y: CGFloat) -> Bool { zip(at(x, y), background).map { abs($0 - $1) }.reduce(0, +) > 0.02 }
        func anyDrawn(x: ClosedRange<Int>, y: ClosedRange<Int>) -> Bool {
            for column in x { for row in y where isDrawn(CGFloat(column), CGFloat(row)) { return true } }
            return false
        }
    }

    private func hosted<Content: View>(_ name: String, _ content: Content, scheme: ColorScheme, width: CGFloat = Snapshot.phoneWidth) -> Hosted {
        let root = content.frame(width: width, alignment: .topLeading).background(scheme == .dark ? Color(white: 0.08) : Color.white)
        let host = NSHostingView(rootView: root)
        host.appearance = NSAppearance(named: scheme == .dark ? .darkAqua : .aqua)
        host.frame = CGRect(x: 0, y: 0, width: width, height: 1000)
        let height = host.fittingSize.height
        host.frame = CGRect(x: 0, y: 0, width: width, height: height)
        let window = NSWindow(contentRect: host.frame, styleMask: [.borderless], backing: .buffered, defer: true)
        window.appearance = host.appearance
        window.contentView = host
        host.layoutSubtreeIfNeeded()
        let rep = host.bitmapImageRepForCachingDisplay(in: host.bounds) ?? NSBitmapImageRep()
        host.cacheDisplay(in: host.bounds, to: rep)
        if let directory = Snapshot.outputDirectory, let data = rep.representation(using: .png, properties: [:]) {
            try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
            let sized = width == Snapshot.phoneWidth ? name : "\(name)-\(Int(width))"
            try? data.write(to: directory.appendingPathComponent("\(sized)-\(scheme == .dark ? "dark" : "light").png"))
        }
        return Hosted(rep: rep, size: host.frame.size)
    }

    private func explanation(parts: [[String: Any]], background: Bool) throws -> Explanation {
        let json: [String: Any] = [
            "summary": "Decide which layout the sign-in screen of the web client uses.",
            "background": [
                "about": background ? "The screen is being rebuilt for passkeys, and two layouts are drawn." : "",
                "whyNow": background ? "The rebuild starts this week, and the layout decides the order of the work." : "",
                "ifNobodyDecides": background ? "Layout A is kept, since it is the one there is." : "",
            ],
            "parts": parts,
        ]
        return try JSONDecoder().decode(Explanation.self, from: JSONSerialization.data(withJSONObject: json))
    }

    private func mock(_ title: String, fallback: String) -> [String: Any] {
        ["type": "mock", "title": title, "html": "<!doctype html><p>page</p>", "fallback": fallback]
    }

    private func view(_ explanation: Explanation) -> some View {
        ExplanationView(explanation: explanation, author: "design").padding(Theme.gutter)
    }

    @Test("the frame has the corners of a panel, a border that can be seen in both schemes, and a height that nothing in it changes")
    func frame() {
        for scheme in Self.schemes {
            let short = Snapshot.capture("mock-frame-box", MockFrameBox(fallback: "f") { Color.clear }, scheme: scheme)
            let long = Snapshot.render(MockFrameBox(fallback: "f") { MockFallbackText(text: Self.longWords) }, scheme: scheme)
            #expect(abs(short.size.height - (MockFrame.height + 32)) < 1.5, "the frame is \(MockFrame.height) high, in 16 points of room: \(short.size.height)")
            #expect(long.size == short.size, "a long fallback does not make the frame taller (\(scheme))")
            let pixels = Pixels(short)
            let contrast = pixels.distance(pixels.at(16, 16 + 180), pixels.background)
            #expect(contrast > 0.3, "the border is seen against the page (\(scheme)): \(contrast)")
            #expect(pixels.isBackground(16 + 2, 16 + 2), "the corner is rounded off, not square (\(scheme))")
            #expect(pixels.isDrawn(16 + 5.9, 16 + 5.9) || pixels.isDrawn(16 + 5.2, 16 + 5.2), "and the border follows a corner of 20 points (\(scheme))")
        }
    }

    @Test("the author's words scroll inside the frame when they are longer than it is: the text is cut at the frame's edge")
    func fallbackScrolls() {
        for scheme in Self.schemes {
            let result = hosted("mock-frame-fallback-long", MockFrameBox(fallback: "f") { MockFallbackText(text: Self.longWords) }.padding(16), scheme: scheme)
            #expect(result.anyDrawn(x: 40...300, y: 40...120), "the first lines are there (\(scheme))")
            #expect(result.anyDrawn(x: 40...300, y: 300...360), "and they run to the bottom of the frame (\(scheme))")
            #expect(!result.anyDrawn(x: 30...360, y: 16 + 360 + 4...Int(result.size.height) - 2), "and nothing is drawn under the frame (\(scheme))")
            #expect(abs(result.size.height - (MockFrame.height + 32)) < 1.5, "the frame is as high as it is for a short text: \(result.size.height)")
        }
    }

    @Test("a short and a long explanation with a mock, on an iPhone and on a Mac, in both schemes")
    func inExplanations() throws {
        let short = try explanation(parts: [mock("Layout A: email first", fallback: "A card with the email field, the password field, then a blue Sign in button.")], background: false)
        let long = try explanation(
            parts: [
                ["type": "text", "text": "Two layouts are on the table. Both keep the same fields; they differ in what comes first."],
                mock("Layout A: email first", fallback: "A card with the email field, the password field, then a blue Sign in button."),
                mock("Layout B: passkey first", fallback: Self.longWords),
                ["type": "table", "title": "How they compare", "columns": ["", "A", "B"], "rows": [["Taps for a passkey user", "3", "1"], ["Taps for a password user", "3", "3"]], "recommended": 2],
                ["type": "caution", "text": "The mocks are drawn with the same words, but not with the real fonts."],
            ],
            background: true
        )
        for scheme in Self.schemes {
            for (name, explanation) in [("mock-explanation-short", short), ("mock-explanation-long", long)] {
                for width in [Snapshot.phoneWidth, 640] {
                    let result = hosted(name, view(explanation), scheme: scheme, width: width)
                    // The heading of the author's mock and the frame, with the fallback in it, are drawn.
                    #expect(result.anyDrawn(x: 28...200, y: 40...400), "the author's heading and the frame are drawn (\(name), \(scheme), \(Int(width)))")
                }
            }
        }
    }

    @Test("the page drawn in the frame: a snapshot of the web view the app draws it with, put in the frame, light and dark")
    func pageInTheFrame() async throws {
        let rules = try #require(await MockWebViews.ruleList())
        var root = URL(fileURLWithPath: #filePath)
        for _ in 0..<5 { root.deleteLastPathComponent() }
        let sample = try JSONSerialization.jsonObject(with: Data(contentsOf: root.appendingPathComponent("testdata/request-mock.sample.json"))) as! [String: Any]
        let parts = (sample["explanation"] as! [String: Any])["parts"] as! [[String: Any]]
        let page = try #require(parts.first { $0["type"] as? String == "mock" }?["html"] as? String)
        let runner = MockTakeOutRunner(rules: rules)
        let cleaned = try #require(await MockTakeOut.run(page, timeout: MockWait.takeOut) { try await runner.pass($0) })
        let view = MockWebViews.pageView(rules: rules)
        view.frame = CGRect(x: 0, y: 0, width: 358, height: MockFrame.height)
        let window = NSWindow(contentRect: view.frame, styleMask: [.borderless], backing: .buffered, defer: true)
        window.contentView = view
        let loaded = LoadWaiter()
        view.navigationDelegate = loaded
        view.loadHTMLString(cleaned, baseURL: nil)
        await loaded.finished()
        try? await Task.sleep(for: .seconds(1))
        let image = try #require(await view.takeSnapshot(configuration: nil))
        for scheme in Self.schemes {
            let boxed = VStack(alignment: .leading, spacing: 6) {
                Text(verbatim: "Layout A: email first").font(.subheadline.weight(.semibold))
                MockFrameBox(fallback: "words") { Image(nsImage: image).resizable().scaledToFill() }
            }
            let result = Snapshot.capture("mock-frame-page", boxed, scheme: scheme)
            let pixels = Pixels(result)
            #expect(pixels.anyDrawn(x: 60...300, y: 60...300), "the page is in the frame (\(scheme))")
        }
    }

    private final class LoadWaiter: NSObject, WKNavigationDelegate {
        private var continuation: CheckedContinuation<Void, Never>?
        private var isDone = false

        func finished() async {
            await withCheckedContinuation { (next: CheckedContinuation<Void, Never>) in
                if isDone { next.resume() } else { continuation = next }
            }
        }

        func webView(_ webView: WKWebView, didFinish navigation: WKNavigation!) { isDone = true; continuation?.resume(); continuation = nil }
        func webView(_ webView: WKWebView, didFail navigation: WKNavigation!, withError error: Error) { isDone = true; continuation?.resume(); continuation = nil }
    }
}
#endif
