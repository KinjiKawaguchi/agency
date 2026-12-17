import Foundation
import Testing

/// The words people and agents wrote are drawn through `AuthoredText` (links, selection) on every screen that shows them, an explanation's free texts included; only the labels of
/// a change and of bars and a mock's page are drawn with no link. A view that goes back to a plain `Text` loses both and nothing else fails, so the source is read here, as
/// `TalkWiringGuardTests` does.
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
        ("AgencyKit/Sources/AgencyUI/AuthoredText/AuthoredText.swift", "Text(LinkedText.attributed(text, repository: repository) + trailingWords)", "what is a link is decided by LinkedText, and the words of the app after the author's are never one"),
        ("AgencyKit/Sources/AgencyUI/AuthoredText/AuthoredText.swift", "LinkTarget.isOpenable($0) ? .systemAction : .discarded", "a link opens in the system's browser, and only one that may be opened"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "AuthoredText(text: text).font(.body).multilineTextAlignment(.leading).wrapping() if let refusal { refused(refusal) } else if let line { status(line) }", "the owner's own message"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", "SafeMarkdownView(document: item.text) } case .item(.held", "an agent's reply, as simple Markdown whose links LinkedText decides"),
        ("AgencyKit/Sources/AgencyUI/Talk/MessageRow.swift", ".contextMenu { copyButton }", "a whole message is copied from its menu"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "AuthoredText(text: request.title)", "a request's title"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "if !post.text.isEmpty { AuthoredText(text: post.text)", "the posts of a request, the answers too"),
        ("AgencyKit/Sources/AgencyUI/Desk/RequestDetail.swift", "} else if !post.text.isEmpty { AuthoredText(text: post.text)", "the text of a request that has no explanation"),
        ("AgencyKit/Sources/AgencyUI/Desk/SafeMarkdownView.swift", ".textSelection(.enabled) .environment(\\.openURL, AuthoredText.openAction)", "the document of a proposal is selectable and opens links as AuthoredText does"),
        ("AgencyKit/Sources/AgencyUI/Desk/SafeMarkdownView.swift", "Text(InlineMarkdown.attributed(text))", "the document's links are taken through LinkedText"),
        ("AgencyKit/Sources/AgencyUI/AuthoredText/InlineMarkdown.swift", "return LinkedText.reading(parsed, repository: nil)", "what the Markdown parser made a link is checked before it is drawn"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", ".textSelection(.enabled)", "an explanation is selectable"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "AuthoredText(text: explanation.summary)", "an explanation's summary"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "AuthoredText(text: \"\\(term.term): \\(term.meaning)\")", "the terms of the background"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "AuthoredText(text: text).font(.subheadline).wrapping() } } } }", "what the background is about, why now and if nobody decides"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "authoredBlock(title) { AuthoredText(text: text).font(.subheadline).toned(tone).wrapping() }", "the paragraph of a text part"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "if let title, !title.isEmpty { AuthoredText(text: title)", "the title of a part, which is the author's"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "block(Ja.InboxItem.explanationCaution(author: author)) { AuthoredText(text: text)", "a caution"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "case .source(let text): AuthoredText(text: text)", "a source, where the address of a pull request most often is"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "AuthoredText(text: column)", "a column heading of a table"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "AuthoredText(text: cell)", "a cell of a table"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "AuthoredText(text: item.text, trailing:", "an item of a checklist, and whether it is done after it"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "Text(verbatim: row.label)", "the label of a change is a short chart label: no link"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "Text(verbatim: item.label)", "the label of a bar is a short chart label: no link"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/UnitTaskDetailView.swift", "AuthoredText(text: detail.title)", "the title of a task"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/UnitParticipantsView.swift", "AuthoredText(text: row.person.status)", "the line a participant's team gives of what they are doing"),
        ("AgencyKit/Sources/AgencyUI/OrgUnits/UnitParticipantsView.swift", "AuthoredText(text: row.item.title)", "the title of the work that cannot move"),
    ]

    /// What ExplanationView must not do: its free texts are drawn through `AuthoredText`, which is the one place that makes a link and opens it, and nothing in them is Markdown or a control.
    static let forbidden: [(file: String, code: String, why: String)] = [
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "AttributedString(markdown", "an explanation is never read as Markdown: a Markdown link shows its target as written"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "LocalizedStringKey", "an explanation is plain text, never a localized string that reads Markdown"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "Link(", "an explanation builds no link of its own: AuthoredText decides what is one"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "openURL", "an explanation decides nothing about how a link opens: AuthoredText does"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "dataDetector", "no data detection or autolinking of a URL, a number, an address or a date"),
        ("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift", "Button", "nothing in an explanation is a control"),
    ]

    static func found(in files: [String: String]) -> [String] {
        forbidden.filter { (files[$0.file] ?? "").contains($0.code) }.map { "\($0.file): \($0.code) (\($0.why))" }
    }

    static func missing(in files: [String: String]) -> [String] {
        required.compactMap { files[$0.file]?.contains($0.code) == true ? nil : "\($0.file): \($0.code) (\($0.why))" }
    }

    @Test("an explanation is not read as Markdown, builds no link or control of its own, and the scan sees one that does")
    func explanationHasNoLinkOfItsOwn() throws {
        let file = Self.forbidden[0].file
        let source = try Self.read(file)
        #expect(Self.found(in: [file: source]).isEmpty, Comment(rawValue: Self.found(in: [file: source]).joined(separator: "\n")))
        for entry in Self.forbidden {
            let mutated = source + " " + entry.code
            #expect(Self.found(in: [file: mutated]).count == 1, Comment(rawValue: "the scan sees \(entry.code)"))
        }
        #expect(Self.found(in: [file: TicketsScreenGuardTests.code("// Link(destination: url)")]).isEmpty, "a comment is not the line")
    }

    @Test("every screen that shows authored words draws them selectable, with links as LinkedText allows")
    func wired() throws {
        var files: [String: String] = [:]
        for path in Set(Self.required.map(\.file)) { files[path] = try Self.read(path) }
        #expect(Self.missing(in: files).isEmpty, Comment(rawValue: Self.missing(in: files).joined(separator: "\n")))
    }

    @Test("no screen but AuthoredText and SafeMarkdownView decides how a link opens, and none opens one in an in-app browser")
    func oneWayToOpen() throws {
        let directory = Self.rootURL().appendingPathComponent("AgencyKit/Sources/AgencyUI")
        let allowed = ["AuthoredText.swift", "SafeMarkdownView.swift"]
        let files = try #require(FileManager.default.enumerator(at: directory, includingPropertiesForKeys: nil)).compactMap { $0 as? URL }.filter { $0.pathExtension == "swift" }
        #expect(files.count > 50, "the scan reads the screens")
        for file in files where !allowed.contains(file.lastPathComponent) {
            let code = TicketsScreenGuardTests.code(try String(contentsOf: file, encoding: .utf8))
            #expect(!code.contains("\\.openURL") && !code.contains("UIApplication.shared.open") && !code.contains("NSWorkspace.shared.open") && !code.contains("SFSafariViewController"), Comment(rawValue: "\(file.lastPathComponent) opens links by itself"))
        }
    }

    /// The source of ExplanationView from the mock's case to the end of it: the part whose page is the author's, in a sandbox, with no link.
    static func mockPart(of source: String) -> String? {
        guard let start = source.range(of: "case .mock(") else { return nil }
        guard let end = source[start.upperBound...].range(of: "private func block<Content") else { return nil }
        return String(source[start.lowerBound..<end.lowerBound])
    }

    @Test("a mock part draws no link: nothing in its case goes through AuthoredText")
    func mockHasNoLink() throws {
        let source = try Self.read("AgencyKit/Sources/AgencyUI/Inbox/ExplanationView.swift")
        let part = try #require(Self.mockPart(of: source))
        #expect(part.contains("MockFrame(") && part.contains("Text(verbatim: fallback)"), "the scan reads the mock's case")
        #expect(!part.contains("AuthoredText"), "a mock's page and its words are drawn with no link")
        let mutated = source.replacingOccurrences(of: "Text(verbatim: fallback)", with: "AuthoredText(text: fallback)")
        #expect(Self.mockPart(of: mutated)?.contains("AuthoredText") == true, "the scan sees a link made in a mock part")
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
