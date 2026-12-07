@testable import AgencyAPI
@testable import AgencyModel
import Foundation
import Testing

private final class FakeTeams: TeamBudgetSource, @unchecked Sendable {
    private let lock = NSLock()
    private var capabilities = ["budget"]
    private var outcomes: [String: Result<BudgetStatus, any Error>] = [:]
    private(set) var asked = 0

    func set(capabilities: [String]) { lock.withLock { self.capabilities = capabilities } }
    func set(_ team: String, _ outcome: Result<BudgetStatus, any Error>) { lock.withLock { outcomes[team] = outcome } }

    func about() async throws -> About { About(capabilities: lock.withLock { capabilities }) }

    func budget(org: String, team: String) async throws -> BudgetStatus {
        try lock.withLock {
            asked += 1
            return try (outcomes[team] ?? .failure(NodeError.http(status: 500, message: nil))).get()
        }
    }
}

@MainActor
@Suite("The spend of the teams under a unit")
struct TeamSpendStoreTests {
    private static func status(_ spent: Double) -> BudgetStatus {
        BudgetStatus(weekStart: "2026-11-30", team: BudgetPart(capUsd: nil, spentUsd: spent, state: .ok), org: BudgetPart(capUsd: nil, spentUsd: spent, state: .ok))
    }

    @Test("every team is asked and the unit is offered with what was read")
    func read() async {
        let source = FakeTeams()
        source.set("a", .success(Self.status(3)))
        source.set("b", .success(Self.status(4)))
        let store = TeamSpendStore(source: source)
        #expect(store.read(org: "acme", unit: "u") == .loading && store.access(org: "acme", unit: "u") == .loading)
        await store.refresh(org: "acme", unit: "u", teams: ["a", "b"])
        #expect(store.access(org: "acme", unit: "u") == .available)
        guard case .ready(let readings) = store.read(org: "acme", unit: "u") else { Issue.record("not read"); return }
        #expect(readings.map(\.unit) == ["a", "b"] && UnitSpend.of(readings).amount == 7)
    }

    @Test("a team that failed is named and the rest are shown; when every team failed the read failed")
    func failures() async {
        let source = FakeTeams()
        source.set("a", .success(Self.status(3)))
        source.set("b", .failure(NodeError.http(status: 500, message: "down")))
        let store = TeamSpendStore(source: source)
        await store.refresh(org: "acme", unit: "u", teams: ["a", "b"])
        guard case .ready(let readings) = store.read(org: "acme", unit: "u") else { Issue.record("not ready"); return }
        #expect(readings.map(\.answer) == [Self.status(3), nil])
        source.set("a", .failure(NodeError.http(status: 500, message: "down")))
        let other = TeamSpendStore(source: source)
        await other.refresh(org: "acme", unit: "v", teams: ["a", "b"])
        #expect(other.read(org: "acme", unit: "v") == .failed("down") && other.access(org: "acme", unit: "v") == .unknown)
    }

    @Test("one team that refuses or is not known leaves nothing to show of the unit, and the unit is not asked again")
    func refused() async {
        for status in [403, 404] {
            let source = FakeTeams()
            source.set("a", .success(Self.status(3)))
            source.set("b", .failure(NodeError.http(status: status, message: nil)))
            let store = TeamSpendStore(source: source)
            await store.refresh(org: "acme", unit: "u", teams: ["a", "b"])
            #expect(store.read(org: "acme", unit: "u") == .none && store.access(org: "acme", unit: "u") == .none)
            let asked = source.asked
            await store.refresh(org: "acme", unit: "u", teams: ["a", "b"])
            #expect(source.asked == asked)
        }
    }

    @Test("a node without the capability, and a unit with no team, have nothing to show and ask no team")
    func nothingToAsk() async {
        let old = FakeTeams()
        old.set(capabilities: ["orgChart"])
        let store = TeamSpendStore(source: old)
        await store.refresh(org: "acme", unit: "u", teams: ["a"])
        #expect(store.read(org: "acme", unit: "u") == .none && old.asked == 0)
        let source = FakeTeams()
        let empty = TeamSpendStore(source: source)
        await empty.refresh(org: "acme", unit: "u", teams: [])
        #expect(empty.read(org: "acme", unit: "u") == .none && source.asked == 0)
    }

    @Test("a read that fails after one worked keeps what was read; an ended sign-in is not shown as a failure")
    func keeps() async {
        let source = FakeTeams()
        source.set("a", .success(Self.status(3)))
        let store = TeamSpendStore(source: source)
        await store.refresh(org: "acme", unit: "u", teams: ["a"])
        source.set("a", .failure(NodeError.http(status: 500, message: "down")))
        await store.refresh(org: "acme", unit: "u", teams: ["a"])
        guard case .ready(let readings) = store.read(org: "acme", unit: "u") else { Issue.record("lost"); return }
        #expect(readings.first?.answer == Self.status(3))
        source.set("a", .failure(NodeError.sessionExpired))
        let ended = TeamSpendStore(source: source)
        await ended.refresh(org: "acme", unit: "v", teams: ["a"])
        #expect(ended.needsSignIn && ended.access(org: "acme", unit: "v") == .unknown)
    }
}
