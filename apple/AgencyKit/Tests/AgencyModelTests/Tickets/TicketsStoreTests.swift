@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class FakeTicketsSource: TicketsSource, @unchecked Sendable {
    static let twoOrgs = """
    {"account":{"fingerprint":"x","id":"alice","label":"A"},"funding":[],"orgs":[
    {"id":"acme","isRoot":true,"label":"Acme","teams":[{"id":"app","label":"App","location":"local","viewer":"owner"}]},
    {"id":"lab","isRoot":false,"label":"Lab","teams":[]}]}
    """

    private let lock = NSLock()
    private var _me: Result<Me, Error> = .success(try! JSONDecoder().decode(Me.self, from: Data(FakeTicketsSource.twoOrgs.utf8)))
    private var _capabilities: [String] = ["tickets"]
    private var _aboutError: Error?
    private var _answers: [String: Result<OrgTicketsAnswer, Error>] = [:]
    private var _delays: [String: Duration] = [:]
    private var _asked: [String] = []

    var asked: [String] { lock.withLock { _asked } }
    func set(me: Result<Me, Error>) { lock.withLock { _me = me } }
    func set(capabilities: [String]) { lock.withLock { _capabilities = capabilities } }
    func set(aboutError: Error?) { lock.withLock { _aboutError = aboutError } }
    func set(_ org: String, _ answer: Result<OrgTicketsAnswer, Error>) { lock.withLock { _answers[org] = answer } }
    func delay(_ org: String, _ delay: Duration) { lock.withLock { _delays[org] = delay } }

    func me() async throws -> Me { try lock.withLock { try _me.get() } }
    func about() async throws -> About {
        try lock.withLock {
            if let error = _aboutError { throw error }
            return About(capabilities: _capabilities)
        }
    }
    func orgTickets(org: String) async throws -> OrgTicketsAnswer {
        let delay = lock.withLock { _delays[org] }
        if let delay { try await Task.sleep(for: delay) }
        return try lock.withLock {
            _asked.append(org)
            return try (_answers[org] ?? .success(Self.sample(org))).get()
        }
    }

    /// The node's own answer, for `org`.
    static func sample(_ org: String) -> OrgTicketsAnswer {
        let sample = Fixture.decode(OrgTicketsAnswer.self, "tickets")
        return OrgTicketsAnswer(org: org, generatedAt: sample.generatedAt, teams: sample.teams, unavailable: sample.unavailable)
    }
}

private final class Clock: @unchecked Sendable {
    private let lock = NSLock()
    private var _now = Date(timeIntervalSince1970: 1_795_000_000)
    var now: Date { lock.withLock { _now } }
    func advance(_ seconds: TimeInterval) { lock.withLock { _now = _now.addingTimeInterval(seconds) } }
}

@MainActor
@Suite("The owner's screen of all the work")
struct TicketsStoreTests {
    private let source = FakeTicketsSource()
    private let clock = Clock()
    private func store() -> TicketsStore { TicketsStore(source: source, retry: .never, now: { [clock] in clock.now }) }
    private let down = NodeError.http(status: 503, message: "the node is down")

    @Test("the owner of a node that lists the capability has the screen, every org in the account's order, in the order work is handed out")
    func available() async throws {
        let store = store()
        await store.refresh()
        #expect(store.isAvailable && store.hasRead && store.failureReason == nil)
        #expect(store.orgs.map(\.id) == ["acme", "lab"] && store.orgs.map(\.label) == ["Acme", "Lab"])
        let org = try #require(store.orgs.first)
        #expect(org.readAt == clock.now && org.failure == nil && !org.isStale && org.answer == FakeTicketsSource.sample("acme"))
    }

    @Test("the orgs keep the account's order whichever read finishes first")
    func order() async {
        source.delay("acme", .milliseconds(200))
        let store = store()
        await store.refresh()
        #expect(source.asked == ["lab", "acme"], "lab's read finished first")
        #expect(store.orgs.map(\.id) == ["acme", "lab"])
    }

    @Test("a node that does not list the capability is not asked, and there is no screen")
    func noCapability() async {
        source.set(capabilities: ["history"])
        let store = store()
        await store.refresh()
        #expect(!store.isAvailable && store.orgs.isEmpty && store.failureReason == nil)
        #expect(store.hasRead, "the node answered: it has no tickets to give")
        #expect(source.asked.isEmpty)
    }

    @Test("a refusal (anyone but the owner, or an org that is not theirs) is no screen and no word of it")
    func refused() async {
        for status in [403, 404] {
            for org in ["acme", "lab"] { source.set(org, .failure(NodeError.http(status: status, message: "no"))) }
            let store = store()
            await store.refresh()
            #expect(!store.isAvailable && store.orgs.isEmpty && store.failureReason == nil && store.hasRead, "\(status)")
        }
    }

    @Test("a first read that fails has not answered, and says why")
    func failedFirstRead() async {
        for org in ["acme", "lab"] { source.set(org, .failure(down)) }
        let store = store()
        await store.refresh()
        #expect(!store.hasRead && !store.isAvailable && store.orgs.isEmpty)
        #expect(store.failureReason == DeskStore.reason(down))
    }

    @Test("when one org fails and was never read, it is shown as unreadable with the reason, and the others as read")
    func someOrgsFailNeverRead() async throws {
        source.set("lab", .failure(down))
        let store = store()
        await store.refresh()
        #expect(store.hasRead && store.isAvailable && store.failureReason == nil)
        #expect(store.orgs.map(\.id) == ["acme", "lab"])
        let lab = try #require(store.orgs.last)
        #expect(lab.answer == nil && lab.failure == DeskStore.reason(down) && lab.readAt == nil)
        #expect(!lab.isStale, "an org never read has no earlier rows to be stale")
    }

    @Test("when an org read before fails, its earlier rows stay, with when they were read and why they were not read again: never empty or gone")
    func someOrgsFailReadBefore() async throws {
        let store = store()
        await store.refresh()
        let firstRead = clock.now
        clock.advance(600)
        source.set("acme", .failure(down))
        await store.refresh()
        #expect(store.orgs.map(\.id) == ["acme", "lab"])
        let acme = try #require(store.orgs.first)
        #expect(acme.isStale && acme.answer == FakeTicketsSource.sample("acme") && acme.readAt == firstRead && acme.failure == DeskStore.reason(down))
        let lab = try #require(store.orgs.last)
        #expect(!lab.isStale && lab.readAt == clock.now)
        #expect(store.failureReason == nil, "lab was read now")
    }

    @Test("when every org fails after the screen worked, each keeps its rows and the failure is said")
    func everyOrgFailsLater() async throws {
        let store = store()
        await store.refresh()
        for org in ["acme", "lab"] { source.set(org, .failure(down)) }
        await store.refresh()
        #expect(store.isAvailable && store.hasRead && store.orgs.allSatisfy(\.isStale))
        #expect(store.failureReason == DeskStore.reason(down))
    }

    @Test("an ended sign-in asks for the sign-in again, from the account's read or an org's, and leaves what was shown")
    func signInEnded() async {
        let store = store()
        await store.refresh()
        source.set("lab", .failure(NodeError.sessionExpired))
        await store.refresh()
        #expect(store.needsSignIn && store.failureReason == Ja.Desk.signInEnded && store.orgs.count == 2)
        let fresh = self.store()
        source.set(me: .failure(NodeError.notSignedIn))
        await fresh.refresh()
        #expect(fresh.needsSignIn && fresh.failureReason == Ja.Desk.signInEnded && !fresh.hasRead)
    }

    @Test("a cancelled read says nothing: what was there stays, and the loading state is what it was")
    func cancelled() async {
        let store = store()
        await store.refresh()
        source.set("acme", .failure(CancellationError()))
        await store.refresh()
        #expect(store.failureReason == nil && store.orgs.map(\.id) == ["acme", "lab"] && store.orgs.allSatisfy { !$0.isStale })
    }

    @Test("a failing org keeps its own earlier rows, never another org's: a row is never drawn under another org's name")
    func ownEarlierRows() async throws {
        let store = store()
        await store.refresh()
        source.set("lab", .failure(down))
        await store.refresh()
        let lab = try #require(store.orgs.last)
        #expect(lab.id == "lab" && lab.isStale)
        #expect(lab.answer?.org == "lab" && lab.answer == FakeTicketsSource.sample("lab"))
        #expect(store.orgs.first?.answer?.org == "acme")
    }

    @Test("the orgs are in the account's order, which need not be alphabetical")
    func accountOrder() async {
        let reversed = """
        {"account":{"fingerprint":"x","id":"alice","label":"A"},"funding":[],"orgs":[
        {"id":"lab","isRoot":false,"label":"Lab","teams":[]},
        {"id":"acme","isRoot":true,"label":"Acme","teams":[]}]}
        """
        source.set(me: .success(try! JSONDecoder().decode(Me.self, from: Data(reversed.utf8))))
        source.delay("lab", .milliseconds(200))
        let store = store()
        await store.refresh()
        #expect(store.orgs.map(\.id) == ["lab", "acme"] && store.orgs.map(\.label) == ["Lab", "Acme"])
        #expect(store.orgs.map { $0.answer?.org } == ["lab", "acme"], "each org's own answer")
    }

    @Test("a cancelled read of the account or of the node's capabilities says nothing: the loading state is what it was")
    func cancelledBeforeTheOrgs() async {
        let store = store()
        await store.refresh()
        source.set(me: .failure(CancellationError()))
        await store.refresh()
        #expect(store.failureReason == nil && store.orgs.count == 2)
        source.set(me: .success(try! JSONDecoder().decode(Me.self, from: Data(FakeTicketsSource.twoOrgs.utf8))))
        source.set(aboutError: CancellationError())
        await store.refresh()
        #expect(store.failureReason == nil && store.orgs.count == 2)
        let fresh = self.store()
        await fresh.refresh()
        #expect(fresh.read == .loading && !fresh.isReading && !fresh.hasRead, "a first read that was cancelled leaves the store as it was")
    }
}
