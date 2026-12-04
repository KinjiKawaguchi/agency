import Foundation
import Testing

/// The words people and agents wrote are drawn through `AuthoredText` (links, selection) or are selectable with no link (an explanation), on every screen that shows them. A
/// view that goes back to a plain `Text` loses both and nothing else fails, so the source is read here, as `TalkWiringGuardTests` does.
@Suite("Authored text can be selected, and links open as LinkedText allows")
struct AuthoredTextGuardTests {
    private static func rootURL(from file: String = #filePath) -> URL {
        var url = URL(fileURLWithPath: file)
        for _ in 0..<4 { url.deleteLastPathComponent() }
        return url
    }

    private static func read(_ path: String) throws -> String {
        TicketsScreenGuardTests.code(try String(contentsOf: rootURL().appendingPathComponent(path), encoding: .utf8))
    }

    /// What each file has to say, each with why.
    static let required: [(file: String, code: String, why: String)] = [
        ("AgencyKit/Sources/AgencyUI/AuthoredText/AuthoredText.swift", ".textSelection(.enabled)", "the words can be selected"),
        ("AgencyKit/Sources/AgencyUI/AuthoredText/AuthoredText.swift", "Text(LinkedText.attributed(text, repository: repository))", "what is a link is decided by LinkedText"),
        ("AgencyKit/Sources/AgencyUI/AuthoredText/AuthoredText.swift", "LinkTarget.isOpenable($0) ? .systemAction : .discarded", "a link opens in the system's browser, and only one that may be opened"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "AuthoredText(text: text).font(.body).multilineTextAlignment(.leading).wrapping() if let line { status(line) }", "the owner's own message"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "AuthoredText(text: text).font(.body).multilineTextAlignment(.leading).wrapping() } case .item(.held", "an agent's reply"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", ".contextMenu { copyButton }", "a whole message is copied from its menu"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "AuthoredText(text: request.title)", "a request's title"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "if !post.text.isEmpty { AuthoredText(text: post.text)", "the posts of a request, the answers too"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "} else if !post.text.isEmpty { AuthoredText(text: post.text)", "the text of a request that has no explanation"),
        ("AgencyKit/Sources/AgencyUI/Desk/SafeMarkdownView.swift", ".textSelection(.enabled) .environment(\\.openURL, AuthoredText.openAction)", "the document of a proposal is selectable and opens links as AuthoredText does"),
        ("AgencyKit/Sources/AgencyUI/Desk/SafeMarkdownView.swift", "Text(InlineMarkdown.attributed(text))", "the document's links are taken through LinkedText"),
        ("AgencyKit/Sources/AgencyUI/AuthoredText/InlineMarkdown.swift", "return LinkedText.reading(parsed, repository: nil)", "what the Markdown parser made a link is checked before it is drawn"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", ".textSelection(.enabled)", "an explanation is selectable, and drawn as verbatim text, so that nothing in it is a link (ChartFocusGuardTests forbids openURL there)"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/UnitTaskDetailView.swift", "AuthoredText(text: detail.title)", "the title of a task"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/UnitStateTab.swift", "AuthoredText(text: note)", "the note an agent's state carries"),
    ]

    static func missing(in files: [String: String]) -> [String] {
        required.compactMap { files[$0.file]?.contains($0.code) == true ? nil : "\($0.file): \($0.code) (\($0.why))" }
    }

    @Test("every screen that shows authored words draws them selectable, with links as LinkedText allows")
    func wired() throws {
        var files: [String: String] = [:]
        for path in Set(Self.required.map(\.file)) { files[path] = try Self.read(path) }
        #expect(Self.missing(in: files).isEmpty, Comment(rawValue: Self.missing(in: files).joined(separator: "\n")))
    }

    @Test("no screen but AuthoredText, SafeMarkdownView and ExplanationView decides how a link opens, and none opens one in an in-app browser")
    func oneWayToOpen() throws {
        let directory = Self.rootURL().appendingPathComponent("AgencyKit/Sources/AgencyUI")
        let allowed = ["AuthoredText.swift", "SafeMarkdownView.swift", "ExplanationView.swift"]
        let files = try #require(FileManager.default.enumerator(at: directory, includingPropertiesForKeys: nil)).compactMap { $0 as? URL }.filter { $0.pathExtension == "swift" }
        #expect(files.count > 50, "the scan reads the screens")
        for file in files where !allowed.contains(file.lastPathComponent) {
            let code = TicketsScreenGuardTests.code(try String(contentsOf: file, encoding: .utf8))
            #expect(!code.contains("\\.openURL") && !code.contains("UIApplication.shared.open") && !code.contains("NSWorkspace.shared.open") && !code.contains("SFSafariViewController"), Comment(rawValue: "\(file.lastPathComponent) opens links by itself"))
        }
    }

    @Test("the scan sees a file that lost a line")
    func scanSees() {
        let complete = Dictionary(grouping: Self.required, by: \.file).mapValues { $0.map(\.code).joined(separator: " ") }
        #expect(Self.missing(in: complete).isEmpty)
        var without = complete
        without["AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift"] = complete["AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift"]?.replacingOccurrences(of: "AuthoredText(text: request.title)", with: "Text(request.title)")
        #expect(Self.missing(in: without).count == 1)
    }
}
