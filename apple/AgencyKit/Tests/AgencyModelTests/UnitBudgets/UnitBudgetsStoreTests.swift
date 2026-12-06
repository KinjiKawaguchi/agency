@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class FakeBudgets: UnitBudgetsSource, @unchecked Sendable {
    private let lock = NSLock()
    private var capabilities: [String] = ["unitBudgets"]
    private var outcome: Result<UnitBudgets, any Error> = .failure(NodeError.http(status: 500, message: nil))
    private(set) var asked = 0

    func set(capabilities: [String]) { lock.withLock { self.capabilities = capabilities } }
    func set(_ outcome: Result<UnitBudgets, any Error>) { lock.withLock { self.outcome = outcome } }

    func about() async throws -> About { About(capabilities: lock.withLock { capabilities }) }

    func unitBudgets(org: String) async throws -> UnitBudgets {
        try lock.withLock {
            asked += 1
            return try outcome.get()
        }
    }
}

@MainActor
@Suite("The weekly budgets of an org's units")
struct UnitBudgetsStoreTests {
    private static func answer(org: String = "acme", spent: Double = 125) -> UnitBudgets {
        UnitBudgets(
            org: org, weekStart: "2026-11-30", total: UnitBudget(unit: nil, capUsd: nil, spentUsd: spent, state: nil),
            units: [UnitBudget(unit: "dev", capUsd: 500, spentUsd: spent, state: .ok)]
        )
    }

    @Test("until the node has answered the tab is awaited and its frame is bars; then it is offered with the unit's reading")
    func read() async {
        let source = FakeBudgets()
        let store = UnitBudgetsStore(source: source)
        #expect(store.access(of: "acme") == .loading && store.body(of: "dev", in: "acme") == .loading)
        source.set(.success(Self.answer()))
        await store.refresh(org: "acme")
        #expect(store.access(of: "acme") == .available)
        guard case .weekly(let weekly) = store.body(of: "dev", in: "acme") else { Issue.record("not read"); return }
        #expect(weekly.spent == 125 && weekly.cap == 500)
    }

    @Test("a node without the capability, or one that refuses or does not know the org, has nothing to tell: the tab is not offered and the org is not asked again")
    func nothingToTell() async {
        for refusal in [403, 404] {
            let source = FakeBudgets()
            source.set(.failure(NodeError.http(status: refusal, message: nil)))
            let store = UnitBudgetsStore(source: source)
            await store.refresh(org: "acme")
            await store.refresh(org: "acme")
            #expect(store.access(of: "acme") == .none)
            #expect(source.asked == 1)
        }
        let old = FakeBudgets()
        old.set(capabilities: ["budget"])
        let store = UnitBudgetsStore(source: old)
        await store.refresh(org: "acme")
        #expect(store.access(of: "acme") == .none && old.asked == 0)
    }

    @Test("a read that fails before any worked offers the tab with its failure; one that fails after keeps what was read")
    func failure() async {
        let source = FakeBudgets()
        source.set(.failure(NodeError.http(status: 500, message: "down")))
        let store = UnitBudgetsStore(source: source)
        await store.refresh(org: "acme")
        #expect(store.access(of: "acme") == .unknown)
        #expect(store.body(of: "dev", in: "acme") == .failed("down"))
        source.set(.success(Self.answer()))
        await store.refresh(org: "acme")
        source.set(.failure(NodeError.http(status: 500, message: "down")))
        await store.refresh(org: "acme")
        guard case .weekly(let weekly) = store.body(of: "dev", in: "acme") else { Issue.record("lost"); return }
        #expect(weekly.spent == 125)
    }

    @Test("an answer for another org is not this org's budget")
    func otherOrg() async {
        let source = FakeBudgets()
        source.set(.success(Self.answer(org: "other")))
        let store = UnitBudgetsStore(source: source)
        await store.refresh(org: "acme")
        #expect(store.body(of: "dev", in: "acme") == .failed(Ja.UnitBudget.otherOrg))
    }

    @Test("an answer that has no row for the unit is a read that cannot be drawn, not a budget of nothing")
    func noRow() async {
        let source = FakeBudgets()
        source.set(.success(Self.answer()))
        let store = UnitBudgetsStore(source: source)
        await store.refresh(org: "acme")
        #expect(store.body(of: "gone", in: "acme") == .failed(Ja.UnitBudget.noRow))
    }

    @Test("an ended sign-in is said, and the next read that works takes it back")
    func signIn() async {
        let source = FakeBudgets()
        source.set(.failure(NodeError.sessionExpired))
        let store = UnitBudgetsStore(source: source)
        await store.refresh(org: "acme")
        #expect(store.body(of: "dev", in: "acme") == .signInEnded)
        source.set(.success(Self.answer()))
        await store.refresh(org: "acme")
        #expect(store.needsSignIn == false && store.access(of: "acme") == .available)
    }

    @Test("a read that is cancelled says nothing: what was there stays")
    func cancelled() async {
        let source = FakeBudgets()
        source.set(.success(Self.answer()))
        let store = UnitBudgetsStore(source: source)
        await store.refresh(org: "acme")
        source.set(.failure(CancellationError()))
        await store.refresh(org: "acme")
        #expect(store.access(of: "acme") == .available && store.entries["acme"]?.failure == nil)
    }

    private static let tree = UnitTree(units: [
        ChartUnit(id: "dev", label: "Dev", holds: ChartHolds(people: 0, agents: 0)),
        ChartUnit(id: "app", label: "App", parent: "dev", holds: ChartHolds(people: 0, agents: 0)),
    ])

    @Test("the allocation is awaited until the node has answered, drawn from the unit's row and its children's, and failed for an answer that lacks one")
    func allocation() async {
        let source = FakeBudgets()
        let store = UnitBudgetsStore(source: source)
        #expect(store.allocation(of: "dev", in: Self.tree, org: "acme") == .loading)
        source.set(.success(UnitBudgets(
            org: "acme", weekStart: "2026-11-30", total: UnitBudget(unit: nil, capUsd: nil, spentUsd: 0, state: nil),
            units: [UnitBudget(unit: "dev", capUsd: 500, spentUsd: 1, state: .ok, givenUsd: 100), UnitBudget(unit: "app", capUsd: 100, spentUsd: 1, state: .ok)]
        )))
        await store.refresh(org: "acme")
        guard case .allocation(let split) = store.allocation(of: "dev", in: Self.tree, org: "acme") else { Issue.record("not drawn"); return }
        #expect(split.summary == .within(cap: 500, given: 100, rest: 400) && split.rows.map(\.unit) == ["app"])
        #expect(store.allocation(of: "gone", in: Self.tree, org: "acme") == .failed(Ja.UnitBudget.noRow))
        source.set(.failure(NodeError.sessionExpired))
        let ended = UnitBudgetsStore(source: source)
        await ended.refresh(org: "acme")
        #expect(ended.allocation(of: "dev", in: Self.tree, org: "acme") == .signInEnded)
    }
}
