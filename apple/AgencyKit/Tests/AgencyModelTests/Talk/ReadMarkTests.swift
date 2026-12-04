@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

/// What the owner has read of a conversation is moved on the node, as the web does it (`useReadMark`): the same cases.
@Suite("The read mark of a conversation")
@MainActor
struct ReadMarkTests {
    /// The node's answer to a read mark, in turn, and what it was asked.
    final class Marks: ConversationReadSource, @unchecked Sendable {
        private let lock = NSLock()
        private var _answers: [Result<Int, Error>]
        private var _asked: [String] = []
        init(_ answers: [Result<Int, Error>]) { _answers = answers }
        var asked: [String] { lock.withLock { _asked } }

        func markConversationRead(org: String, team: String, talkWith: String, through entry: String) async throws -> Int {
            try lock.withLock {
                _asked.append("\(org)/\(team)/\(talkWith) \(entry)")
                return try (_answers.isEmpty ? .success(0) : _answers.removeFirst()).get()
            }
        }
    }

    private let node = FakeTalkNode(devices: try! deviceList(key: "x"))
    private let list = conversationList(String(decoding: try! talkSample("conversation-list"), as: UTF8.self))

    private func talk(canCount: Bool = true) async -> TalkStore {
        node.capabilities = canCount ? ["agentMessages", "conversationUnread"] : ["agentMessages"]
        node.listAnswer = .success(list)
        let store = TalkStore(source: node, retry: .never)
        await store.refresh()
        return store
    }

    private func readMark(_ marks: Marks, _ talk: TalkStore) -> ReadMark {
        ReadMark(source: marks, isOffered: { talk.canCountUnread }, apply: { org, team, talkWith, unread in talk.setUnread(unread, org: org, team: team, talkWith: talkWith) })
    }

    private func conversation(_ mark: ReadMark?, talkWith: String = "lead", answer: ConversationAnswer? = nil) -> ConversationStore {
        node.conversationAnswer = .success(answer ?? conversationAnswer(String(decoding: talkSample("conversation.client"), as: UTF8.self)))
        return ConversationStore(
            org: "acme", team: "app", talkWith: talkWith, agentLabel: "Lead", source: node,
            outbox: MessageOutbox(storage: MemoryMessageStorage(), submitter: node), retry: .never, readMark: mark
        )
    }

    private func seen(_ store: ConversationStore) async {
        await store.refresh()
        store.setEndOnScreen(true)
        await store.markNewestRead()
    }

    @Test("the mark moves to the newest entry once it has been in view, and the list takes the count the node answers, in that row alone")
    func movesToTheNewest() async throws {
        let talk = await talk()
        let marks = Marks([.success(4)])
        let store = conversation(readMark(marks, talk))
        await seen(store)
        let newest = try #require(store.answer?.entries.last?.id)
        #expect(marks.asked == ["acme/app/lead \(newest)"])
        #expect(talk.agents.first { $0.talkWith == "lead" }?.unread == 4)
        #expect(talk.agents.filter { $0.talkWith != "lead" }.allSatisfy { $0.unread == nil }, "no other row is touched")
    }

    @Test("it is sent once for each newest entry, not again while the screen stays")
    func onceForEachNewest() async {
        let talk = await talk()
        let marks = Marks([.success(0), .success(0)])
        let store = conversation(readMark(marks, talk))
        await seen(store)
        await store.markNewestRead()
        await store.refresh()
        #expect(marks.asked.count == 1)
    }

    @Test("it is not sent before the end has been in view, while the app is not in front, or while the thread is still being read")
    func notUntilSeen() async {
        let talk = await talk()
        let marks = Marks([])
        let store = conversation(readMark(marks, talk))
        await store.refresh()
        await store.markNewestRead()
        #expect(marks.asked.isEmpty, "the end is not in view")
        store.setEndOnScreen(true)
        store.setInFront(false)
        await store.markNewestRead()
        #expect(marks.asked.isEmpty, "the app is not in front")
        let reading = conversation(readMark(marks, talk), answer: conversationAnswer(#"{"org":"acme","team":"app","teamLabel":"App","talkWith":"lead","label":"Lead","isAwaitingReply":false,"entries":[{"kind":"reply","id":"r-1","at":"2026-11-27T09:02:00Z","text":"x","inReplyTo":[]}]}"#))
        await seen(reading)
        #expect(marks.asked.isEmpty, "a thread the node has not read is a bar, and a bar is not seen")
    }

    @Test("it sends nothing, and the list has no count, on a node that does not list conversationUnread")
    func noCapability() async {
        let talk = await talk(canCount: false)
        let marks = Marks([])
        await seen(conversation(readMark(marks, talk)))
        #expect(marks.asked.isEmpty && talk.agents.allSatisfy { $0.unread == nil })
    }

    @Test("a refusal (403) stops it for good, in the conversation opened next too, and says nothing")
    func refused() async {
        let talk = await talk()
        let marks = Marks([.failure(NodeError.http(status: 403, message: "guest"))])
        let mark = readMark(marks, talk)
        await seen(conversation(mark))
        #expect(mark.isRefused && marks.asked.count == 1)
        await seen(conversation(mark, talkWith: "swe-1"))
        #expect(marks.asked.count == 1, "no more is sent for as long as the session lives")
    }

    @Test("an entry the node does not hold (404) is let go, and is not tried again")
    func letGo() async {
        let talk = await talk()
        let marks = Marks([.failure(NodeError.http(status: 404, message: "no such entry"))])
        let store = conversation(readMark(marks, talk))
        await seen(store)
        await store.markNewestRead()
        await store.refresh()
        #expect(marks.asked.count == 1 && talk.agents.allSatisfy { $0.unread == nil })
    }

    @Test("any other failure is silent, the count stays as the node gave it, and it is tried again")
    func triedAgain() async {
        let talk = await talk()
        let marks = Marks([.failure(NodeError.http(status: 503, message: "busy")), .success(1)])
        let store = conversation(readMark(marks, talk))
        await seen(store)
        #expect(marks.asked.count == 1 && talk.agents.allSatisfy { $0.unread == nil })
        await store.markNewestRead()
        #expect(marks.asked.count == 2 && talk.agents.first { $0.talkWith == "lead" }?.unread == 1)
    }

    @Test("a conversation with no mark kept (a store made without one) reads as it did")
    func withoutAMark() async {
        let store = conversation(nil)
        await seen(store)
        #expect(store.loading == .loaded)
    }

    @Test("the list takes the node's count for one conversation, and keeps every other row and the teams it could not read")
    func settingUnread() {
        let next = list.settingUnread(5, org: "acme", team: "app", talkWith: "swe-1")
        #expect(next.agents.map(\.unread) == list.agents.map { $0.talkWith == "swe-1" ? 5 : $0.unread })
        #expect(next.agents.map(\.talkWith) == list.agents.map(\.talkWith) && next.unavailable == list.unavailable)
        #expect(list.settingUnread(5, org: "acme", team: "app", talkWith: "nobody") == list, "a row the list does not hold is not made")
    }
}
