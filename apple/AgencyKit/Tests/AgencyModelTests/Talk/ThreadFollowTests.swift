import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

@Suite("Following a new entry of a conversation")
struct ThreadFollowTests {
    /// An entry as the node serves it, read through the answer of a conversation as the app reads it.
    private func entry(_ json: String) throws -> ThreadEntry {
        let answer = #"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","readAt":"2026-12-04T09:00:00Z","isAwaitingReply":false,"entries":[\#(json)]}"#
        return ThreadEntry(content: .item(try #require(JSONDecoder().decode(ConversationAnswer.self, from: Data(answer.utf8)).entries.first)))
    }

    private func reply() throws -> ThreadEntry {
        try entry(#"{"kind":"reply","id":"r2","at":"2026-12-04T10:01:00Z","text":"Done.","inReplyTo":["m1"]}"#)
    }

    private func ownMessage() throws -> ThreadEntry {
        try entry(#"{"kind":"message","id":"m2","at":"2026-12-04T10:02:00Z","text":"Thanks.","state":"queued"}"#)
    }

    @Test("scrolled up, a new reply leaves the position where it is")
    func replyWhileReadingOlder() throws {
        let reply = try reply()
        let held = try entry(#"{"kind":"held","id":"h1","at":"2026-12-04T10:02:00Z","inReplyTo":["m1"]}"#)
        #expect(ThreadFollow.after(previousLast: "m1", newLast: reply, isEndOnScreen: false, reducesMotion: false) == .stay)
        #expect(ThreadFollow.after(previousLast: "m1", newLast: held, isEndOnScreen: false, reducesMotion: true) == .stay)
    }

    @Test("at the end, a new reply is followed, without animation under Reduce Motion")
    func replyAtTheEnd() throws {
        let reply = try reply()
        #expect(ThreadFollow.after(previousLast: "m1", newLast: reply, isEndOnScreen: true, reducesMotion: false) == .glide)
        #expect(ThreadFollow.after(previousLast: "m1", newLast: reply, isEndOnScreen: true, reducesMotion: true) == .jump)
    }

    @Test("the owner's own message is followed wherever the reader is")
    func ownMessageAlwaysFollowed() throws {
        let message = try ownMessage()
        #expect(message.isOwners)
        #expect(ThreadFollow.after(previousLast: "r1", newLast: message, isEndOnScreen: false, reducesMotion: false) == .glide)
        #expect(ThreadFollow.after(previousLast: "r1", newLast: message, isEndOnScreen: false, reducesMotion: true) == .jump)
    }

    @Test("the first fill goes to the newest entry without animation, wherever the empty list stood")
    func firstFill() throws {
        let reply = try reply()
        #expect(ThreadFollow.after(previousLast: nil, newLast: reply, isEndOnScreen: false, reducesMotion: false) == .jump)
        #expect(ThreadFollow.after(previousLast: nil, newLast: reply, isEndOnScreen: true, reducesMotion: false) == .jump)
    }

    @Test("an emptied thread moves nothing")
    func nothingLast() {
        #expect(ThreadFollow.after(previousLast: "m1", newLast: nil, isEndOnScreen: true, reducesMotion: false) == .stay)
    }

    @Test("a reply and one held back are the agent's, not the owner's")
    func whoWrote() throws {
        #expect(try !reply().isOwners)
        #expect(try !entry(#"{"kind":"held","id":"h1","at":"2026-12-04T10:02:00Z","inReplyTo":["m1"]}"#).isOwners)
    }
}
