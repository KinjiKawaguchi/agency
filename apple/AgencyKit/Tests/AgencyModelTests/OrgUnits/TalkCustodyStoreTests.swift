@testable import AgencyAPI
@testable import AgencyModel
import AgencyProtocol
import Foundation
import Testing

private final class FakeSource: TalkCustodySource, @unchecked Sendable {
    private let lock = NSLock()
    private var capabilities = ["talkCustodyChanges"]
    private var me: Result<Me, any Error> = .failure(NodeError.http(status: 500, message: nil))
    private var answer: Result<TalkCustodyAnswer, any Error> = .failure(NodeError.http(status: 500, message: nil))
    private(set) var sent: [String] = []
    private(set) var aboutReads = 0
    private var holdsNextRead = false
    private var gate: CheckedContinuation<Void, Never>?

    /// The next `me()` waits until `releaseRead()`.
    func holdNextRead() { lock.withLock { holdsNextRead = true } }
    var isHoldingRead: Bool { lock.withLock { gate != nil } }
    func releaseRead() {
        let waiting = lock.withLock { () -> CheckedContinuation<Void, Never>? in defer { gate = nil }; return gate }
        waiting?.resume()
    }

    func set(capabilities: [String]) { lock.withLock { self.capabilities = capabilities } }
    func set(me: Result<Me, any Error>) { lock.withLock { self.me = me } }
    func set(answer: Result<TalkCustodyAnswer, any Error>) { lock.withLock { self.answer = answer } }

    func about() async throws -> About {
        About(capabilities: lock.withLock { aboutReads += 1; return capabilities })
    }

    func me() async throws -> Me {
        let waits = lock.withLock { () -> Bool in defer { holdsNextRead = false }; return holdsNextRead }
        if waits { await withCheckedContinuation { continuation in lock.withLock { gate = continuation } } }
        return try lock.withLock { try me.get() }
    }

    func setTalkCustody(org: String, team: String, custody: [Custody]) async throws -> TalkCustodyAnswer {
        try lock.withLock {
            sent.append("\(org)/\(team) \(custody.map(\.rawValue).joined(separator: ","))")
            return try answer.get()
        }
    }
}

@MainActor
@Suite("Who may write to a team's agents, asked from the app")
struct TalkCustodyStoreTests {
    private static func me(isRoot: Bool = true, guest: Bool = false, held: [String] = []) throws -> Me {
        let guestPart = guest ? #","guest":{"member":"carol","org":"acme"}"# : ""
        let json = #"{"account":{"fingerprint":"x","id":"alice","label":"Alice"},"funding":[],"orgs":[{"id":"acme","label":"Acme","isRoot":\#(isRoot),"teams":[]}],"rootChanges":[\#(held.joined(separator: ","))]\#(guestPart)}"#
        return try JSONDecoder().decode(Me.self, from: Data(json.utf8))
    }

    private static func change(_ id: String, team: String = "dev", custody: String = #"["hardware","browser"]"#, org: String = "acme", kind: String = "setTalkCustody") -> String {
        #"{"id":"\#(id)","org":"\#(org)","what":"x","receivedAt":"2026-12-24T10:00:00Z","kind":"\#(kind)","team":"\#(team)","custody":\#(custody)}"#
    }

    private func store(_ source: FakeSource, held: [String] = []) async throws -> TalkCustodyStore {
        source.set(me: .success(try Self.me(held: held)))
        let store = TalkCustodyStore(source: source)
        await store.refresh(org: "acme")
        return store
    }

    @Test("it is loading until the node answers, then shown to the owner of the root key")
    func owner() async throws {
        let source = FakeSource()
        #expect(TalkCustodyStore(source: source).standing(org: "acme") == .loading)
        let store = try await store(source)
        #expect(store.standing(org: "acme") == .shown)
        #expect(store.waiting(org: "acme", team: "dev") == nil)
    }

    @Test("a node without the root key, a guest, and a node without the capability show nothing")
    func others() async throws {
        for (isRoot, guest, capabilities) in [(false, false, ["talkCustodyChanges"]), (true, true, ["talkCustodyChanges"]), (true, false, ["unitBudgetChanges"])] {
            let source = FakeSource()
            source.set(capabilities: capabilities)
            source.set(me: .success(try Self.me(isRoot: isRoot, guest: guest)))
            let store = TalkCustodyStore(source: source)
            await store.refresh(org: "acme")
            #expect(store.standing(org: "acme") == .hidden, "root \(isRoot), guest \(guest), \(capabilities)")
        }
    }

    @Test("an org the node refuses is hidden and not asked again", arguments: [403, 404])
    func refusedRead(status: Int) async {
        let source = FakeSource()
        source.set(me: .failure(NodeError.http(status: status, message: nil)))
        let store = TalkCustodyStore(source: source)
        await store.refresh(org: "acme")
        await store.refresh(org: "acme")
        #expect(store.standing(org: "acme") == .hidden)
        #expect(source.aboutReads == 1)
    }

    @Test("a first read that failed is said, and a later one that failed keeps what was known")
    func failedReads() async throws {
        let source = FakeSource()
        source.set(me: .failure(NodeError.http(status: 500, message: nil)))
        let store = TalkCustodyStore(source: source)
        await store.refresh(org: "acme")
        guard case .unreadable(let why) = store.standing(org: "acme") else {
            Issue.record("the failed first read is not said")
            return
        }
        #expect(!why.isEmpty)
        source.set(me: .success(try Self.me(held: [Self.change("c1")])))
        await store.refresh(org: "acme")
        source.set(me: .failure(NodeError.http(status: 500, message: nil)))
        await store.refresh(org: "acme")
        #expect(store.standing(org: "acme") == .shown)
        #expect(store.waiting(org: "acme", team: "dev") == true)
    }

    @Test("the newest held change of the team is the one that waits, and another team's, org's or kind's is not")
    func held() async throws {
        let held = [
            Self.change("c1"), Self.change("c2", custody: #"["hardware"]"#), Self.change("c3", team: "ops"), Self.change("c4", team: "app", org: "beta"),
            Self.change("c5", team: "web", kind: "setAim"),
        ]
        let store = try await store(FakeSource(), held: held)
        #expect(store.waiting(org: "acme", team: "dev") == false)
        #expect(store.waiting(org: "acme", team: "ops") == true)
        #expect(store.waiting(org: "acme", team: "app") == nil)
        #expect(store.waiting(org: "acme", team: "web") == nil)
    }

    @Test("a change asks for the list it says, and a held one waits until a read made after it")
    func sends() async throws {
        let source = FakeSource()
        let store = try await store(source)
        source.set(answer: .success(.held(pending: "h-1")))
        #expect(await store.send(org: "acme", team: "dev", letsBrowsers: true) == .held(pending: "h-1"))
        #expect(store.waiting(org: "acme", team: "dev") == true)
        #expect(await store.send(org: "acme", team: "ops", letsBrowsers: false) != nil)
        #expect(source.sent == ["acme/dev hardware,browser", "acme/ops hardware"])
        await store.refresh(org: "acme")
        #expect(store.waiting(org: "acme", team: "dev") == nil, "the desk read after it holds no change")
    }

    @Test("a read that was under way when the change was sent does not end its wait, a read made after it does")
    func readUnderWay() async throws {
        let source = FakeSource()
        let store = try await store(source)
        source.set(answer: .success(.held(pending: "h-1")))
        source.holdNextRead()
        let reading = Task { await store.refresh(org: "acme") }
        while !source.isHoldingRead { await Task.yield() }
        _ = await store.send(org: "acme", team: "dev", letsBrowsers: true)
        source.releaseRead()
        await reading.value
        #expect(store.waiting(org: "acme", team: "dev") == true)
        await store.refresh(org: "acme")
        #expect(store.waiting(org: "acme", team: "dev") == nil)
    }

    @Test("a failure said of a change is over once a read shows the node holds one for the team, and stays for another team")
    func failureAfterHeld() async throws {
        let source = FakeSource()
        let store = try await store(source)
        source.set(answer: .failure(URLError(.timedOut)))
        _ = await store.send(org: "acme", team: "dev", letsBrowsers: true)
        _ = await store.send(org: "acme", team: "ops", letsBrowsers: true)
        #expect(store.failure(org: "acme", team: "dev") != nil)
        source.set(me: .success(try Self.me(held: [Self.change("c1")])))
        await store.refresh(org: "acme")
        #expect(store.failure(org: "acme", team: "dev") == nil)
        #expect(store.failure(org: "acme", team: "ops") != nil)
    }

    @Test("a change the key signed at once waits for nothing")
    func signedAtOnce() async throws {
        let source = FakeSource()
        let store = try await store(source)
        source.set(answer: .success(.changed(org: "acme", team: "dev", version: 3)))
        #expect(await store.send(org: "acme", team: "dev", letsBrowsers: false) == .changed(org: "acme", team: "dev", version: 3))
        #expect(store.waiting(org: "acme", team: "dev") == nil)
    }

    @Test("a busy node is said as busy, and any other failure as nothing changed with the node's answer")
    func failures() async throws {
        let source = FakeSource()
        let store = try await store(source)
        source.set(answer: .failure(NodeError.http(status: 503, message: nil)))
        #expect(await store.send(org: "acme", team: "dev", letsBrowsers: true) == nil)
        #expect(store.failure(org: "acme", team: "dev") == Ja.TalkCustody.busy)
        source.set(answer: .failure(NodeError.http(status: 409, message: "a change waits")))
        _ = await store.send(org: "acme", team: "dev", letsBrowsers: true)
        #expect(store.failure(org: "acme", team: "dev") == Ja.TalkCustody.notChanged + WriteFailure.tail(status: 409, reason: "a change waits"))
        #expect(!store.isRefused(org: "acme", team: "dev"))
        #expect(store.waiting(org: "acme", team: "dev") == nil)
    }

    @Test("a change the node refuses to take from this viewer is not sent again", arguments: [403, 404])
    func refusedSend(status: Int) async throws {
        let source = FakeSource()
        let store = try await store(source)
        source.set(answer: .failure(NodeError.http(status: status, message: nil)))
        _ = await store.send(org: "acme", team: "dev", letsBrowsers: true)
        _ = await store.send(org: "acme", team: "dev", letsBrowsers: true)
        #expect(store.isRefused(org: "acme", team: "dev"))
        #expect(source.sent.count == 1)
        #expect(store.standing(org: "acme") == .shown, "the section stays, with what happened")
    }
}
