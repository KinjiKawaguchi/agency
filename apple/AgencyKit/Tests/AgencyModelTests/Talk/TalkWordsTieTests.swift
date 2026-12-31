@testable import AgencyModel
import Foundation
import Testing

/// The conversation's words are the web's, letter for letter: each is read from its catalog under `web/src/i18n/ja/`, so that a change on either side fails here, and a word the web
/// adds that the app's conversation does not draw yet does not fail here: the part that draws it compares it. The app's own words (the key custody it keeps in its own sentences, the
/// voice input's) are not compared: the web has no word for them.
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
            ("readAgain", [], W.readAgain),
            ("talkTo", [], W.talkTo),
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
            ("writtenAgain", [], W.writtenAgain),
            ("message.queued", ["Lead"], W.Message.queued("Lead")),
            ("message.queuedAway", ["Lead"], W.Message.queuedAway("Lead")),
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

    @Test("each word of the conversation is the web's, read from the web's file")
    func same() throws {
        let web = try WebWords.named("talk")
        // The words the apps say and the web's list does not are in a file of their own.
        let native = try WebWords.named("talkNative")
        let isNative = { (pair: (key: String, args: [String], app: String)) in native.text(pair.key, pair.args) != nil }
        let differences = native.mismatches(Self.pairs().filter(isNative)) + web.mismatches(Self.pairs().filter { !isNative($0) })
        #expect(differences.isEmpty, Comment(rawValue: differences.joined(separator: "\n")))
    }

    @Test("the link to an agent has the web's words")
    func talkToNamed() throws {
        let web = try WebWords.named("orgUnits")
        #expect(web.text("talkToNamed", "Lead") == Ja.Talk.talkToAgent("Lead"))
    }

    @Test("the line of when a conversation last moved is the web's: the time and 「に送信」 for a message, 「に返信」 for a reply")
    func lastMoved() throws {
        var url = URL(fileURLWithPath: #filePath)
        for _ in 0..<6 { url.deleteLastPathComponent() }
        let source = try String(contentsOf: url.appendingPathComponent("web/src/i18n/ja/talkNative.ts"), encoding: .utf8)
        let line = try #require(source.split(separator: "\n").first { $0.hasPrefix("  last:") }, "the web has no `last` word").description
        // The web's word is a choice between two templates, which the reading of the web's words does not take: the two are read here as written.
        #expect(line.contains("`${when}に送信`") && line.contains("`${when}に返信`"), Comment(rawValue: line))
        #expect(Ja.Talk.last(.message, when: "5 分前") == "5 分前に送信" && Ja.Talk.last(.reply, when: "5 分前") == "5 分前に返信")
        #expect(Ja.Talk.last(.unknown, when: "5 分前") == "5 分前", "a kind this app does not know says the time alone")
    }

    @Test("the line of a message the node never took in its hour is the desk tray's word on the web")
    func unreachable() throws {
        let web = try #require(try WebWords.named("desk").text("tray.unreachable"))
        #expect(Ja.Talk.Kept.unreachable == web)
    }

    @Test("a delivered message has no word of its own: the web dropped it, and so did the app")
    func noDeliveredWord() throws {
        let web = try WebWords.named("talk")
        #expect(web.text("message.delivered", "Lead") == nil)
    }
}
