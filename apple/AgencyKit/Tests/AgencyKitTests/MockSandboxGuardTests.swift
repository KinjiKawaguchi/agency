import Foundation
import Testing

/// A mock's page is drawn only under the rules of "Mocks" in `docs/protocol.md` ("On Apple platforms", agency#1644). The views are WebKit and SwiftUI, which are not compiled on Linux,
/// so the source is read here, as `FlatThemeGuardTests` does: each setting is there, nothing that would let a page do more is, and the frame is drawn only in the explanation of a
/// request. `MockSandboxWebTests` (on a Mac) runs a page against a loopback server and is the stronger test; this one holds the spellings where CI can read them.
@Suite("A mock's page is drawn under the protocol's rules")
struct MockSandboxGuardTests {
    private static func root(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static func code(_ path: String) -> String {
        let text = (try? String(contentsOf: root().appendingPathComponent(path), encoding: .utf8)) ?? ""
        return TicketsScreenGuardTests.code(text).split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    private static let folder = "AgencyKit/Sources/AgencyUI/Mock"

    static let required: [(file: String, code: String, why: String)] = [
        ("MockWebViews.swift", "configuration.websiteDataStore = .nonPersistent()", "the page keeps nothing"),
        ("MockWebViews.swift", "configuration.defaultWebpagePreferences.allowsContentJavaScript = false", "no script of the page runs"),
        ("MockWebViews.swift", "configuration.userContentController.add(rules)", "the content blocker is on every view, the one that takes the page apart too"),
        ("MockWebViews.swift", "configuration.preferences.javaScriptCanOpenWindowsAutomatically = false", "nothing opens a window"),
        ("MockWebViews.swift", "configuration.dataDetectorTypes = []", "no phone number, address or date is made a link (iOS)"),
        ("MockWebViews.swift", "view.allowsLinkPreview = false", "no preview (force-click and long-press)"),
        ("MockWebViews.swift", "encodedContentRuleList: MockSandbox.blockEverythingButData", "every load but data: is blocked"),
        ("MockPageView.swift", "view.loadHTMLString(page, baseURL: nil)", "the page has no base URL, so it has an origin of its own and nothing relative resolves"),
        ("MockPageView.swift", "decisionHandler(.cancel) onEvent(.navigationAttempt)", "every navigation after the first load is cancelled, and the frame falls back"),
        ("MockPageView.swift", "-> WKWebView? { nil }", "no window is opened"),
        ("MockTakeOutRunner.swift", "contentWorld: .defaultClient", "the take-out runs in a world of the app's own"),
        ("MockTakeOutRunner.swift", "view.loadHTMLString(\"<!DOCTYPE html><html><head></head><body></body></html>\", baseURL: nil)", "the view that takes the page apart holds a blank page of the app's own"),
        ("MockTakeOutRunner.swift", "try Task.checkCancellation() isReady = false return try await run(page)", "a pass that failed loads the blank page again and is made once more, since a view whose web process ended gives no result"),
        ("MockTakeOutRunner.swift", "arguments: [\"page\": page, \"policy\": MockSandbox.policy]", "the author's page is given as a string argument and is never loaded as a page there"),
        ("MockFrame.swift", "let cleaned = await MockTakeOut.run(page) { try await runner.pass($0) }", "the page is drawn only from the take-out"),
        ("MockFrame.swift", ".accessibilityLabel(fallback)", "VoiceOver reads the fallback in place of the page"),
        ("MockFrame.swift", ".clipShape(RoundedRectangle(cornerRadius: Theme.panelCorner))", "the frame is cut to the corners of a panel"),
        ("MockFrame.swift", ".overlay(RoundedRectangle(cornerRadius: Theme.panelCorner).stroke(Self.border, lineWidth: 1))", "and its border follows them"),
        ("MockFrame.swift", "if case .page(let cleaned) = state, let rules {", "the page is drawn only from what the take-out gave, and only with the rules"),
        ("MockFrame.swift", ".stroke(Self.border, lineWidth: 1)", "the frame has a visible border"),
        ("MockFrame.swift", "static var border: Color { Color.primary.opacity(0.4) }", "dark enough to be seen in the dark scheme too"),
    ]

    /// What these views never say: a script that runs in the page, a message back from it, a request of the app's own, a base URL, a link opened, a page without the rules.
    static let forbidden: [(code: String, why: String)] = [
        ("WKUserScript", "no script is added to the page"),
        ("WKScriptMessageHandler", "the page can say nothing to the app"),
        ("add(self", "no message handler"),
        ("loadRequest", "nothing is loaded from an address"),
        ("URLRequest", "nothing is loaded from an address"),
        ("baseURL: URL", "no base URL"),
        ("allowsContentJavaScript = true", "no script of the page runs"),
        ("evaluateJavaScript", "the app reads nothing back from the page"),
        ("openURL", "nothing opens"),
        ("UIApplication.shared.open", "nothing opens"),
        ("NSWorkspace", "nothing opens"),
        ("persistent()", "a data store that keeps nothing (`nonPersistent`) is the only one"),
    ]

    private static func mockSources() -> [(path: String, code: String)] {
        let url = root().appendingPathComponent(folder)
        let files = (try? FileManager.default.contentsOfDirectory(at: url, includingPropertiesForKeys: nil)) ?? []
        return files.filter { $0.pathExtension == "swift" }.map { ($0.lastPathComponent, code("\(folder)/\($0.lastPathComponent)")) }
    }

    static func missing(in files: [String: String]) -> [String] {
        required.filter { !(files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    static func present(in sources: [(path: String, code: String)]) -> [String] {
        sources.flatMap { source in
            forbidden.filter { forbidden in
                // `nonPersistent()` holds `persistent()` as a suffix of its name: it is the only data store, so look for the others by their whole call.
                forbidden.code == "persistent()" ? source.code.range(of: #"(?<!non)[Pp]ersistent\(\)"#, options: .regularExpression) != nil : source.code.contains(forbidden.code)
            }.map { "\(source.path): \($0.code) (\($0.why))" }
        }
    }

    @Test("every setting that keeps a page in its sandbox is there")
    func settingsAreThere() {
        let files = Dictionary(Self.mockSources().map { ($0.path, $0.code) }, uniquingKeysWith: { first, _ in first })
        #expect(files.count >= 4, "the scan sees the sources: \(files.keys.sorted())")
        #expect(Self.missing(in: files).isEmpty, Comment(rawValue: Self.missing(in: files).joined(separator: "\n")))
    }

    @Test("nothing in the sources lets the page run, speak, load, open or keep anything")
    func nothingForbidden() {
        #expect(Self.present(in: Self.mockSources()).isEmpty, Comment(rawValue: Self.present(in: Self.mockSources()).joined(separator: "\n")))
    }

    @Test("the frame is drawn only in the explanation of a request: not in a notice, a banner, a widget or the step that signs a decision")
    func onlyInTheExplanation() {
        let folders = ["AgencyKit/Sources/AgencyUI", "Shared", "App", "Mac", "Widgets", "NotificationService"]
        var uses: [String] = []
        for folder in folders {
            guard let files = FileManager.default.enumerator(at: Self.root().appendingPathComponent(folder), includingPropertiesForKeys: nil) else { continue }
            for case let file as URL in files where file.pathExtension == "swift" {
                let path = file.path.replacingOccurrences(of: Self.root().path + "/", with: "")
                let text = TicketsScreenGuardTests.code((try? String(contentsOf: file, encoding: .utf8)) ?? "")
                if text.contains("MockFrame(") || text.contains("MockPageView(") || text.contains("MockTakeOutRunner(") { uses.append(path) }
            }
        }
        #expect(Set(uses) == ["AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "AgencyKit/Sources/AgencyUI/Mock/MockFrame.swift"], "used by: \(uses.sorted())")
    }

    @Test("the scan sees a missing setting and a forbidden call, and not a line in a comment")
    func scanSees() {
        #expect(Self.missing(in: [:]).count == Self.required.count)
        #expect(Self.present(in: [("A.swift", "view.evaluateJavaScript(x)")]) == ["A.swift: evaluateJavaScript (the app reads nothing back from the page)"])
        #expect(Self.present(in: [("B.swift", ".nonPersistent()")]).isEmpty, "the data store that keeps nothing is not a persistent one")
        #expect(Self.present(in: [("C.swift", ".persistent()")]).count == 1)
        #expect(Self.present(in: [("D.swift", TicketsScreenGuardTests.code("// WKUserScript and evaluateJavaScript"))]).isEmpty)
    }
}
