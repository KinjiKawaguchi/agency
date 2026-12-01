import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class MemorySeen: InboxSeenStorage, @unchecked Sendable {
    private let lock = NSLock()
    private var kept: [String: Int]
    private var _saves = 0

    init(_ kept: [String: Int] = [:]) { self.kept = kept }
    var saves: Int { lock.withLock { _saves } }
    func load() -> [String: Int] { lock.withLock { kept } }
    func save(_ seen: [String: Int]) { lock.withLock { kept = seen; _saves += 1 } }
}

@MainActor
@Suite("The replies of the inbox that the owner has seen")
struct InboxSeenTests {
    private nonisolated static func request(_ id: String, thread: [(who: String, text: String)]) -> [String: Any] {
        [
            "id": id, "kind": "proposal", "title": "Pick a date \(id)", "context": "", "from": "lead", "createdAt": "2026-11-24T12:00:00Z", "blocks": [],
            "options": [], "answerWith": ["kind": "answer", "target": id],
            "thread": thread.map { message in
                var entry: [String: Any] = ["from": message.who, "text": message.text, "at": "2026-11-24T13:00:00Z"]
                if message.who == "owner" { entry["by"] = Teams.reader }
                return entry
            },
        ]
    }

    private func items(_ thread: [(who: String, text: String)], id: String = "a") -> [DeskItem] {
        Desk.openItems([Teams.team(mine: [id], addRequests: [Self.request(id, thread: thread)])]).filter { $0.request.id == id }
    }

    private let comment = (who: "owner", text: "What about Friday?")
    private let reply = (who: "lead", text: "Friday works.")

    @Test("a request holds its first post and every message after it, and a reply is a message the viewer did not write")
    func counts() throws {
        let item = try #require(items([comment, reply, (who: "backend", text: "Me too.")]).first)
        #expect(item.postCount == 4 && item.replyCount == 2)
        #expect(item.threadIsFromViewer == [true, false, false])
        let alone = try #require(items([]).first)
        #expect(alone.postCount == 1 && alone.replyCount == 0)
    }

    @Test("a request met for the first time is read up to what it holds, and only what comes after is new")
    func firstMeeting() throws {
        let seen = InboxSeen(storage: MemorySeen())
        let before = try #require(items([reply]).first)
        #expect(seen.unread(for: before) == 0, "not met yet: nothing is claimed")
        seen.observe([before], isComplete: true)
        #expect(seen.unread(for: before) == 0)
        let after = try #require(items([reply, (who: "backend", text: "Me too."), comment]).first)
        #expect(seen.unread(for: after) == 1, "the comment of the owner's own is no reply")
        let later = try #require(items([reply, (who: "backend", text: "Me too."), (who: "lead", text: "Done.")]).first)
        #expect(seen.unread(for: later) == 2)
    }

    @Test("opening a request sees its replies, and what the owner has seen is kept")
    func opening() throws {
        let storage = MemorySeen()
        let seen = InboxSeen(storage: storage)
        let first = try #require(items([reply]).first)
        seen.observe([first], isComplete: true)
        let grown = try #require(items([reply, (who: "lead", text: "Done.")]).first)
        #expect(seen.unread(for: grown) == 1)
        seen.markSeen(grown)
        #expect(seen.unread(for: grown) == 0)
        #expect(InboxSeen(storage: storage).unread(for: grown) == 0 && InboxSeen(storage: storage).counts == [grown.id: 2])
        let saves = storage.saves
        seen.markSeen(grown)
        #expect(storage.saves == saves, "nothing changed, nothing is written")
    }

    @Test("fewer replies than were seen (one taken back) are no negative count")
    func fewerThanSeen() throws {
        let seen = InboxSeen(storage: MemorySeen())
        let two = try #require(items([reply, (who: "lead", text: "Done.")]).first)
        seen.observe([two], isComplete: true)
        let one = try #require(items([reply]).first)
        #expect(seen.unread(for: one) == 0)
    }

    @Test("a team that could not be read keeps what the owner saw of its requests")
    func unreadableTeam() async throws {
        let key = DeskItem.key(org: "acme", team: "app", request: "r-seen")
        let source = DeskStoreTests.FakeSource()
        source.set(snapshot: { _, _ in throw NodeError.http(status: 503, message: "down") })
        let store = DeskStore(
            source: source, signer: DeskStoreTests.FakeSigner(), outbox: DecisionOutbox(storage: MemoryOutboxStorage(), submitter: DeskStoreTests.FakeSubmitter()),
            storage: DeskStoreTests.MemoryStorage(), retry: .never, seen: InboxSeen(storage: MemorySeen([key: 1]))
        )
        await store.refresh()
        #expect(!store.teamFailures.isEmpty)
        #expect(store.seen.counts == [key: 1], "it was not asked, so it is not gone")
    }

    @Test("while the first read is on, what the owner saw of a team that has not answered yet is kept")
    func whileTheFirstReadIsOn() async throws {
        let two = """
        {"account":{"fingerprint":"x","id":"alice","label":"A"},"funding":[],"orgs":[{"id":"acme","isRoot":true,"label":"Acme","teams":[
        {"id":"app","label":"app","location":"local","viewer":"owner"},{"id":"web","label":"web","location":"local","viewer":"owner"}]}]}
        """
        let source = DeskStoreTests.FakeSource()
        source.set(me: .success(try JSONDecoder().decode(Me.self, from: Data(two.utf8))))
        // Each team has its own request: acme:app:r-1 and acme:web:r-web.
        let appKey = DeskItem.key(org: "acme", team: "app", request: "r-1"), webKey = DeskItem.key(org: "acme", team: "web", request: "r-web")
        source.set(snapshot: { _, team in
            var snapshot = try Fixture.object("team-snapshot-local")
            var view = snapshot["view"] as! [String: Any]
            view["team"] = team
            if team == "web" {
                view["requests"] = [InboxSeenTests.request("r-web", thread: [(who: "lead", text: "one"), (who: "lead", text: "two")])]
                snapshot["mine"] = ["r-web"]
            }
            snapshot["view"] = view
            return try JSONDecoder().decode(TeamSnapshot.self, from: JSONSerialization.data(withJSONObject: snapshot))
        })
        source.hold(team: "web")
        // The owner has seen one reply of the web team's request, which has two now: one is new.
        let store = DeskStore(
            source: source, signer: DeskStoreTests.FakeSigner(), outbox: DecisionOutbox(storage: MemoryOutboxStorage(), submitter: DeskStoreTests.FakeSubmitter()),
            storage: DeskStoreTests.MemoryStorage(), retry: .never, seen: InboxSeen(storage: MemorySeen([webKey: 1, appKey: 0]))
        )
        let reading = Task { await store.refresh() }
        await waitUntil { source.isHoldingTeam && !store.teams.isEmpty }
        #expect(store.seen.counts[webKey] == 1, "the web team has not answered: what the owner saw of it is not forgotten")
        source.releaseTeam()
        await reading.value
        let item = try #require(store.item(webKey))
        #expect(store.seen.unread(for: item) == 1, "the reply that came while the app was closed is new")
    }

    @Test("when every team has answered and a request is gone from the read, what the owner saw of it is forgotten")
    func goneThroughTheDesk() async throws {
        let source = DeskStoreTests.FakeSource()
        let thread = Locked<[(who: String, text: String)]>([reply])
        let isThere = Locked(true)
        source.set(snapshot: { _, _ in
            Teams.snapshot(mine: isThere.value ? ["r-seen"] : [], addRequests: isThere.value ? [InboxSeenTests.request("r-seen", thread: thread.value)] : [])
        })
        let store = DeskStore(
            source: source, signer: DeskStoreTests.FakeSigner(), outbox: DecisionOutbox(storage: MemoryOutboxStorage(), submitter: DeskStoreTests.FakeSubmitter()),
            storage: DeskStoreTests.MemoryStorage(), retry: .never, seen: InboxSeen(storage: MemorySeen())
        )
        await store.refresh()
        let key = DeskItem.key(org: "acme", team: "app", request: "r-seen")
        #expect(store.seen.counts[key] == 1)
        // Decided elsewhere: the request is no longer the owner's, and the read says so.
        isThere.set(false)
        await store.refresh()
        #expect(store.item(key) == nil)
        #expect(store.seen.counts[key] == nil, "gone, so forgotten")
    }

    @Test("a request that is gone is forgotten when every team was read, and kept when one could not be")
    func forgetting() throws {
        let seen = InboxSeen(storage: MemorySeen())
        let a = try #require(items([reply], id: "a").first)
        let b = try #require(items([reply], id: "b").first)
        seen.observe([a, b], isComplete: true)
        seen.observe([a], isComplete: false)
        #expect(seen.counts.count == 2, "a team that did not answer may still hold it")
        seen.observe([a], isComplete: true)
        #expect(seen.counts == [a.id: 1])
        seen.forget()
        #expect(seen.counts.isEmpty)
    }

    @Test("the desk marks a request that gets a reply after it was read, and the mark goes when the request is looked at")
    func throughTheDesk() async throws {
        let source = DeskStoreTests.FakeSource()
        let ids = ["r-seen"]
        let thread = Locked<[(who: String, text: String)]>([reply])
        source.set(snapshot: { _, _ in Teams.snapshot(mine: ids, addRequests: [InboxSeenTests.request("r-seen", thread: thread.value)]) })
        let store = DeskStore(
            source: source, signer: DeskStoreTests.FakeSigner(),
            outbox: DecisionOutbox(storage: MemoryOutboxStorage(), submitter: DeskStoreTests.FakeSubmitter()),
            storage: DeskStoreTests.MemoryStorage(), retry: .never, seen: InboxSeen(storage: MemorySeen())
        )
        await store.refresh()
        let key = DeskItem.key(org: "acme", team: "app", request: "r-seen")
        #expect(try #require(store.item(key)).replyCount == 1)
        #expect(store.seen.unread(for: try #require(store.item(key))) == 0, "met for the first time")
        thread.set([reply, (who: "lead", text: "One more thing.")])
        await store.refresh()
        let item = try #require(store.item(key))
        #expect(store.seen.unread(for: item) == 1)
        store.seen.markSeen(item)
        #expect(store.seen.unread(for: item) == 0)
    }
}

/// A value that the snapshot closure reads while the test changes it.
private final class Locked<Value>: @unchecked Sendable {
    private let lock = NSLock()
    private var stored: Value
    init(_ value: Value) { stored = value }
    var value: Value { lock.withLock { stored } }
    func set(_ value: Value) { lock.withLock { stored = value } }
}
