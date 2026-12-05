import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("Copying a message of a conversation")
struct ThreadEntryCopyTests {
    /// An entry as the node serves it, read through the answer of a conversation as the app reads it.
    private func item(_ json: String) throws -> ConversationItem {
        let answer = #"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","readAt":"2026-12-04T09:00:00Z","isAwaitingReply":false,"entries":[\#(json)]}"#
        return try #require(JSONDecoder().decode(ConversationAnswer.self, from: Data(answer.utf8)).entries.first)
    }

    @Test("the owner's message and an agent's reply copy as the exact words, with a link, a newline and white space kept")
    func exactWords() throws {
        let words = "  See https://example.com/a?b=c\n\n  and [go](javascript:x)  "
        let message = try item(#"{"kind":"message","id":"m1","at":"2026-12-04T10:00:00Z","text":\#(String(decoding: JSONEncoder().encode(words), as: UTF8.self)),"state":"queued"}"#)
        let reply = try item(#"{"kind":"reply","id":"r1","at":"2026-12-04T10:01:00Z","text":\#(String(decoding: JSONEncoder().encode(words), as: UTF8.self)),"inReplyTo":["m1"]}"#)
        #expect(ThreadEntry(content: .item(message)).copyText == words)
        #expect(ThreadEntry(content: .item(reply)).copyText == words)
    }

    @Test("a reply that was held back has no words to copy")
    func heldHasNone() throws {
        let held = try item(#"{"kind":"held","id":"h1","at":"2026-12-04T10:02:00Z","inReplyTo":["m1"]}"#)
        #expect(ThreadEntry(content: .item(held)).copyText == nil)
    }
}
