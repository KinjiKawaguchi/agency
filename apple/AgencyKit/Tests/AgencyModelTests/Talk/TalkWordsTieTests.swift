@testable import AgencyModel
import Foundation
import Testing

/// The conversation's words are the web's, letter for letter: each is read from `web/src/i18n/ja/talk.ts`, so that a change on either side fails here, and a word the web
/// adds fails here until it is compared or named as not in the app's conversation yet. The app's own words (the key custody it keeps in its own sentences, the
/// voice input's) are named below.
@Suite("The conversation's words are the web's")
struct TalkWordsTieTests {
    /// The web's key, its holes filled, and the app's word for it.
    private static func pairs() -> [(key: String, args: [String], app: String)] {
        typealias W = Ja.Talk
        return [
            ("title", [], W.title),
            ("unavailable", [], W.unavailable),
            ("empty", [], W.empty),
            ("teamsMissing", [], W.teamsMissing),
            ("talkTo", [], W.talkTo),
            ("talkToNamed", ["Lead"], W.talkToAgent("Lead")),
            ("awaitingReply", [], W.awaitingReply),
            ("noConversation", [], W.noConversation),
            ("states.working", [], W.state("working") ?? ""),
            ("states.idle", [], W.state("idle") ?? ""),
            ("states.away", [], W.state("away") ?? ""),
            ("conversationWith", ["Lead"], W.conversationWith("Lead")),
            ("team", ["App"], W.team("App")),
            ("reading", [], W.reading),
            ("nothingWritten", [], W.nothingWritten),
            ("awayTitle", ["Lead"], W.awayTitle("Lead")),
            ("away", [], W.away),
            ("waitingFor", ["Lead"], W.waitingFor("Lead")),
            ("earlier", ["12"], W.earlier(12)),
            ("toFirst", [], W.toFirst),
            ("seeInOrg", [], W.seeInOrg),
            ("youWrote", [], W.youWrote),
            ("replyFrom", ["Lead"], W.replyFrom("Lead")),
            ("held", [], W.held),
            ("message.queued", ["Lead"], W.Message.queued("Lead")),
            ("message.queuedAway", ["Lead"], W.Message.queuedAway("Lead")),
            ("message.expired", [], W.Message.expired),
            ("message.refused", [], W.Message.refused),
            ("message.unknown", [], W.Message.unknown),
            ("noReplyYet", [], W.noReplyYet),
            ("composer.field", ["Lead"], W.Composer.field("Lead")),
            ("composer.placeholder", ["Lead"], W.Composer.placeholder("Lead")),
            ("composer.tooLong", ["4,000"], W.Composer.tooLong),
            ("composer.hidden", [], W.Composer.hidden),
            ("voice.offTitle", [], W.Voice.off),
            ("keptState.sending", [], W.Kept.sending),
            ("readFailed", [], W.readFailed),
            ("choose", [], W.choose),
            ("list", [], W.list),
            ("open", ["Lead"], W.open("Lead")),
            ("missing", ["acme", "app"], W.missing(org: "acme", team: "app")),
            ("head.searchHint", [], W.Head.searchHint),
            ("head.searchHintNode", [], W.Head.searchHintNode),
            ("head.searching", [], W.Head.searching),
            ("head.searchFailed", ["HTTP 502"], W.Head.searchFailed("HTTP 502")),
            ("head.searchBefore", [], W.Head.searchBefore),
            ("head.searchAgain", [], W.Head.searchAgain),
            ("head.teams", [], W.Head.teams),
            ("head.agents", ["3", "3"], W.Head.agents(3)),
            ("head.waiting", ["2", "2"], W.Head.waiting(2)),
            ("head.noMatch", [], W.Head.noMatch),
            ("head.query", ["lead app"], W.Head.query("lead app")),
            ("head.removeQuery", ["lead app"], W.Head.removeQuery("lead app")),
            ("head.removeTeam", ["App"], W.Head.removeTeam("App")),
        ]
    }

    /// What the web says that this app says in its own way, or in another part of the app: the list's words (the list is the 会話 entry, agency#1575), the key custody and the
    /// voice input (the app's own sentences, for its own key and its own dictation), the count of the box, and the failures that are worded from the reason given.
    private static let notInTheConversationYet: Set<String> = [
        "lead", "back", "notFound",
        "composer.sendWith", "composer.count", "composer.notSent", "composer.sending", "composer.messageTo",
        "composer.custodyFile", "composer.custodyBrowser", "composer.custodyOff", "composer.custodyTakes", "composer.custodyNames.hardware", "composer.custodyNames.browser", "composer.custodyNames.file", "composer.cannotAdd", "composer.cannotUnsupported",
        "keptState.retrying", "keptState.failed",
        // The send button names the key that sends (Send (⌘ Enter)) and the keys line is gone on the web; the iPhone follows the same design in its own change.
        "composer.sendWith",
        "readAgain",
        // The web's search of the node (its hint, the line while it runs, why it failed and the way to run it again): the iPhone's own search comes with #1805.
        "head.searchHintNode", "head.searching", "head.searchFailed", "head.searchBefore", "head.searchAgain",
        // The line of a reply the agent wrote again after a held one: the iPhone draws it in its own change (the web is first).
        "writtenAgain",
    ]

    @Test("each word of the conversation is the web's, read from the web's file")
    func same() throws {
        let web = try WebWords.named("talk")
        for (key, args, app) in Self.pairs() {
            let word = try #require(web.text(key, args), "the web has no \(key)")
            #expect(app == word, "\(key): the app says \(app), the web says \(word)")
        }
    }

    @Test("every word of the web's file is either compared here or named as not in the conversation yet, so a new one is looked at when it is first written")
    func nothingUnseen() throws {
        let web = try WebWords.named("talk")
        let voice = Set(web.entries.keys.filter { $0.hasPrefix("voice.") })
        let seen = Set(Self.pairs().map(\.key)).union(Self.notInTheConversationYet).union(voice)
        #expect(Set(web.entries.keys).subtracting(seen).isEmpty, "the web has words that are neither compared nor named: \(Set(web.entries.keys).subtracting(seen).sorted())")
        #expect(seen.subtracting(voice).subtracting(Set(web.entries.keys)).isEmpty, "named here and gone from the web: \(seen.subtracting(voice).subtracting(Set(web.entries.keys)).sorted())")
    }

    @Test("the line of when a conversation last moved is the web's: the time and 「に送信」 for a message, 「に返信」 for a reply")
    func lastMoved() throws {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        let source = try String(contentsOf: url.appendingPathComponent("web/src/i18n/ja/talk.ts"), encoding: .utf8)
        let line = try #require(source.split(separator: "\n").first { $0.hasPrefix("  last:") }, "the web has no `last` word").description
        // The web's word is a choice between two templates, which the reading of the web's words does not take: the two are read here as written.
        #expect(line.contains("`${when}に送信`") && line.contains("`${when}に返信`"), Comment(rawValue: line))
        #expect(Ja.Talk.last(.message, when: "5 分前") == "5 分前に送信" && Ja.Talk.last(.reply, when: "5 分前") == "5 分前に返信")
        #expect(Ja.Talk.last(.unknown, when: "5 分前") == "5 分前", "a kind this app does not know says the time alone")
    }

    @Test("a delivered message has no word of its own: the web dropped it, and so did the app")
    func noDeliveredWord() throws {
        let web = try WebWords.named("talk")
        #expect(web.text("message.delivered", "Lead") == nil)
    }
}
