@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class FakeFunding: OrgFundingSource, @unchecked Sendable {
    private let lock = NSLock()
    private var capabilities = ["orgProgress"]
    private var outcome: Result<OrgFunding, any Error> = .failure(NodeError.http(status: 500, message: nil))
    private(set) var asked = 0

    func set(capabilities: [String]) { lock.withLock { self.capabilities = capabilities } }
    func set(_ outcome: Result<OrgFunding, any Error>) { lock.withLock { self.outcome = outcome } }

    func about() async throws -> About { About(capabilities: lock.withLock { capabilities }) }

    func orgFunding(org: String) async throws -> OrgFunding {
        try lock.withLock {
            asked += 1
            return try outcome.get()
        }
    }
}

@MainActor
@Suite("The funding of the nodes, read for the budget tab")
struct OrgFundingStoreTests {
    private static let answer = try! JSONDecoder().decode(
        OrgFunding.self, from: Data(#"{"funding":{"nodes":[{"node":{"origin":"https://a.example","label":"a"},"isHome":true,"state":"notShown"}]},"thresholds":[]}"#.utf8)
    )

    @Test("the answer is awaited, then kept, and the tab is offered with it")
    func read() async {
        let source = FakeFunding()
        source.set(.success(Self.answer))
        let store = OrgFundingStore(source: source)
        #expect(store.read(org: "acme") == .loading && store.access(of: "acme") == .loading)
        await store.refresh(org: "acme")
        #expect(store.read(org: "acme") == .ready(Self.answer) && store.access(of: "acme") == .available)
    }

    @Test("a node that does not list the capability has nothing to show, and is not asked for the funding")
    func noCapability() async {
        let source = FakeFunding()
        source.set(capabilities: [])
        let store = OrgFundingStore(source: source)
        await store.refresh(org: "acme")
        #expect(store.read(org: "acme") == .none && store.access(of: "acme") == .none && source.asked == 0)
    }

    @Test("a refusal (403, 404) is the answer to anyone who is not the owner: nothing is shown and it is not asked again", arguments: [403, 404])
    func refused(status: Int) async {
        let source = FakeFunding()
        source.set(.failure(NodeError.http(status: status, message: nil)))
        let store = OrgFundingStore(source: source)
        await store.refresh(org: "acme")
        #expect(store.read(org: "acme") == .none && store.access(of: "acme") == .none && source.asked == 1)
        source.set(.success(Self.answer))
        await store.refresh(org: "acme")
        #expect(store.read(org: "acme") == .none && source.asked == 1)
    }

    @Test("a failure is said with its reason and keeps the tab reachable; a later failure keeps what was read")
    func failures() async {
        let source = FakeFunding()
        source.set(.failure(NodeError.http(status: 503, message: "down")))
        let store = OrgFundingStore(source: source)
        await store.refresh(org: "acme")
        #expect(store.read(org: "acme") == .failed("down") && store.access(of: "acme") == .unknown)
        source.set(.success(Self.answer))
        await store.refresh(org: "acme")
        source.set(.failure(NodeError.http(status: 503, message: "down")))
        await store.refresh(org: "acme")
        #expect(store.read(org: "acme") == .ready(Self.answer))
    }

    @Test("an answer that does not parse is a failed read, never a card")
    func malformed() async {
        let source = FakeFunding()
        source.set(.failure(DecodingError.dataCorrupted(.init(codingPath: [], debugDescription: "not one home node"))))
        let store = OrgFundingStore(source: source)
        await store.refresh(org: "acme")
        guard case .failed = store.read(org: "acme") else { Issue.record("should be failed"); return }
    }

    @Test("a sign-in that ended is said as such and not as a failure of the funding")
    func signInEnded() async {
        let source = FakeFunding()
        source.set(.failure(NodeError.sessionExpired))
        let store = OrgFundingStore(source: source)
        await store.refresh(org: "acme")
        #expect(store.needsSignIn && store.read(org: "acme") == .loading && store.access(of: "acme") == .unknown)
        source.set(.success(Self.answer))
        await store.refresh(org: "acme")
        #expect(!store.needsSignIn)
    }
}
