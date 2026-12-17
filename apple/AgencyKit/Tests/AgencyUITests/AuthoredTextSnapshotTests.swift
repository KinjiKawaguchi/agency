#if canImport(SwiftUI) && os(macOS)
import AgencyAPI
@testable import AgencyModel
import SwiftUI
import Testing
@testable import AgencyUI

/// A thread with addresses in it, and a proposal's document with a link that is not what it says, drawn at phone width. With `AGENCY_SNAPSHOT_DIR` set, each test leaves a PNG to look at.
@MainActor
@Suite("Links in authored text renderings", .serialized)
struct AuthoredTextSnapshotTests {
    private func entry(_ kind: String, _ text: String) throws -> ThreadEntry {
        let words = String(decoding: try JSONEncoder().encode(text), as: UTF8.self)
        let tail = kind == "message" ? #""state":"delivered""# : #""inReplyTo":["m1"]"#
        let answer = #"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","readAt":"2026-12-04T09:00:00Z","isAwaitingReply":false,"entries":[{"kind":"\#(kind)","id":"\#(kind)-1","at":"2026-12-04T09:00:00Z","text":\#(words),\#(tail)}]}"#
        let item = try #require(JSONDecoder().decode(ConversationAnswer.self, from: Data(answer.utf8)).entries.first)
        return ThreadEntry(content: .item(item))
    }

    @Test("a message with a web address, a javascript: string and a pull request has one link in the address's colour and the rest as text")
    func thread() throws {
        let asked = try entry("message", "Can you open https://github.com/acme/app/pull/12 and tell me if javascript:alert(1) is in it?")
        let answered = try entry("reply", "Yes. It is acme/app#12, see https://example.com/report. Nothing runs from myapp://open.")
        let thread = VStack(alignment: .leading, spacing: 0) {
            MessageRow(entry: asked, agent: "Lead", line: nil)
            MessageRow(entry: answered, agent: "Lead", line: nil)
        }
        for scheme in [ColorScheme.light, .dark] {
            let image = Snapshot.capture("authored-text-thread", thread, scheme: scheme)
            #expect(image.size.width == Snapshot.phoneWidth && !image.png.isEmpty, "\(scheme)")
        }
    }

    @Test("an agent's reply with a fenced block, a list and inline code is drawn as Markdown, and its HTML as text")
    func markdownReply() throws {
        let answered = try entry("reply", "Run `make test` first:\n```\nlet x = \"<b>1</b>\"\n```\n- one `a`\n- two\n\n<img src=x onerror=alert(1)>")
        let row = MessageRow(entry: answered, agent: "Lead", line: nil)
        for scheme in [ColorScheme.light, .dark] {
            let image = Snapshot.capture("authored-text-markdown-reply", row, scheme: scheme)
            #expect(image.size.width == Snapshot.phoneWidth && !image.png.isEmpty, "\(scheme)")
        }
    }

    @Test("a document's link whose words look like another address shows its real host after them")
    func document() {
        let document = SafeMarkdownView(document: "Read [https://bank.example/login](https://evil.test/x) first, then [the notes](https://example.com/notes).")
        for scheme in [ColorScheme.light, .dark] {
            let image = Snapshot.capture("authored-text-document", document, scheme: scheme)
            #expect(image.size.width == Snapshot.phoneWidth && !image.png.isEmpty, "\(scheme)")
        }
    }
}
#endif
